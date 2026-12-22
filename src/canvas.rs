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
    /// Coluna do desenho que cai na coluna 0 (para mostrar só um pedaço de algo mais largo).
    /// Vale para `fill` e `blit_mask`.
    pub ox: i32,
    /// O mesmo para as linhas.
    pub oy: i32,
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
    // dois canais por conta; `(v + 1 + v / 256) / 256` é `v / 255` exato para estes valores
    let inv = 255 - sa;
    let pair = |d: u32| {
        let v = (d & 0xff00ff) * inv + 0x7f007f;
        ((v + 0x010001 + ((v >> 8) & 0xff00ff)) >> 8) & 0xff00ff
    };
    src + (pair(dst) | pair(dst >> 8) << 8)
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Canvas { w, h, px: vec![0; w * h], ox: 0, oy: 0 }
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
        let (x0, x1) = (x0 - self.ox, x1 - self.ox);
        let (y0, y1) = (y0 - self.oy, y1 - self.oy);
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
        let (x, y) = (x - self.ox, y - self.oy);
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

    /// Retângulo de cantos redondos e lisos (borda com anti-serrilhado), em pixels com fração.
    pub fn fill_round(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, argb: u32) {
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let r = r.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
        let (py0, py1) = (y0.floor().max(0.0) as i32, (y1.ceil() as i32).min(self.h as i32));
        let (px0, px1) = (x0.floor().max(0.0) as i32, (x1.ceil() as i32).min(self.w as i32));
        if px0 >= px1 {
            return;
        }
        for py in py0..py1 {
            let cy = py as f32 + 0.5;
            let vy = (cy - y0).min(y1 - cy);
            let row = py as usize * self.w;
            if vy >= r {
                // fora da faixa dos cantos: só as pontas da linha são parciais
                let cov_y = (vy + 0.5).min(1.0);
                for px in px0..px1 {
                    let cx = px as f32 + 0.5;
                    let vx = (cx - x0).min(x1 - cx);
                    if vx >= 0.5 && px + 1 < px1 {
                        // miolo da linha de uma vez
                        let end = (px1 - 1).max(px + 1);
                        let mut last = px;
                        for q in px..end {
                            let qx = q as f32 + 0.5;
                            if (qx - x0).min(x1 - qx) < 0.5 {
                                break;
                            }
                            last = q + 1;
                        }
                        self.span(row, px as usize, last as usize, argb, cov_y);
                        for q in last..px1 {
                            let qx = q as f32 + 0.5;
                            let cov = ((qx - x0).min(x1 - qx) + 0.5).clamp(0.0, 1.0).min(cov_y);
                            self.span(row, q as usize, q as usize + 1, argb, cov);
                        }
                        break;
                    }
                    let cov = (vx + 0.5).clamp(0.0, 1.0).min(cov_y);
                    self.span(row, px as usize, px as usize + 1, argb, cov);
                }
                continue;
            }
            for px in px0..px1 {
                let cx = px as f32 + 0.5;
                let vx = (cx - x0).min(x1 - cx);
                let cov = if vx < r {
                    let (dx, dy) = (r - vx, r - vy);
                    (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0)
                } else {
                    (vy + 0.5).min(vx + 0.5).clamp(0.0, 1.0)
                };
                self.span(row, px as usize, px as usize + 1, argb, cov);
            }
        }
    }

    /// Pinta [a, b) da linha que começa em `row` com a cor coberta em `cov` (0..1).
    fn span(&mut self, row: usize, a: usize, b: usize, argb: u32, cov: f32) {
        if cov <= 0.0 || a >= b {
            return;
        }
        let src = premultiply(argb, (cov * 255.0).round() as u32);
        let px = &mut self.px[row + a..row + b];
        if src >> 24 == 255 {
            px.fill(src);
        } else {
            px.iter_mut().for_each(|p| *p = over(*p, src));
        }
    }

    /// Cola `src` (alfa pré-multiplicado) por cima, com o canto em (x, y).
    pub fn draw_over(&mut self, src: &Canvas, x: i32, y: i32) {
        for sy in 0..src.h {
            let dy = y + sy as i32;
            if dy < 0 || dy as usize >= self.h {
                continue;
            }
            for sx in 0..src.w {
                let dx = x + sx as i32;
                if dx < 0 || dx as usize >= self.w {
                    continue;
                }
                let s = src.px[sy * src.w + sx];
                if s >> 24 == 0 {
                    continue;
                }
                let i = dy as usize * self.w + dx as usize;
                self.px[i] = over(self.px[i], s);
            }
        }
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
    fn smooth_rounded_rects() {
        // sem canto e em pixels inteiros: igual ao retângulo comum
        let (mut a, mut b) = (Canvas::new(20, 12), Canvas::new(20, 12));
        a.fill_round(2.0, 3.0, 15.0, 10.0, 0.0, 0xff336699);
        b.fill(2, 3, 15, 10, 0xff336699);
        assert_eq!(a.px, b.px);
        // com canto: a ponta fica meio transparente, o miolo cheio, fora nada
        let mut c = Canvas::new(40, 40);
        c.fill_round(4.0, 4.0, 36.0, 36.0, 10.0, 0xffffffff);
        let alpha = |x: usize, y: usize| c.px[y * 40 + x] >> 24;
        assert_eq!(alpha(4, 4), 0);
        assert_eq!(alpha(20, 20), 255);
        assert_eq!(alpha(20, 4), 255);
        assert_eq!(alpha(4, 20), 255);
        assert!((1..255).contains(&alpha(6, 7)), "{}", alpha(6, 7));
        assert_eq!(alpha(3, 20) | alpha(36, 20) | alpha(20, 36), 0);
        // meio pixel na borda: meia cobertura
        let mut d = Canvas::new(10, 4);
        d.fill_round(0.0, 0.0, 5.5, 4.0, 0.0, 0xffffffff);
        assert!((120..=135).contains(&(d.px[5] >> 24)) && d.px[4] >> 24 == 255 && d.px[6] == 0);
        // pedaço fora da tela não quebra
        d.fill_round(-30.0, -30.0, 3.0, 50.0, 6.0, 0x80ff0000);
        d.fill_round(100.0, 0.0, 120.0, 4.0, 2.0, 0xffff0000);
    }

    /// A conta de dois canais por vez dá o mesmo que a de um por um.
    #[test]
    fn blending_is_exact() {
        for a in 0..=255u32 {
            for d in 0..=255u32 {
                let s = a / 2;
                let got = over(0xff000000 | d << 16 | (255 - d) << 8 | d, a << 24 | s << 16 | a << 8 | s);
                let want = |s: u32, d: u32| s + (d * (255 - a) + 127) / 255;
                assert_eq!(got, want(a, 255) << 24 | want(s, d) << 16 | want(a, 255 - d) << 8 | want(s, d), "{a} {d}");
            }
        }
    }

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
