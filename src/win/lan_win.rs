//! O que o modo online pergunta ao Windows: as placas de rede ligadas (para achar os colegas) e, no
//! "Testar conexão", o firewall, o tipo da rede e o ping. Ignora placas virtuais sem saída para a
//! rede (WSL, Hyper-V, VirtualBox, VMware) e a de loopback.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows_sys::Win32::NetworkManagement::IpHelper::*;
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

use super::wide;
use crate::net::{self, PORT};
use crate::netcheck::{self, Firewall, NetIf, Profile, Target, PINGS};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn text(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut n = 0;
    unsafe {
        while *p.add(n) != 0 && n < 512 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    }
}

fn is_virtual(name: &str) -> bool {
    let n = name.to_lowercase();
    ["hyper-v", "wsl", "vethernet", "virtualbox", "vmware", "docker", "loopback"].iter().any(|k| n.contains(k))
}

/// Placas ligadas com IPv4, sem o tipo da rede (`profiles` descobre, mas demora).
pub fn networks() -> Vec<NetIf> {
    let mut out: Vec<NetIf> = Vec::new();
    let mut size: u32 = 16 * 1024;
    for _ in 0..3 {
        // u64 para o buffer ficar alinhado
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let first = buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
        let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER | GAA_FLAG_INCLUDE_GATEWAYS;
        let r = unsafe { GetAdaptersAddresses(AF_INET as u32, flags, null(), first, &mut size) };
        if r == 111 {
            continue; // ERROR_BUFFER_OVERFLOW: tenta com o tamanho pedido
        }
        if r != 0 {
            return out;
        }
        let mut a = first;
        unsafe {
            while !a.is_null() {
                let ad = &*a;
                a = ad.Next;
                if ad.OperStatus != IfOperStatusUp || ad.IfType == IF_TYPE_SOFTWARE_LOOPBACK {
                    continue;
                }
                let name = text(ad.FriendlyName);
                // com roteador, a placa virtual é a rede de verdade (comutador externo do Hyper-V)
                if ad.FirstGatewayAddress.is_null() && (is_virtual(&text(ad.Description)) || is_virtual(&name)) {
                    continue;
                }
                let mut u = ad.FirstUnicastAddress;
                while !u.is_null() {
                    let ua = &*u;
                    u = ua.Next;
                    let sa = ua.Address.lpSockaddr;
                    if sa.is_null() || (*sa).sa_family != AF_INET {
                        continue;
                    }
                    let sin = &*(sa as *const SOCKADDR_IN);
                    let ip = Ipv4Addr::from(u32::from_be(sin.sin_addr.S_un.S_addr));
                    let bits = ua.OnLinkPrefixLength.min(32) as u32;
                    if (8..32).contains(&bits) && !ip.is_loopback() && !out.iter().any(|n| n.ip == ip) {
                        out.push(NetIf { index: ad.Anonymous1.Anonymous.IfIndex, name: name.clone(), ip, bits, profile: None });
                    }
                }
            }
        }
        break;
    }
    out
}

/* ---------- Teste de conexão (demora: rode numa thread) ---------- */

/// Programa do System32 pelo caminho completo (nunca um de mesmo nome na pasta do Clawd).
fn system32(path: &str) -> PathBuf {
    std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Windows")).join("System32").join(path)
}

/// Descobre se cada rede é pública, privada ou de domínio.
pub fn fill_profiles(nets: &mut [NetIf]) {
    let script = "Get-NetConnectionProfile | ForEach-Object { \"$($_.InterfaceIndex);$($_.NetworkCategory)\" }";
    let out = Command::new(system32("WindowsPowerShell\\v1.0\\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let Ok(out) = out else { return };
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let Some((index, name)) = line.trim().split_once(';') else { continue };
        let Ok(index) = index.parse::<u32>() else { continue };
        for n in nets.iter_mut().filter(|n| n.index == index) {
            n.profile = Profile::from_name(name);
        }
    }
}

const POLICY: &str = "SYSTEM\\CurrentControlSet\\Services\\SharedAccess\\Parameters\\FirewallPolicy";

fn read_dword(path: &str, name: &str) -> Option<u32> {
    let (mut v, mut size) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, wide(path).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut v as *mut u32 as *mut c_void, &mut size) };
    (r == 0).then_some(v)
}

/// Todas as regras do firewall que valem para a porta do Clawd. `None`: não deu para ler.
fn firewall_rules() -> Option<Vec<netcheck::Rule>> {
    let mut out = Vec::new();
    unsafe {
        let mut key: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, wide(&format!("{POLICY}\\FirewallRules")).as_ptr(), 0, KEY_READ, &mut key) != 0 {
            return None;
        }
        let mut name = vec![0u16; 16_384];
        let mut data = vec![0u16; 16_384];
        for i in 0.. {
            let (mut n, mut size, mut kind) = (name.len() as u32, (data.len() * 2) as u32, 0u32);
            let r = RegEnumValueW(key, i, name.as_mut_ptr(), &mut n, null(), &mut kind, data.as_mut_ptr() as *mut u8, &mut size);
            if r == 234 {
                continue; // ERROR_MORE_DATA: regra gigante, não é a nossa
            }
            if r != 0 {
                break;
            }
            if kind != REG_SZ {
                continue;
            }
            let s = &data[..(size as usize / 2).min(data.len())];
            let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
            out.extend(netcheck::parse_rule(&String::from_utf16_lossy(&s[..end])));
        }
        RegCloseKey(key);
    }
    Some(out)
}

fn my_exe() -> String {
    std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Como o firewall do Windows trata o Clawd nas redes ligadas agora (a pior delas).
pub fn firewall(nets: &[NetIf]) -> Firewall {
    let Some(rules) = firewall_rules() else { return Firewall::Unknown };
    let exe = my_exe();
    let mut profiles: Vec<Option<Profile>> = netcheck::usable(nets).map(|n| n.profile).collect();
    profiles.dedup();
    let one = |p: Option<Profile>| {
        let key = match p {
            Some(Profile::Public) => "PublicProfile",
            Some(Profile::Domain) => "DomainProfile",
            _ => "StandardProfile",
        };
        let key = format!("{POLICY}\\{key}");
        let off = |k: &str| read_dword(&format!("{POLICY}\\{k}"), "EnableFirewall") == Some(0);
        if p.is_none() && ["PublicProfile", "StandardProfile"].into_iter().all(off) {
            Firewall::Off
        } else if p.is_some() && read_dword(&key, "EnableFirewall") == Some(0) {
            Firewall::Off
        } else if p.is_some() && read_dword(&key, "DoNotAllowExceptions") == Some(1) {
            Firewall::BlockAll
        } else {
            netcheck::firewall_verdict(&rules, &exe, p)
        }
    };
    let rank = |f: &Firewall| match f {
        Firewall::BlockAll => 5,
        Firewall::Blocked => 4,
        Firewall::NoRule => 3,
        Firewall::Allowed => 2,
        Firewall::Off => 1,
        Firewall::Unknown => 0,
    };
    profiles.into_iter().map(one).max_by_key(rank).unwrap_or_default()
}

/// Ping do Windows: tempo médio e quantos se perderam. `None` se nenhum voltou.
fn ping(ip: Ipv4Addr) -> Option<(u32, u32)> {
    let (mut total, mut ok) = (0, 0);
    unsafe {
        let h = IcmpCreateFile();
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let data = *b"clawd";
        // u64 para o buffer ficar alinhado
        let mut reply = [0u64; 32];
        for _ in 0..PINGS {
            let n = IcmpSendEcho(h, u32::from(ip).to_be(), data.as_ptr() as *const c_void, data.len() as u16, null(), reply.as_mut_ptr() as *mut c_void, size_of_val(&reply) as u32, 700);
            let r = &*(reply.as_ptr() as *const ICMP_ECHO_REPLY);
            if n > 0 && r.Status == 0 {
                total += r.RoundTripTime;
                ok += 1;
            }
        }
        IcmpCloseHandle(h);
    }
    (ok > 0).then(|| (total / ok, PINGS - ok))
}

/// Tem algum aparelho com esse IP na rede? (ARP: responde mesmo com o firewall fechado)
fn present(ip: Ipv4Addr) -> bool {
    let mut mac = [0u8; 8];
    let mut len = mac.len() as u32;
    unsafe { SendARP(u32::from(ip).to_be(), 0, mac.as_mut_ptr() as *mut c_void, &mut len) == 0 && len > 0 }
}

/// Testa cada IP, todos ao mesmo tempo.
pub fn test_targets(ips: &[(Ipv4Addr, Option<String>)], nets: &[NetIf], id: u64) -> Vec<Target> {
    std::thread::scope(|s| {
        let jobs: Vec<_> = ips
            .iter()
            .map(|(ip, online)| {
                let ip = *ip;
                s.spawn(move || {
                    let near = nets.iter().any(|n| n.contains(ip));
                    Target { ip, online: online.clone(), ping: ping(ip), present: near.then(|| present(ip)), probe: net::probe(SocketAddr::new(IpAddr::V4(ip), PORT), id) }
                })
            })
            .collect();
        jobs.into_iter().filter_map(|j| j.join().ok()).collect()
    })
}

/// Libera só o Clawd, só na porta dele e só para a rede local. O Windows pede a senha de
/// administrador. Tira antes as regras deste programa, porque um bloqueio ganha de uma liberação.
pub fn open_firewall() -> Result<(), String> {
    let exe = my_exe();
    if exe.is_empty() || exe.contains(['"', '%']) {
        return Err("o caminho do Clawd tem caracteres estranhos; mova o clawd.exe para outra pasta".into());
    }
    let netsh = system32("netsh.exe");
    let netsh = netsh.display();
    let args = format!(
        "/d /c \"\"{netsh}\" advfirewall firewall delete rule name=all dir=in program=\"{exe}\" & \"{netsh}\" advfirewall firewall add rule name=\"Clawd (modo online)\" dir=in action=allow program=\"{exe}\" protocol=UDP localport={PORT} remoteip=localsubnet profile=any\""
    );
    let (verb, file, args) = (wide("runas"), wide(&system32("cmd.exe").to_string_lossy()), wide(&args));
    unsafe {
        let mut info: SHELLEXECUTEINFOW = zeroed();
        info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = args.as_ptr();
        info.nShow = SW_HIDE;
        if ShellExecuteExW(&mut info) == 0 {
            return Err(match GetLastError() {
                ERROR_CANCELLED => "você cancelou a permissão de administrador".into(),
                e => format!("erro {e} do Windows"),
            });
        }
        if info.hProcess.is_null() {
            return Ok(());
        }
        let done = WaitForSingleObject(info.hProcess, 30_000) == WAIT_OBJECT_0;
        let mut code = 1u32;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        if done && code == 0 {
            Ok(())
        } else {
            Err("o Windows não aceitou a regra (a empresa pode controlar o firewall deste PC)".into())
        }
    }
}

/// Copia um texto para a área de transferência.
pub fn copy_text(text: &str) -> bool {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const CF_UNICODETEXT: u32 = 13;
    let data = wide(text);
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return false;
        }
        EmptyClipboard();
        let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
        let p = if mem.is_null() { null_mut() } else { GlobalLock(mem) as *mut u16 };
        let mut ok = false;
        if !p.is_null() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
            GlobalUnlock(mem);
            // daqui para frente a memória é do Windows
            ok = !SetClipboardData(CF_UNICODETEXT, mem).is_null();
        }
        CloseClipboard();
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chama tudo de verdade no Windows (não confere o resultado: depende do PC).
    #[test]
    fn the_windows_questions_do_not_crash() {
        let mut nets = networks();
        fill_profiles(&mut nets);
        eprintln!("{nets:?} firewall {:?}", firewall(&nets));
        let out = test_targets(&[(Ipv4Addr::LOCALHOST, None)], &nets, 1);
        eprintln!("{out:?}");
        assert_eq!(out.len(), 1);
    }
}
