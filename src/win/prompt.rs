//! Caixinha para digitar um texto (nome no online, IP do colega). Sem arquivo de recursos.

use std::cell::Cell;
use std::mem::zeroed;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::{GetStockObject, COLOR_BTNFACE, DEFAULT_GUI_FONT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::wide;

const EDIT_ID: i32 = 100;
const EM_SETSEL: u32 = 0x00b1;

thread_local! {
    /// 0 = aberta, 1 = OK, 2 = cancelada
    static RESULT: Cell<u8> = const { Cell::new(0) };
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wp & 0xffff) as i32;
            if id == IDOK || id == IDCANCEL {
                RESULT.with(|r| r.set(if id == IDOK { 1 } else { 2 }));
                return 0;
            }
        }
        WM_CLOSE => {
            RESULT.with(|r| r.set(2));
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

/// Mostra a caixinha e espera. `None` se cancelar.
pub fn ask(title: &str, label: &str, initial: &str) -> Option<String> {
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = wide("ClawdPrompt");
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(proc_),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_BTNFACE + 1) as usize as _,
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc); // falha sem problema se já registrada

        let (w, h) = (360, 150);
        let x = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
        let y = (GetSystemMetrics(SM_CYSCREEN) - h) / 2;
        let dlg = CreateWindowExW(
            WS_EX_DLGMODALFRAME | WS_EX_TOPMOST | WS_EX_CONTROLPARENT,
            class.as_ptr(),
            wide(title).as_ptr(),
            WS_POPUP | WS_CAPTION | WS_SYSMENU,
            x,
            y,
            w,
            h,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if dlg.is_null() {
            return None;
        }
        let font = GetStockObject(DEFAULT_GUI_FONT);
        let child = |class: &str, text: &str, style: u32, ex: u32, x: i32, y: i32, w: i32, h: i32, id: i32| {
            let c = CreateWindowExW(ex, wide(class).as_ptr(), wide(text).as_ptr(), WS_CHILD | WS_VISIBLE | style, x, y, w, h, dlg, id as usize as HMENU, instance, null());
            SendMessageW(c, WM_SETFONT, font as usize, 1);
            c
        };
        child("STATIC", label, 0, 0, 12, 10, 320, 18, -1);
        let edit = child("EDIT", initial, WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, 12, 32, 320, 24, EDIT_ID);
        child("BUTTON", "OK", WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 0, 166, 70, 80, 26, IDOK);
        child("BUTTON", "Cancelar", WS_TABSTOP | BS_PUSHBUTTON as u32, 0, 252, 70, 80, 26, IDCANCEL);
        SendMessageW(edit, EM_SETSEL, 0, -1isize as LPARAM);

        ShowWindow(dlg, SW_SHOW);
        SetForegroundWindow(dlg);
        SetFocus(edit);

        RESULT.with(|r| r.set(0));
        let mut msg: MSG = zeroed();
        while RESULT.with(|r| r.get()) == 0 {
            if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                PostQuitMessage(msg.wParam as i32);
                break;
            }
            if IsDialogMessageW(dlg, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let ok = RESULT.with(|r| r.get()) == 1;
        let mut buf = vec![0u16; 2048];
        let n = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        DestroyWindow(dlg);
        ok.then(|| String::from_utf16_lossy(&buf[..n]).trim().to_string())
    }
}
