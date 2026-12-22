//! Baixa a versão nova pelo WinHTTP (já vem no Windows) e troca o exe no lugar.
//! Um exe rodando não pode ser apagado, mas pode ser renomeado: o atual vira clawd.old.exe,
//! o novo entra como clawd.exe e, ao abrir, apaga o antigo.

use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};

use super::wide;
use crate::update::{self, Release};

const MAX_BYTES: usize = 32 * 1024 * 1024;

struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

fn last_error(what: &str) -> String {
    format!("{what} (erro {})", std::io::Error::last_os_error().raw_os_error().unwrap_or(0))
}

/// GET https, seguindo redirecionamentos (o GitHub manda o exe de outro endereço).
fn get(url: &str) -> Result<Vec<u8>, String> {
    let (host, path) = update::split_url(url).ok_or("endereço inválido")?;
    unsafe {
        let agent = wide(&format!("Clawd-Desktop/{}", update::VERSION));
        let session = Handle(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0));
        let session = if session.0.is_null() { Handle(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, null(), null(), 0)) } else { session };
        if session.0.is_null() {
            return Err(last_error("sem acesso à internet"));
        }
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000);
        let connect = Handle(WinHttpConnect(session.0, wide(host).as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0));
        if connect.0.is_null() {
            return Err(last_error("não consegui conectar"));
        }
        let request = Handle(WinHttpOpenRequest(connect.0, wide("GET").as_ptr(), wide(path).as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE));
        if request.0.is_null() {
            return Err(last_error("não consegui abrir o pedido"));
        }
        let headers = wide("Accept: application/vnd.github+json, application/octet-stream\r\n");
        if WinHttpSendRequest(request.0, headers.as_ptr(), u32::MAX, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(request.0, null_mut()) == 0 {
            return Err(last_error("sem resposta do GitHub"));
        }
        let mut status: u32 = 0;
        let mut len = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), &mut status as *mut u32 as *mut c_void, &mut len, null_mut());
        if status != 200 {
            return Err(format!("o GitHub respondeu {status}"));
        }
        let mut body = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0u32;
            if WinHttpReadData(request.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut read) == 0 {
                return Err(last_error("o download parou no meio"));
            }
            if read == 0 {
                break;
            }
            body.extend_from_slice(&buf[..read as usize]);
            if body.len() > MAX_BYTES {
                return Err("arquivo grande demais".into());
            }
        }
        Ok(body)
    }
}

/// Procura no GitHub. `Ok(Some)`: tem versão mais nova que esta.
pub fn check() -> Result<Option<Release>, String> {
    let body = get(update::LATEST_URL)?;
    let release = update::parse_latest(&body).ok_or("a release mais nova ainda não tem o clawd.exe pronto (espere a compilação terminar)")?;
    Ok(update::is_newer(&release.tag, update::VERSION).then_some(release))
}

fn exe_paths() -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("pasta do programa não encontrada")?.to_path_buf();
    Ok((exe, dir.join("clawd.new.exe"), dir.join("clawd.old.exe")))
}

/// SHA-256 pelo próprio Windows (10 em diante).
fn sha256(bytes: &[u8]) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    let len = u32::try_from(bytes.len()).ok()?;
    let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, bytes.as_ptr(), len, out.as_mut_ptr(), out.len() as u32) };
    (status == 0).then_some(out)
}

/// Baixa e troca o exe. Se algo der errado no meio, desfaz e o atual continua.
pub fn install(release: &Release) -> Result<(), String> {
    let bytes = get(&release.url)?;
    if !update::looks_like_exe(&bytes) {
        return Err("o arquivo baixado não parece o clawd.exe".into());
    }
    if sha256(&bytes) != Some(release.sha256) {
        return Err("o arquivo baixado não confere com o da release; tente de novo daqui a pouco".into());
    }
    let (exe, new, old) = exe_paths()?;
    std::fs::write(&new, &bytes).map_err(|e| format!("não consegui salvar a versão nova: {e}"))?;
    let _ = std::fs::remove_file(&old);
    if let Err(e) = std::fs::rename(&exe, &old) {
        let _ = std::fs::remove_file(&new);
        return Err(format!("não consegui trocar o programa: {e}"));
    }
    if let Err(e) = std::fs::rename(&new, &exe) {
        // desfaz: o atual volta para o lugar
        let _ = std::fs::rename(&old, &exe);
        let _ = std::fs::remove_file(&new);
        return Err(format!("não consegui trocar o programa: {e}"));
    }
    Ok(())
}

/// Abre a versão nova (que espera esta fechar).
pub fn relaunch() -> bool {
    let Ok((exe, _, _)) = exe_paths() else { return false };
    std::process::Command::new(exe).arg(ARG_UPDATED).spawn().is_ok()
}

pub const ARG_UPDATED: &str = "--updated";

/// Apaga o exe antigo e restos de download. O antigo pode demorar um pouco para fechar.
pub fn clean_up() {
    let Ok((_, new, old)) = exe_paths() else { return };
    if !old.exists() && !new.exists() {
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..30 {
            let _ = std::fs::remove_file(&new);
            if std::fs::remove_file(&old).is_ok() || !old.exists() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_like_everyone_else() {
        let hex = |b: &[u8]| sha256(b).unwrap().iter().map(|x| format!("{x:02x}")).collect::<String>();
        assert_eq!(hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }
}
