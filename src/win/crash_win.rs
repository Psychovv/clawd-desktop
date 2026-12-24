//! Percebe quando o Clawd cai e deixa o registro (`crash`), antes de o Windows fechar tudo.
//!
//! Roda com o app já quebrado: não toca no estado dele (pode estar emprestado bem na hora da queda),
//! não abre janela e não usa nada que possa entrar em pânico.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::null;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use windows_sys::Win32::System::Diagnostics::Debug::{SetUnhandledExceptionFilter, EXCEPTION_POINTERS};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{VirtualQuery, MEMORY_BASIC_INFORMATION};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

use crate::crash::{self, Crash};

/// Onde gravar e qual é a thread da janela, descobertos com tudo ainda funcionando.
static READY: OnceLock<(PathBuf, u32)> = OnceLock::new();
/// A thread que está gravando (0: nenhuma ainda) e se já acabou.
static WRITER: AtomicU32 = AtomicU32::new(0);
static DONE: AtomicBool = AtomicBool::new(false);

/// Liga o registro de erro. Só no modo app: o gancho não passa por aqui.
pub fn watch() {
    let _ = READY.set((crash::path(), unsafe { GetCurrentThreadId() }));
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        record(|| {
            let what = match (info.payload().downcast_ref::<&'static str>(), info.payload().downcast_ref::<String>()) {
                (Some(s), _) => crash::safe_message(s, true),
                (_, Some(s)) => crash::safe_message(s, false),
                _ => crash::safe_message("", false),
            };
            let place = info.location().map_or("lugar desconhecido".into(), |l| format!("{}:{}", crash::short_path(l.file()), l.line()));
            (place, what)
        });
        before(info);
    }));
    // o que não é panic (memória inválida no código que fala com o Windows) só passa por aqui
    unsafe { SetUnhandledExceptionFilter(Some(fault)) };
}

/// Guarda a queda, uma vez por execução: a primeira é a causa. Outra thread que caia junto espera,
/// para não fechar o app com o registro pela metade.
fn record(describe: impl FnOnce() -> (String, String)) {
    let Some((path, main)) = READY.get() else { return };
    let me = unsafe { GetCurrentThreadId() };
    if let Err(writer) = WRITER.compare_exchange(0, me, Ordering::SeqCst, Ordering::SeqCst) {
        for _ in 0..100 {
            if writer == me || DONE.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        return;
    }
    let (place, what) = describe();
    let t = unsafe {
        let mut t = zeroed();
        GetLocalTime(&mut t);
        t
    };
    let crash = Crash {
        when: crash::date([t.wDay, t.wMonth, t.wYear, t.wHour, t.wMinute, t.wSecond]),
        version: crate::update::VERSION.into(),
        thread: if me == *main { "principal" } else { "auxiliar" }.into(),
        place,
        what,
    };
    crash::append(path, &crash.entry());
    DONE.store(true, Ordering::SeqCst);
}

/// Uma exceção que ninguém tratou. Grava o código e o endereço e devolve para o Windows fechar o app
/// como sempre. (Se o que acabou foi a pilha, pode não sobrar espaço para gravar.)
unsafe extern "system" fn fault(info: *const EXCEPTION_POINTERS) -> i32 {
    const CONTINUE_SEARCH: i32 = 0;
    if let Some(r) = info.as_ref().and_then(|i| i.ExceptionRecord.as_ref()) {
        record(|| {
            let code = r.ExceptionCode as u32;
            let mut what = format!("{} (0x{code:08X})", crash::code_name(code));
            if code == 0xC000_0005 && r.NumberParameters >= 2 {
                let how = match r.ExceptionInformation[0] {
                    0 => "lendo",
                    1 => "gravando em",
                    _ => "executando",
                };
                what.push_str(&format!(", {how} 0x{:x}", r.ExceptionInformation[1]));
            }
            (place_of(r.ExceptionAddress), what)
        });
    }
    CONTINUE_SEARCH
}

/// `clawd.exe+0x1a2b`: a distância do começo do programa, que não muda de um PC para o outro. O exe da
/// release vai sem os nomes das funções, mas com o mesmo exe dá para achar o trecho num desmontador.
/// "Fora" é uma parte do Windows ou de outro programa: o endereço muda a cada vez e não diria nada.
unsafe fn place_of(address: *const c_void) -> String {
    let exe = GetModuleHandleW(null()) as usize;
    let mut page: MEMORY_BASIC_INFORMATION = zeroed();
    let known = VirtualQuery(address, &mut page, size_of::<MEMORY_BASIC_INFORMATION>()) != 0;
    if known && page.AllocationBase as usize == exe {
        format!("clawd.exe+0x{:x}", address as usize - exe)
    } else {
        "fora do clawd.exe".into()
    }
}
