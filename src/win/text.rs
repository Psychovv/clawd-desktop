//! Texto do balão desenhado pelo próprio Windows (GDI, Segoe UI), virando uma máscara de cobertura.

use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::canvas::Mask;
use crate::render::TextRaster;

use super::wide;

/// Guarda os últimos textos desenhados (balões, plaquinhas com nome, placar do duelo): com vários
/// Clawds na tela, cada quadro pede os mesmos textos de novo.
pub struct GdiText {
    /// (texto, altura, largura máxima, estilo) → máscara, do mais antigo ao mais recente.
    cache: Vec<(String, i32, i32, Style, Mask)>,
    cap: usize,
}

/// Letra: a de sempre (semi-negrito, centralizada) ou a do painel (normal ou forte, à esquerda).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Bubble,
    Regular,
    Bold,
}

impl Default for GdiText {
    fn default() -> Self {
        GdiText::with_cache(12)
    }
}

impl GdiText {
    /// Guarda até `cap` textos (o painel de configurações mostra bem mais que os balões).
    pub fn with_cache(cap: usize) -> GdiText {
        GdiText { cache: Vec::new(), cap: cap.max(1) }
    }

    fn get(&mut self, text: &str, px: i32, max_w: i32, style: Style) -> Mask {
        if let Some(i) = self.cache.iter().position(|(t, p, w, st, _)| t == text && *p == px && *w == max_w && *st == style) {
            let hit = self.cache.remove(i);
            let m = hit.4.clone();
            self.cache.push(hit);
            return m;
        }
        let m = unsafe { draw(text, px, max_w, style) };
        if self.cache.len() >= self.cap {
            self.cache.remove(0);
        }
        self.cache.push((text.to_string(), px, max_w, style, m.clone()));
        m
    }
}

impl TextRaster for GdiText {
    fn mask(&mut self, text: &str, px: i32, max_w: i32) -> Mask {
        self.get(text, px, max_w, Style::Bubble)
    }

    fn styled(&mut self, text: &str, px: i32, max_w: i32, bold: bool) -> Mask {
        self.get(text, px, max_w, if bold { Style::Bold } else { Style::Regular })
    }
}

unsafe fn draw(text: &str, px: i32, max_w: i32, style: Style) -> Mask {
    let empty = Mask { w: 1, h: 1, alpha: vec![0] };
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        return empty;
    }
    let face = wide("Segoe UI");
    let font = CreateFontW(
        -px,
        0,
        0,
        0,
        match style {
            Style::Regular => 400,
            Style::Bubble | Style::Bold => 600,
        },
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        ANTIALIASED_QUALITY as u32,
        (DEFAULT_PITCH | FF_DONTCARE) as u32,
        face.as_ptr(),
    );
    let old_font = SelectObject(dc, font as HGDIOBJ);
    let chars: Vec<u16> = text.encode_utf16().collect();
    let flags = DT_WORDBREAK | DT_NOPREFIX | if style == Style::Bubble { DT_CENTER } else { DT_LEFT };
    let mut rc = RECT { left: 0, top: 0, right: max_w, bottom: 0 };
    DrawTextW(dc, chars.as_ptr(), chars.len() as i32, &mut rc, flags | DT_CALCRECT);
    let (w, h) = (rc.right.clamp(1, max_w), rc.bottom.clamp(1, px * 6));

    let mut bmi: BITMAPINFO = zeroed();
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    let mut bits = null_mut();
    let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    let mut mask = empty;
    if !bmp.is_null() && !bits.is_null() {
        let old_bmp = SelectObject(dc, bmp as HGDIOBJ);
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
        pixels.fill(0);
        SetTextColor(dc, 0x00ff_ffff);
        SetBkMode(dc, TRANSPARENT as i32);
        let mut rc = RECT { left: 0, top: 0, right: w, bottom: h };
        DrawTextW(dc, chars.as_ptr(), chars.len() as i32, &mut rc, flags);
        GdiFlush();
        let alpha = pixels
            .iter()
            .map(|p| {
                let (r, g, b) = ((p >> 16) & 255, (p >> 8) & 255, p & 255);
                r.max(g).max(b) as u8
            })
            .collect();
        mask = Mask { w: w as usize, h: h as usize, alpha };
        SelectObject(dc, old_bmp);
        DeleteObject(bmp as HGDIOBJ);
    }
    SelectObject(dc, old_font);
    DeleteObject(font as HGDIOBJ);
    DeleteDC(dc);
    mask
}
