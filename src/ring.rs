//! O ringue do duelo: cordas dos lados e o placar em cima (vida, especial, tempo, nomes),
//! mais a contagem e o resultado bem grandes. Os Clawds são desenhados nas janelas deles, por cima.

use crate::canvas::Canvas;
use crate::duel::{Outcome, Stage, View, ARENA_W};
use crate::render::TextRaster;

/// Espaço dos postes de cada lado da arena (pixels do sprite).
const SIDE: f32 = 5.0;
/// Altura do ringue inteiro (placar em cima, chão embaixo).
const HEIGHT: f32 = 84.0;
const POST_H: f32 = 26.0;
const PANEL: u32 = 0xd81b1730;
const PANEL_EDGE: u32 = 0xff3a3550;
const BAR_BACK: u32 = 0xff0e0b18;
const METER: u32 = 0xfffacc15;
const METER_FULL: u32 = 0xfffde68a;
const WHITE: u32 = 0xffffffff;
const HINT: u32 = 0xffc9c3e6;
const CALL: u32 = 0xfffacc15;

pub const KEYS_HINT: &str = "A/D andar · W pular · S defender · J soco · K voadora · L laser · I especial · U agarrar · Esc sair";

pub struct Info<'a> {
    pub names: [&'a str; 2],
    pub colors: [u32; 2],
    /// Qual dos dois é você.
    pub me: usize,
    /// O ringue tem o foco do teclado (senão pede para clicar).
    pub focused: bool,
    /// Aviso no lugar do resultado (ex.: "conectando…").
    pub notice: Option<&'a str>,
}

/// Onde fica cada coisa no quadro do ringue, em pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub w: i32,
    pub h: i32,
    /// x do começo da arena (x = 0 do duelo) dentro do quadro.
    pub arena_x: i32,
}

pub fn layout(scale: f32) -> Layout {
    let w = ((ARENA_W + 2.0 * SIDE) * scale).round() as i32;
    Layout { w, h: (HEIGHT * scale).round() as i32, arena_x: (SIDE * scale).round() as i32 }
}

/// Texto que resume o quadro: se não mudou, não precisa redesenhar.
pub fn key(view: &View, info: &Info) -> String {
    let f = &view.fighters;
    format!(
        "{:?}{}{:?}{:.2}{:.2}{:.2}{:.2}{}{:?}{}",
        view.stage,
        view.secs,
        view.outcome,
        f[0].hp,
        f[1].hp,
        (f[0].meter * 40.0).floor(),
        (f[1].meter * 40.0).floor(),
        info.focused,
        info.notice,
        // especial cheio pisca
        (f[0].meter >= 1.0 || f[1].meter >= 1.0) as u8 * (view.secs % 2) as u8,
    )
}

fn hp_color(hp: f32) -> u32 {
    if hp > 0.5 {
        0xff4ade80
    } else if hp > 0.25 {
        0xfffacc15
    } else {
        0xffef4444
    }
}

/// Texto com contorno escuro (para ler em cima de qualquer fundo), centralizado em `cx`.
fn outlined(canvas: &mut Canvas, text: &mut impl TextRaster, s: &str, px: i32, cx: i32, y: i32, color: u32) {
    let mask = text.mask(s, px, canvas.w as i32);
    let x = cx - mask.w as i32 / 2;
    let o = (px / 14).max(1);
    for (dx, dy) in [(-o, 0), (o, 0), (0, -o), (0, o), (-o, -o), (o, o), (-o, o), (o, -o)] {
        canvas.blit_mask(x + dx, y + dy, &mask, 0xff120b06);
    }
    canvas.blit_mask(x, y, &mask, color);
}

pub fn draw(canvas: &mut Canvas, scale: f32, view: &View, info: &Info, text: &mut impl TextRaster) -> Layout {
    let l = layout(scale);
    let s = scale;
    let u = |v: f32| (v * s).round() as i32;
    if canvas.w != l.w as usize || canvas.h != l.h as usize {
        canvas.resize(l.w as usize, l.h as usize);
    } else {
        canvas.clear();
    }
    let floor = l.h;
    let arena_w = u(ARENA_W);
    let (a0, a1) = (l.arena_x, l.arena_x + arena_w);
    let one = u(0.5).max(1);

    // postes e cordas (atrás dos lutadores)
    let post_top = floor - u(POST_H);
    for x in [a0 - u(3.5), a1 + u(1.5)] {
        canvas.fill(x, post_top, x + u(2.0), floor, PANEL_EDGE);
        canvas.fill(x - one, post_top - one, x + u(2.0) + one, post_top + u(1.5), 0xffef4444);
    }
    for (i, h) in [8.0, 15.0, 22.0].iter().enumerate() {
        let y = floor - u(*h);
        let color = if i == 1 { 0xa0ffffff } else { 0xc0ef4444 };
        canvas.fill(a0 - u(1.5), y, a1 + u(1.5), y + one, color);
    }

    // placar
    let panel_h = u(15.0);
    canvas.rounded(a0, 0, a1, panel_h, u(2.0).max(3), PANEL, PANEL_EDGE);
    let mid = (a0 + a1) / 2;
    let gap = u(14.0);
    let bar_w = (mid - gap) - (a0 + u(3.0));
    let (by0, by1) = (u(2.0), u(6.5));
    let (my0, my1) = (u(7.5), u(9.0));
    for i in 0..2 {
        let f = &view.fighters[i];
        // a barra de cada um cresce a partir da borda de fora
        let (x0, x1) = if i == 0 { (a0 + u(3.0), mid - gap) } else { (mid + gap, a1 - u(3.0)) };
        canvas.fill(x0 - one, by0 - one, x1 + one, by1 + one, info.colors[i]);
        canvas.fill(x0, by0, x1, by1, BAR_BACK);
        let fill = (bar_w as f32 * f.hp.clamp(0.0, 1.0)).round() as i32;
        if fill > 0 {
            let (f0, f1) = if i == 0 { (x0, x0 + fill) } else { (x1 - fill, x1) };
            canvas.fill(f0, by0, f1, by1, hp_color(f.hp));
        }
        canvas.fill(x0, my0, x1, my1, BAR_BACK);
        let full = f.meter >= 1.0;
        let mfill = (bar_w as f32 * f.meter.clamp(0.0, 1.0)).round() as i32;
        if mfill > 0 {
            let color = if full && view.secs.is_multiple_of(2) { METER_FULL } else { METER };
            let (f0, f1) = if i == 0 { (x0, x0 + mfill) } else { (x1 - mfill, x1) };
            canvas.fill(f0, my0, f1, my1, color);
        }
        let name = if i == info.me { format!("{} (você)", info.names[i]) } else { info.names[i].to_string() };
        let name = if full { format!("{name} · especial pronto!") } else { name };
        let px = u(3.0).max(10);
        let mask = text.mask(&name, px, bar_w.max(1));
        let x = if i == 0 { x0 } else { x1 - mask.w as i32 };
        canvas.blit_mask(x, u(9.8), &mask, WHITE);
    }
    // tempo no meio
    let clock = match view.stage {
        Stage::Fight => view.secs.to_string(),
        Stage::Countdown => "—".into(),
        _ => "fim".into(),
    };
    outlined(canvas, text, &clock, u(5.0).max(14), mid, u(2.5), WHITE);

    // linha das teclas (ou o pedido de clique)
    let hint_px = u(2.6).max(10);
    let (hint, color) = if info.focused { (KEYS_HINT, HINT) } else { ("clique aqui para controlar o seu Clawd com o teclado", CALL) };
    let mask = text.mask(hint, hint_px, arena_w);
    let (hw, hh) = (mask.w as i32 + u(4.0), mask.h as i32 + u(1.2));
    let hx = mid - hw / 2;
    let hy = panel_h + u(1.0);
    canvas.rounded(hx, hy, hx + hw, hy + hh, u(1.5).max(3), PANEL, if info.focused { PANEL_EDGE } else { CALL });
    canvas.blit_mask(hx + u(2.0), hy + u(0.6), &mask, color);

    // no meio, grande: contagem, resultado ou aviso
    let big = if let Some(n) = info.notice {
        Some(n.to_string())
    } else {
        match (view.stage, view.outcome) {
            (Stage::Countdown, _) => Some(view.secs.max(1).to_string()),
            (Stage::End | Stage::Over, Some(Outcome::Winner(w))) if w == info.me => Some("VOCÊ VENCEU!".into()),
            (Stage::End | Stage::Over, Some(Outcome::Winner(w))) => Some(format!("{} venceu", info.names[w])),
            (Stage::End | Stage::Over, Some(Outcome::Draw)) => Some("EMPATE!".into()),
            _ => None,
        }
    };
    if let Some(big) = big {
        let px = if big.chars().count() <= 2 { u(10.0) } else { u(6.5) };
        outlined(canvas, text, &big, px.max(16), mid, hy + hh + u(3.0), WHITE);
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::Mask;
    use crate::duel::Duel;

    struct Blocks;
    impl TextRaster for Blocks {
        fn mask(&mut self, text: &str, px: i32, max_w: i32) -> Mask {
            let w = (text.chars().count() as i32 * px / 2).min(max_w).max(1) as usize;
            Mask { w, h: px as usize, alpha: vec![255; w * px as usize] }
        }
    }

    fn info(focused: bool) -> Info<'static> {
        Info { names: ["Vini", "Ana"], colors: [0xffd97757, 0xff5b8def], me: 0, focused, notice: None }
    }

    #[test]
    fn the_arena_fits_and_the_floor_is_the_bottom() {
        let mut c = Canvas::new(1, 1);
        let view = Duel::new(0).view();
        let l = draw(&mut c, 3.0, &view, &info(true), &mut Blocks);
        assert_eq!((c.w as i32, c.h as i32), (l.w, l.h));
        assert_eq!(l.arena_x, 15);
        assert_eq!(l.w, ((ARENA_W + 10.0) * 3.0) as i32);
        // poste no chão, perto da borda esquerda
        assert!(c.opaque_at(l.arena_x - 6, l.h - 1));
        // o meio do chão fica livre (dá para clicar através)
        assert!(!c.opaque_at(l.w / 2, l.h - 2));
    }

    #[test]
    fn health_bars_shrink_toward_the_outside() {
        let mut c = Canvas::new(1, 1);
        let mut d = Duel::new(0);
        d.fighters[0].hp = 20.0;
        let view = d.view();
        let l = draw(&mut c, 3.0, &view, &info(true), &mut Blocks);
        let y = 3 * 4;
        let px = |x: i32| c.px[y as usize * c.w + x as usize];
        // esquerda: 20% perto da borda de fora, o resto vazio
        assert_eq!(px(l.arena_x + 12), 0xffef4444);
        assert_eq!(px(l.w / 2 - 50), BAR_BACK);
        // direita: cheia e verde
        assert_eq!(px(l.w / 2 + 50), 0xff4ade80);
    }

    #[test]
    fn the_key_only_changes_when_something_shows() {
        let d = Duel::new(0);
        let a = key(&d.view(), &info(true));
        assert_eq!(a, key(&d.view(), &info(true)));
        assert_ne!(a, key(&d.view(), &info(false)));
    }
}
