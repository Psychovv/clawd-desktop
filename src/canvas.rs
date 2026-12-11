//! Tela de desenho em memória: pixels BGRA com alfa pré-multiplicado, o formato que o
//! Windows espera numa janela em camadas. Também desenha o balão de fala.

/// Máscara de texto (cobertura 0..255), feita pelo Windows (GDI) ou por um substituto nos testes.
#[derive(Clone)]
pub struct Mask {
    pub w: usize,
    pub h: usize,
    pub alpha: Vec<u8>,
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

/// Cor 0xAARRGGBB (alfa direto) → pré-multiplicada.
fn premultiply(argb: u32, coverage: u32) -> u32 {
    let a = ((argb >> 24) * coverage + 127) / 255;
    let r = ((argb >> 16) & 0xff) * a / 255;
    let g = ((argb >> 8) & 0xff) * a / 255;
    let b = (argb & 0xff) * a / 255;
    (a << 24) | (r << 16) | (g << 8) | b
}

/// Desenha `src` (pré-multiplicada) por cima de `dst`.
fn over(dst: u32, src: u32) -> u32 {
    let sa = src >> 24;
    if sa == 255 {
        return src;
    }
    if sa == 0 {
        return dst;
    }
    let inv = 255 - sa;
    let ch = |shift: u32| {
        let s = (src >> shift) & 0xff;
        let d = (dst >> shift) & 0xff;
        (s + (d * inv + 127) / 255).min(255) << shift
    };
    ch(24) | ch(16) | ch(8) | ch(0)
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Canvas { w, h, px: vec![0; w * h] }
    }

    pub fn resize(&mut self, w: usize, h: usize) {
        self.w = w;
        self.h = h;
        self.px = vec![0; w * h];
    }

    pub fn clear(&mut self) {
        self.px.fill(0);
    }

    /// Retângulo [x0, x1) × [y0, y1) em pixels.
    pub fn fill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, argb: u32) {
        let (x0, x1) = (x0.max(0) as usize, (x1.max(0) as usize).min(self.w));
        let (y0, y1) = (y0.max(0) as usize, (y1.max(0) as usize).min(self.h));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let src = premultiply(argb, 255);
        for y in y0..y1 {
            let row = &mut self.px[y * self.w + x0..y * self.w + x1];
            if src >> 24 == 255 {
                row.fill(src);
            } else {
                row.iter_mut().for_each(|p| *p = over(*p, src));
            }
        }
    }

    pub fn blit_mask(&mut self, x: i32, y: i32, mask: &Mask, argb: u32) {
        for my in 0..mask.h {
            let py = y + my as i32;
            if py < 0 || py as usize >= self.h {
                continue;
            }
            for mx in 0..mask.w {
                let px = x + mx as i32;
                let cov = mask.alpha[my * mask.w + mx] as u32;
                if cov == 0 || px < 0 || px as usize >= self.w {
                    continue;
                }
                let i = py as usize * self.w + px as usize;
                self.px[i] = over(self.px[i], premultiply(argb, cov));
            }
        }
    }

    /// Retângulo de cantos "em degrau" (combina com a pixel art), com borda.
    pub fn rounded(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, r: i32, fill: u32, border: u32) {
        let steps = [r, r / 2, r / 4];
        // borda
        self.fill(x0 + r, y0, x1 - r, y1, border);
        for (i, s) in steps.iter().enumerate() {
            let i = i as i32;
            self.fill(x0 + s, y0 + i, x1 - s, y0 + i + 1, border);
            self.fill(x0 + s, y1 - i - 1, x1 - s, y1 - i, border);
        }
        self.fill(x0, y0 + r, x1, y1 - r, border);
        self.fill(x0 + r / 4, y0 + r / 2 + 1, x1 - r / 4, y1 - r / 2 - 1, border);
        // miolo, 1px para dentro
        let (a0, b0, a1, b1) = (x0 + 1, y0 + 1, x1 - 1, y1 - 1);
        let r = (r - 1).max(1);
        self.fill(a0 + r, b0, a1 - r, b1, fill);
        self.fill(a0, b0 + r, a1, b1 - r, fill);
        self.fill(a0 + r / 2, b0 + r / 4 + 1, a1 - r / 2, b1 - r / 4 - 1, fill);
        self.fill(a0 + r / 4, b0 + r / 2, a1 - r / 4, b1 - r / 2, fill);
    }

    #[cfg(test)]
    /// Algum pixel visível em (x, y)? (Para saber se o clique pegou no Clawd.)
    pub fn opaque_at(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h && self.px[y as usize * self.w + x as usize] >> 24 > 16
    }

    /// Impressão digital barata do quadro, para não reenviar ao Windows um quadro igual.
    pub fn fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for p in self.px.iter().step_by(3) {
            h ^= *p as u64;
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_and_blends() {
        let mut c = Canvas::new(4, 4);
        c.fill(0, 0, 2, 2, 0xffff0000);
        assert_eq!(c.px[0], 0xffff0000);
        assert_eq!(c.px[3], 0);
        c.fill(0, 0, 1, 1, 0x800000ff);
        let p = c.px[0];
        assert_eq!(p >> 24, 255);
        assert!((p >> 16) & 0xff < 255 && p & 0xff > 0);
        // fora da tela não quebra
        c.fill(-5, -5, 100, 1, 0xff00ff00);
        assert!(c.opaque_at(3, 0));
        assert!(!c.opaque_at(3, 3));
    }

    #[test]
    fn mask_and_rounded() {
        let mut c = Canvas::new(20, 10);
        c.rounded(0, 0, 20, 10, 4, 0xff111111, 0xff888888);
        assert!(!c.opaque_at(0, 0));
        assert!(c.opaque_at(10, 5));
        let m = Mask { w: 2, h: 1, alpha: vec![255, 0] };
        c.blit_mask(5, 5, &m, 0xffffffff);
        assert_eq!(c.px[5 * 20 + 5], 0xffffffff);
        assert_ne!(c.fingerprint(), Canvas::new(20, 10).fingerprint());
    }
}
