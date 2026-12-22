//! A janelinha da Guerra de Clawds, em camadas (fica mais apagada quando você está em outra coisa).
//! Como o ringue, recebe o foco: é por ela que chegam as teclas.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::wide;
use crate::canvas::Canvas;

pub struct WarWin {
    pub hwnd: HWND,
    mem_dc: HDC,
    dib: HBITMAP,
    bits: *mut u32,
    dib_size: (i32, i32),
    shown: bool,
}

impl WarWin {
    /// Cria a janela (classe `class`, a mesma do Clawd). Nula se falhar.
    pub fn new(class: &str) -> Option<WarWin> {
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                wide(class).as_ptr(),
                wide("Guerra de Clawds").as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        if hwnd.is_null() {
            return None;
        }
        Some(WarWin {
            hwnd,
            mem_dc: unsafe { CreateCompatibleDC(null_mut()) },
            dib: null_mut(),
            bits: null_mut(),
            dib_size: (0, 0),
            shown: false,
        })
    }

    /// Mostra o quadro com o canto de cima/esquerdo em (left, top). `alpha`: 255 é opaca.
    pub fn show(&mut self, frame: &Canvas, left: i32, top: i32, alpha: u8) {
        let (w, h) = (frame.w as i32, frame.h as i32);
        unsafe {
            if self.dib_size != (w, h) {
                if !self.dib.is_null() {
                    DeleteObject(self.dib as HGDIOBJ);
                }
                let mut bmi: BITMAPINFO = zeroed();
                bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
                bmi.bmiHeader.biWidth = w;
                bmi.bmiHeader.biHeight = -h;
                bmi.bmiHeader.biPlanes = 1;
                bmi.bmiHeader.biBitCount = 32;
                bmi.bmiHeader.biCompression = BI_RGB;
                let mut bits: *mut c_void = null_mut();
                self.dib = CreateDIBSection(self.mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
                if self.dib.is_null() {
                    self.dib_size = (0, 0);
                    return;
                }
                SelectObject(self.mem_dc, self.dib as HGDIOBJ);
                self.bits = bits as *mut u32;
                self.dib_size = (w, h);
            }
            std::ptr::copy_nonoverlapping(frame.px.as_ptr(), self.bits, frame.px.len());
            let pos = POINT { x: left, y: top };
            let size = SIZE { cx: w, cy: h };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(self.hwnd, null_mut(), &pos, &size, self.mem_dc, &src, 0, &blend, ULW_ALPHA);
            if !self.shown {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.shown = true;
            }
        }
    }

    pub fn hide(&mut self) {
        if self.shown {
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            self.shown = false;
        }
    }

    /// Pega o foco do teclado (o Windows só deixa se o Clawd acabou de receber um clique ou tecla;
    /// senão o jogo fica pausado até um clique).
    pub fn focus(&self) {
        unsafe {
            SetForegroundWindow(self.hwnd);
            SetFocus(self.hwnd);
        }
    }

    /// Fica por cima das outras janelas.
    pub fn keep_on_top(&self) {
        if self.shown {
            unsafe {
                SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
            }
        }
    }
}

impl Drop for WarWin {
    fn drop(&mut self) {
        unsafe {
            if !self.dib.is_null() {
                DeleteObject(self.dib as HGDIOBJ);
            }
            DeleteDC(self.mem_dc);
            DestroyWindow(self.hwnd);
        }
    }
}
