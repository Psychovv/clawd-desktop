//! A janela do ringue no duelo: cordas e placar, em camadas (o fundo transparente deixa o clique
//! passar). Diferente da janela do Clawd, ela pode receber o foco: é por ela que chegam as teclas.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::text::GdiText;
use super::wide;
use crate::canvas::Canvas;
use crate::duel::View;
use crate::ring::{self, Info};

pub struct RingWin {
    pub hwnd: HWND,
    canvas: Canvas,
    mem_dc: HDC,
    dib: HBITMAP,
    bits: *mut u32,
    dib_size: (i32, i32),
    last: (String, i32, i32),
    shown: bool,
    pub focused: bool,
}

impl RingWin {
    /// Cria a janela (classe `class`, a mesma do Clawd). Nula se falhar.
    pub fn new(class: &str) -> Option<RingWin> {
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                wide(class).as_ptr(),
                wide("Clawd — duelo").as_ptr(),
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
        Some(RingWin {
            hwnd,
            canvas: Canvas::new(1, 1),
            mem_dc: unsafe { CreateCompatibleDC(null_mut()) },
            dib: null_mut(),
            bits: null_mut(),
            dib_size: (0, 0),
            last: (String::new(), 0, 0),
            shown: false,
            focused: false,
        })
    }

    /// Desenha o ringue com o chão em `floor` e começando em `left` (pixels de tela).
    /// Só redesenha quando algo do placar muda.
    pub fn draw(&mut self, scale: f32, view: &View, info: &Info, text: &mut GdiText, left: i32, floor: i32) {
        let key = ring::key(view, info);
        let layout = ring::layout(scale);
        let top = floor - layout.h;
        if self.shown && self.last == (key.clone(), left, top) {
            return;
        }
        self.last = (key, left, top);
        let l = ring::draw(&mut self.canvas, scale, view, info, text);
        unsafe {
            if self.dib_size != (l.w, l.h) {
                if !self.dib.is_null() {
                    DeleteObject(self.dib as HGDIOBJ);
                }
                let mut bmi: BITMAPINFO = zeroed();
                bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
                bmi.bmiHeader.biWidth = l.w;
                bmi.bmiHeader.biHeight = -l.h;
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
                self.dib_size = (l.w, l.h);
            }
            std::ptr::copy_nonoverlapping(self.canvas.px.as_ptr(), self.bits, self.canvas.px.len());
            let pos = POINT { x: left, y: top };
            let size = SIZE { cx: l.w, cy: l.h };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(self.hwnd, null_mut(), &pos, &size, self.mem_dc, &src, 0, &blend, ULW_ALPHA);
            if !self.shown {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.shown = true;
            }
        }
    }

    /// Pega o foco do teclado (o Windows só deixa se o Clawd acabou de receber um clique ou tecla;
    /// senão o ringue pede para clicar nele).
    pub fn focus(&self) {
        unsafe {
            SetForegroundWindow(self.hwnd);
            SetFocus(self.hwnd);
        }
    }

    /// Fica por cima das outras janelas (e o app põe os Clawds por cima dele).
    pub fn keep_on_top(&self) {
        if self.shown {
            unsafe {
                SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
            }
        }
    }
}

impl Drop for RingWin {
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
