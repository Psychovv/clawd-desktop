//! Endereços de aviso (broadcast) de cada placa de rede ligada, para achar os colegas.
//! Ignora placas virtuais (WSL, Hyper-V, VirtualBox, VMware) e a de loopback.

use std::net::Ipv4Addr;
use std::ptr::null;

use windows_sys::Win32::NetworkManagement::IpHelper::*;
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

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

/// Endereço de aviso de cada rede (ex.: 192.168.81.255 para 192.168.80.36/23).
pub fn broadcasts() -> Vec<Ipv4Addr> {
    let mut out = Vec::new();
    let mut size: u32 = 16 * 1024;
    for _ in 0..3 {
        // u64 para o buffer ficar alinhado
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let first = buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
        let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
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
                let up = ad.OperStatus == IfOperStatusUp && ad.IfType != IF_TYPE_SOFTWARE_LOOPBACK;
                if up && !is_virtual(&text(ad.Description)) && !is_virtual(&text(ad.FriendlyName)) {
                    let mut u = ad.FirstUnicastAddress;
                    while !u.is_null() {
                        let ua = &*u;
                        let sa = ua.Address.lpSockaddr;
                        if !sa.is_null() && (*sa).sa_family == AF_INET {
                            let sin = &*(sa as *const SOCKADDR_IN);
                            let ip = u32::from_be(sin.sin_addr.S_un.S_addr);
                            let bits = ua.OnLinkPrefixLength.min(32) as u32;
                            if (8..32).contains(&bits) {
                                let b = Ipv4Addr::from(ip | (u32::MAX >> bits));
                                if !b.is_loopback() && !out.contains(&b) {
                                    out.push(b);
                                }
                            }
                        }
                        u = ua.Next;
                    }
                }
                a = ad.Next;
            }
        }
        break;
    }
    out
}
