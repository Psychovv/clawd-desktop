//! Janelinha de um brinquedo (biscoito, cesta…): em camadas, por cima de tudo, sem roubar o
//! foco, do tamanho do desenho. A lógica fica em `crate::toys`.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::canvas::Canvas;
use crate::toys::Toy;

pub struct ToyWin {
    pub hwnd: HWND,
    pub toy: Toy,
    canvas: Canvas,
    mem_dc: HDC,
    dib: HBITMAP,
    bits: *mut u32,
    dib_size: (i32, i32),
    last: (u64, i32, i32),
    shown: bool,
}

impl ToyWin {
    pub fn new(hwnd: HWND, toy: Toy) -> ToyWin {
        ToyWin { hwnd, toy, canvas: Canvas::new(1, 1), mem_dc: unsafe { CreateCompatibleDC(null_mut()) }, dib: null_mut(), bits: null_mut(), dib_size: (0, 0), last: (0, 0, 0), shown: false }
    }

    pub fn hide(&mut self) {
        if self.shown {
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            self.shown = false;
        }
    }

    pub fn draw(&mut self) {
        self.toy.draw(&mut self.canvas);
        let (w, h) = (self.canvas.w as i32, self.canvas.h as i32);
        let (left, top) = (self.toy.x.round() as i32, (self.toy.y - h as f32).round() as i32);
        let fp = self.canvas.fingerprint();
        if self.shown && self.last == (fp, left, top) {
            return;
        }
        self.last = (fp, left, top);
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
            std::ptr::copy_nonoverlapping(self.canvas.px.as_ptr(), self.bits, self.canvas.px.len());
            let pos = POINT { x: left, y: top };
            let size = SIZE { cx: w, cy: h };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(self.hwnd, null_mut(), &pos, &size, self.mem_dc, &src, 0, &blend, ULW_ALPHA);
            if !self.shown {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.shown = true;
            }
        }
    }

    pub fn keep_on_top(&self) {
        if self.shown {
            unsafe {
                SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
            }
        }
    }
}

impl Drop for ToyWin {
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
