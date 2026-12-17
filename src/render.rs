//! Monta o quadro da janela do Clawd: o sprite (com espaço para os objetos dos dois lados) e,
//! por cima, o balão de fala, que nunca sai da tela. Diz onde a janela deve ficar.

use crate::canvas::{Canvas, Mask};
use crate::geom::Rect;
use crate::sim::Frame;
use crate::sprite::{self, Painter};

/// Quem desenha o texto (o Windows, com a fonte do sistema; nos testes, blocos).
pub trait TextRaster {
    /// Texto quebrado em linhas de até `max_w` pixels, com letra de `px` pixels de altura.
    fn mask(&mut self, text: &str, px: i32, max_w: i32) -> Mask;

    /// Igual a `mask`, com letra normal (`bold` falso) ou mais forte, alinhada à esquerda quando
    /// quebra em linhas. Quem não sabe fazer diferente usa a `mask` de sempre.
    fn styled(&mut self, text: &str, px: i32, max_w: i32, bold: bool) -> Mask {
        let _ = bold;
        self.mask(text, px, max_w)
    }
}

/// Objetos passam do quadro do sprite: até 18 pixels do sprite à esquerda/direita, 12 acima.
const SIDE: f32 = 18.0;
const ABOVE: f32 = 12.0;

const BUBBLE_FILL: u32 = 0xfffbfaff;
const BUBBLE_BORDER: u32 = 0xff2a2540;
const BUBBLE_TEXT: u32 = 0xff1b1411;
const TAG_FILL: u32 = 0xe02a2540;
const HP_BACK: u32 = 0xe0201a2e;
/// Quanto a área de pegar no ar passa do sprite, em pixels do sprite, e a cor dela (alfa 1: não
/// aparece, mas recebe o clique).
const CATCH_PAD: f32 = 10.0;
const CATCH_COLOR: u32 = 0x01000000;

pub struct Placed {
    /// Canto de cima/esquerdo da janela na tela e o tamanho dela.
    pub left: i32,
    pub top: i32,
    pub w: i32,
    pub h: i32,
    /// Balão, em coordenadas da janela (para clicar e fechar).
    pub bubble: Option<(i32, i32, i32, i32)>,
}

pub fn render(canvas: &mut Canvas, frame: &Frame, scale: f32, work: &Rect, text: &mut impl TextRaster) -> Placed {
    let s = scale;
    let sprite_w = sprite::W * s;
    let body_w = ((sprite::W + 2.0 * SIDE) * s).ceil() as i32;

    let bubble = frame.bubble.map(|t| {
        let font = (3.4 * s).round().max(10.0) as i32;
        let mask = text.mask(t, font, font * 11);
        let pad = (font as f32 * 0.4).round().max(3.0) as i32;
        (mask, pad)
    });
    let (bw, bh) = bubble.as_ref().map_or((0, 0), |(m, pad)| (m.w as i32 + 2 * pad, m.h as i32 + pad + pad / 2 + 2));
    let tail = (1.2 * s).round() as i32;

    let mut w = body_w.max(2 * bw + 8);
    w += w & 1;
    let ox = (w as f32 / 2.0 - sprite_w / 2.0).round();
    // O bico do balão aponta para logo acima da cabeça (y = 6 no sprite); na batalha, acima da
    // barra de vida.
    let crown = frame.kind.head_top() - frame.skin.above_head();
    let head = if frame.hp.is_some() { crown - 5.0 } else { crown - 2.0 };
    let tip = |oy: f32| (oy + head * s).round() as i32;
    let mut oy = (ABOVE * s).round();
    if bw > 0 && tip(oy) - tail - bh < 0 {
        oy += (bh + tail - tip(oy)) as f32;
    }
    let h = (oy + sprite::H * s).round() as i32;
    let left = frame.x.round() as i32 - ox as i32;
    let top = frame.feet.round() as i32 - h;

    if canvas.w != w as usize || canvas.h != h as usize {
        canvas.resize(w as usize, h as usize);
    } else {
        canvas.clear();
    }

    // voando: uma área quase invisível em volta dele pega o clique (o Windows só manda o clique
    // nos pixels que não são totalmente transparentes), para dar para pegar no ar
    if frame.catch_pad {
        let pad = CATCH_PAD * s;
        let (x0, x1) = ((ox - pad).max(0.0), (ox + sprite_w + pad).min(w as f32));
        let (y0, y1) = ((oy - pad).max(0.0), h as f32);
        canvas.fill_round(x0, y0, x1, y1, pad, CATCH_COLOR);
    }

    {
        let mut p = Painter::new(canvas, ox, oy, s, frame.flip);
        p.body = frame.body;
        p.kind = frame.kind;
        p.skin = frame.skin;
        if frame.turbo {
            sprite::draw_turbo(&mut p, frame.t);
        }
        sprite::draw(&mut p, frame.action, frame.t, frame.eyes);
    }

    // plaquinha com o nome do dono (visitante), quando não está falando
    if let (Some(tag), None) = (frame.tag, frame.bubble) {
        let font = (2.8 * s).round().max(9.0) as i32;
        let mask = text.mask(tag, font, font * 10);
        let pad = (font / 3).max(2);
        let (tw, th) = (mask.w as i32 + 2 * pad, mask.h as i32 + pad);
        let tx = (w - tw) / 2;
        let ty1 = (oy + head * s).round() as i32;
        canvas.rounded(tx, ty1 - th, tx + tw, ty1, 2, TAG_FILL, TAG_FILL);
        canvas.blit_mask(tx + pad, ty1 - th + pad / 2, &mask, 0xffffffff);
    }

    // barra de vida (batalha): verde, amarela, vermelha
    if let Some(hp) = frame.hp {
        let hp = hp.clamp(0.0, 1.0);
        let bw = (16.0 * s).round() as i32;
        let bx = (w - bw) / 2;
        let (by0, by1) = ((oy + (crown - 4.0) * s).round() as i32, (oy + (crown - 2.0) * s).round() as i32);
        canvas.fill(bx, by0, bx + bw, by1, HP_BACK);
        let pad = (s / 2.0).round().max(1.0) as i32;
        let color = if hp > 0.5 { 0xff4ade80 } else if hp > 0.25 { 0xfffacc15 } else { 0xffef4444 };
        let fill_w = ((bw - 2 * pad) as f32 * hp).round() as i32;
        if fill_w > 0 {
            canvas.fill(bx + pad, by0 + pad, bx + pad + fill_w, by1 - pad, color);
        }
    }

    let mut placed_bubble = None;
    if let Some((mask, pad)) = bubble {
        let center = left + w / 2;
        let min_left = work.left.round() as i32 + 4;
        let max_left = (work.right.round() as i32 - 4 - bw).max(min_left);
        let screen_left = (center - bw / 2).clamp(min_left, max_left);
        let bx = (screen_left - left).clamp(0, w - bw);
        let by1 = tip(oy) - tail;
        let by0 = by1 - bh;
        let r = (s * 1.2).round().max(3.0) as i32;
        canvas.rounded(bx, by0, bx + bw, by1, r, BUBBLE_FILL, BUBBLE_BORDER);
        // bico em degraus, apontando para a cabeça
        let tx = (w / 2).clamp(bx + r + tail, bx + bw - r - tail);
        for i in 0..tail {
            let half = tail - i;
            canvas.fill(tx - half - 1, by1 - 1 + i, tx + half + 1, by1 + i, BUBBLE_BORDER);
            canvas.fill(tx - half, by1 - 1 + i, tx + half, by1 + i, BUBBLE_FILL);
        }
        canvas.fill(tx - 1, by1 - 1 + tail, tx + 1, by1 + tail, BUBBLE_BORDER);
        canvas.blit_mask(bx + pad, by0 + pad / 2 + 1, &mask, BUBBLE_TEXT);
        placed_bubble = Some((bx, by0, bx + bw, by1));
    }

    Placed { left, top, w, h, bubble: placed_bubble }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::behavior::Action;

    struct Blocks;
    impl TextRaster for Blocks {
        fn mask(&mut self, text: &str, px: i32, max_w: i32) -> Mask {
            let w = (text.chars().count() as i32 * px / 2).min(max_w) as usize;
            Mask { w, h: px as usize, alpha: vec![255; w * px as usize] }
        }
    }

    fn frame(x: f32, bubble: Option<&str>) -> Frame<'_> {
        Frame { x, feet: 1040.0, action: Action::Idle, t: 0, flip: false, eyes: (0.0, 0.0), bubble, turbo: false, body: crate::sprite::ORANGE, kind: crate::sprite::Kind::Clawd, skin: crate::sprite::Skin::None, tag: None, hp: None, catch_pad: false }
    }

    const WORK: Rect = Rect::new(0.0, 0.0, 1920.0, 1040.0);

    #[test]
    fn in_the_air_an_invisible_pad_makes_him_easier_to_catch() {
        let s = 3.0;
        let mut c = Canvas::new(1, 1);
        let mut flying = frame(500.0, None);
        flying.action = Action::Fall;
        let catchable = |c: &Canvas| c.px.iter().filter(|p| *p >> 24 > 0).count();
        render(&mut c, &flying, s, &WORK, &mut Blocks);
        let normal = catchable(&c);
        flying.catch_pad = true;
        let p = render(&mut c, &flying, s, &WORK, &mut Blocks);
        let padded = catchable(&c);
        assert!(padded > normal * 2, "{normal} → {padded}");
        // a área nova é invisível (alfa 1): só pega o clique
        assert!(c.px.iter().all(|p| p >> 24 == 0 || p >> 24 == 1 || *p >> 24 > 16));
        // dá para clicar a uns 8 pixels do sprite de distância, dos lados
        let sprite_left = (p.w as f32 / 2.0 - sprite::W * s / 2.0) as i32;
        let y = p.h - (8.0 * s) as i32;
        assert!(c.px[(y * p.w + sprite_left - (8.0 * s) as i32) as usize] >> 24 >= 1);
    }

    #[test]
    fn the_window_sits_on_the_feet_line_with_the_sprite_at_x() {
        let mut c = Canvas::new(1, 1);
        let p = render(&mut c, &frame(500.0, None), 3.0, &WORK, &mut Blocks);
        assert_eq!(p.top + p.h, 1040);
        assert_eq!((c.w as i32, c.h as i32), (p.w, p.h));
        // pé esquerdo (x = 5 no sprite) no último pixel da janela
        let foot_x = 500 + 5 * 3 + 1 - p.left;
        assert!(c.opaque_at(foot_x, p.h - 1));
        assert!(p.bubble.is_none());
    }

    #[test]
    fn battle_shows_a_health_bar() {
        let mut f = frame(500.0, None);
        f.hp = Some(0.4);
        let mut c = Canvas::new(1, 1);
        let p = render(&mut c, &f, 3.0, &WORK, &mut Blocks);
        let y = p.h - 16 * 3 + 3 * 3;
        // metade esquerda pintada de amarelo (40%), a direita só o fundo
        let left = c.px[(y as usize) * c.w + (p.w / 2 - 20) as usize];
        let right = c.px[(y as usize) * c.w + (p.w / 2 + 20) as usize];
        assert_eq!(left, 0xfffacc15);
        assert_eq!(right >> 24, HP_BACK >> 24, "só o fundo escuro, meio transparente");
    }

    #[test]
    fn visitors_get_their_color_and_a_name_tag() {
        let mut c = Canvas::new(1, 1);
        let mut f = frame(500.0, None);
        f.body = crate::sprite::PALETTE[0];
        f.tag = Some("Beto");
        let p = render(&mut c, &f, 3.0, &WORK, &mut Blocks);
        let body = 500 + 8 * 3 - p.left;
        let px = c.px[(p.h as usize - 16 * 3 + 9 * 3) * c.w + body as usize];
        assert_eq!(px, crate::sprite::PALETTE[0]);
        // plaquinha acima da cabeça, no meio
        let tag_y = p.h - 16 * 3 + 6 * 3 - 8;
        assert!(c.opaque_at(p.w / 2, tag_y));
    }

    #[test]
    fn the_bubble_stays_on_screen_near_the_edges() {
        let mut c = Canvas::new(1, 1);
        let text = "uma frase bem comprida para o balão";
        for x in [0.0, 1860.0] {
            let p = render(&mut c, &frame(x, Some(text)), 3.0, &WORK, &mut Blocks);
            let (b0, by0, b1, by1) = p.bubble.unwrap();
            assert!(p.left + b0 >= 0 && p.left + b1 <= 1920, "x={x}: {} {}", p.left + b0, p.left + b1);
            assert!(by0 >= 0 && by1 < p.h);
            assert!(c.opaque_at((b0 + b1) / 2, (by0 + by1) / 2));
        }
    }
}
