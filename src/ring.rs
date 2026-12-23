//! O ringue do duelo: cordas dos lados e o placar em cima (vida, barra de super, tempo, rounds,
//! nomes), mais a contagem, as faixas grandes ("ROUND 2", "K.O.!") e o resultado. Também desenha o
//! que voa pela arena: a bola de laser, o raio do super e as faíscas das pancadas. Os Clawds são
//! desenhados nas janelas deles, por cima.

use crate::behavior::{self, Action};
use crate::canvas::Canvas;
use crate::duel::{Finish, Outcome, Stage, View, ARENA_W, BANNER_MS, MAX_METER};
use crate::render::TextRaster;

/// Espaço dos postes de cada lado da arena (pixels do sprite).
const SIDE: f32 = 5.0;
/// Altura do ringue inteiro (placar em cima, chão embaixo).
const HEIGHT: f32 = 88.0;
const POST_H: f32 = 26.0;
const PANEL: u32 = 0xd81b1730;
const PANEL_EDGE: u32 = 0xff3a3550;
const BAR_BACK: u32 = 0xff0e0b18;
const METER: u32 = 0xfffacc15;
const METER_FULL: u32 = 0xfffde68a;
const WHITE: u32 = 0xffffffff;
const HINT: u32 = 0xffc9c3e6;
const CALL: u32 = 0xfffacc15;
const COMBO: u32 = 0xfffb923c;
const WIN_DOT: u32 = 0xfffacc15;
const RED: u32 = 0xffef4444;
const YELLOW: u32 = 0xfffde68a;

pub const KEYS_HINT: &str = "A/D andar (para trás defende) · S agachar · W pular · J soco · K chute · U agarrar · I especial · Esc sair";
pub const MOVES_HINT: &str = "↓ → J bola de laser (L) · → ↓ → J gancho (O) · ↓ ← K rasteira (P) · ↓ → ↓ → J super (2 barras)";

pub struct Info<'a> {
    pub names: [&'a str; 2],
    pub colors: [u32; 2],
    /// Título de cada um pelas vitórias ("Faixa preta"), se tiver.
    pub titles: [&'a str; 2],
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

/// Fase do raio do super (0: não tem; depois muda a cada piscada).
pub fn beam_phase(view: &View, i: usize) -> Option<u64> {
    let f = &view.fighters[i];
    let q = f.t as f32 / behavior::SUPER_MS as f32;
    (f.action == Action::Super && (0.3..0.9).contains(&q)).then_some(f.t / 70)
}

/// A faixa grande no meio (contagem, "ROUND 2", "K.O.!", resultado).
fn banner(view: &View, info: &Info) -> Option<String> {
    if let Some(n) = info.notice {
        return Some(n.to_string());
    }
    if view.flash.is_some() {
        return Some("SUPER!".into());
    }
    let finish = |f: Finish| match f {
        Finish::Ko => "K.O.!",
        Finish::Perfect => "PERFEITO!",
        Finish::Time => "TEMPO!",
    };
    let multi = view.need > 1;
    match (view.stage, view.outcome) {
        (Stage::Countdown, _) if !multi => Some(view.secs.max(1).to_string()),
        (Stage::Countdown, _) if view.secs <= 1 => Some("LUTEM!".into()),
        (Stage::Countdown, _) => {
            let last = view.fighters.iter().all(|f| f.wins + 1 >= view.need);
            Some(if last { "ROUND FINAL".into() } else { format!("ROUND {}", view.round) })
        }
        (Stage::Fight, _) if view.stage_t < 500 => Some("LUTEM!".into()),
        (Stage::RoundEnd | Stage::End, _) if view.stage_t < BANNER_MS && view.finish.is_some() => view.finish.map(|f| finish(f).to_string()),
        (Stage::RoundEnd, _) => {
            let won: Vec<usize> = (0..2).filter(|&i| view.fighters[i].action == Action::Celebrate).collect();
            Some(match won.as_slice() {
                [w] if *w == info.me => "VOCÊ GANHOU O ROUND!".into(),
                [w] => format!("{} ganhou o round", info.names[*w]),
                _ => "round empatado".into(),
            })
        }
        (Stage::End | Stage::Over, Some(Outcome::Winner(w))) if w == info.me => Some("VOCÊ VENCEU!".into()),
        (Stage::End | Stage::Over, Some(Outcome::Winner(w))) => Some(format!("{} venceu", info.names[w])),
        (Stage::End | Stage::Over, Some(Outcome::Draw)) => Some("EMPATE!".into()),
        _ => None,
    }
}

/// Texto que resume o quadro: se não mudou, não precisa redesenhar.
pub fn key(view: &View, info: &Info) -> String {
    let f = &view.fighters;
    let shots: Vec<String> = view.shots.iter().map(|s| format!("{:.0}", s.x * 2.0)).collect();
    format!(
        "{:?}{}{:?}{:.2}{:.2}{:.2}{:.2}{}{:?}{}|{}{}{}{}|{:?}|{}|{:?}|{:?}{:?}|{:?}",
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
        f[0].wins,
        f[1].wins,
        f[0].hits,
        f[1].hits,
        banner(view, info),
        shots.join(","),
        view.spark.map(|s| (s.x as i32, s.age / 40)),
        beam_phase(view, 0),
        beam_phase(view, 1),
        view.flash,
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

/// Estrela de pancada: um "+" com pontas, do tamanho `r` (pixels de tela).
pub fn burst(canvas: &mut Canvas, cx: i32, cy: i32, r: i32, color: u32, core: u32) {
    let t = (r / 3).max(1);
    canvas.fill(cx - r, cy - t / 2, cx + r + 1, cy + t / 2 + 1, color);
    canvas.fill(cx - t / 2, cy - r, cx + t / 2 + 1, cy + r + 1, color);
    let d = r * 2 / 3;
    for (sx, sy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        let (x, y) = (cx + sx * d, cy + sy * d);
        canvas.fill(x - t / 2, y - t / 2, x + t / 2 + 1, y + t / 2 + 1, color);
    }
    canvas.fill(cx - t, cy - t, cx + t + 1, cy + t + 1, core);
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
    // ponto da arena (x do duelo, altura acima do chão) → pixel do quadro
    let at = |x: f32, y: f32| (l.arena_x + u(x), floor - u(y));

    // super: a arena escurece
    if view.flash.is_some() {
        canvas.fill(a0, u(15.0), a1, floor, 0x99000000);
    }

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

    // raio do super: da frente de quem solta até a ponta da arena
    for i in 0..2 {
        if let Some(phase) = beam_phase(view, i) {
            let f = &view.fighters[i];
            let front = if f.facing > 0 { f.x + 19.0 } else { f.x + 1.0 };
            let (x0, x1) = if f.facing > 0 { (front, ARENA_W) } else { (0.0, front) };
            let wob = (phase % 2) as f32;
            let (bx0, by0) = at(x0, f.y + 11.0 + wob);
            let (bx1, by1) = at(x1, f.y + 2.0 - wob);
            canvas.fill(bx0, by0, bx1, by1, RED);
            let (_, cy0) = at(0.0, f.y + 8.0);
            let (_, cy1) = at(0.0, f.y + 5.0);
            canvas.fill(bx0, cy0, bx1, cy1, YELLOW);
        }
    }

    // bolas de laser: a bola e um rastro atrás
    for shot in &view.shots {
        let (cx, cy) = at(shot.x, 8.0);
        let r = u(2.5).max(3);
        for k in 1..=3 {
            let tx = cx - shot.dir as i32 * k * r;
            let a = 0xff - k as u32 * 0x40;
            let tr = r - k * r / 4;
            canvas.fill(tx - tr, cy - tr / 2, tx + tr, cy + tr / 2 + 1, (a << 24) | (info.colors[shot.owner] & 0xffffff));
        }
        canvas.fill(cx - r, cy - r + one, cx + r, cy + r - one, RED);
        canvas.fill(cx - r + one, cy - r, cx + r - one, cy + r, RED);
        canvas.fill(cx - r / 2, cy - r / 2, cx + r / 2, cy + r / 2, YELLOW);
    }

    // faísca do último golpe
    if let Some(sp) = view.spark {
        let (cx, cy) = at(sp.x, sp.y);
        let grow = 1.0 + sp.age as f32 / 150.0;
        let (size, color, core) = match sp.kind {
            1 => (2.5, 0xff93c5fd, WHITE),
            2 => (5.0, YELLOW, WHITE),
            _ => (3.5, YELLOW, WHITE),
        };
        if sp.age < 220 {
            burst(canvas, cx, cy, u(size * grow), color, core);
        }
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
        // barra de super: dois níveis
        let seg_gap = u(1.0).max(1);
        let seg_w = (bar_w - seg_gap) / 2;
        for level in 0..2 {
            let (s0, s1) = if i == 0 {
                (x0 + level * (seg_w + seg_gap), x0 + level * (seg_w + seg_gap) + seg_w)
            } else {
                (x1 - level * (seg_w + seg_gap) - seg_w, x1 - level * (seg_w + seg_gap))
            };
            canvas.fill(s0, my0, s1, my1, BAR_BACK);
            let part = (f.meter - level as f32).clamp(0.0, 1.0);
            let mfill = (seg_w as f32 * part).round() as i32;
            if mfill > 0 {
                let color = if part >= 1.0 && view.secs.is_multiple_of(2) { METER_FULL } else { METER };
                let (f0, f1) = if i == 0 { (s0, s0 + mfill) } else { (s1 - mfill, s1) };
                canvas.fill(f0, my0, f1, my1, color);
            }
        }
        // rounds ganhos: bolinhas perto do relógio
        if view.need > 1 {
            let r = u(1.0).max(2);
            for k in 0..view.need as i32 {
                let cx = if i == 0 { mid - gap - u(2.0) - k * u(3.0) } else { mid + gap + u(2.0) + k * u(3.0) };
                let cy = u(11.5);
                let color = if (k as u8) < f.wins { WIN_DOT } else { BAR_BACK };
                canvas.fill(cx - r, cy - r, cx + r, cy + r, PANEL_EDGE);
                canvas.fill(cx - r + 1, cy - r + 1, cx + r - 1, cy + r - 1, color);
            }
        }
        let mut name = if i == info.me { format!("{} (você)", info.names[i]) } else { info.names[i].to_string() };
        if f.meter >= MAX_METER {
            name.push_str(" · SUPER pronto!");
        } else if f.meter >= 1.0 {
            name.push_str(" · especial pronto!");
        } else if !info.titles[i].is_empty() {
            name.push_str(" · ");
            name.push_str(info.titles[i]);
        }
        let px = u(3.0).max(10);
        let dots = if view.need > 1 { u(3.0) * view.need as i32 + u(2.0) } else { 0 };
        let mask = text.mask(&name, px, (bar_w - dots).max(1));
        let x = if i == 0 { x0 } else { x1 - mask.w as i32 };
        canvas.blit_mask(x, u(9.8), &mask, WHITE);
    }
    // tempo no meio
    let clock = match view.stage {
        Stage::Fight => view.secs.to_string(),
        Stage::Countdown | Stage::RoundEnd => "—".into(),
        _ => "fim".into(),
    };
    outlined(canvas, text, &clock, u(5.0).max(14), mid, u(2.5), WHITE);

    // teclas (duas linhas) ou o pedido de clique
    let hint_px = u(2.5).max(10);
    let lines: Vec<(&str, u32)> = if info.focused { vec![(KEYS_HINT, HINT), (MOVES_HINT, HINT)] } else { vec![("clique aqui para controlar o seu Clawd com o teclado", CALL)] };
    let masks: Vec<_> = lines.iter().map(|(t, _)| text.mask(t, hint_px, arena_w)).collect();
    let hw = masks.iter().map(|m| m.w as i32).max().unwrap_or(0) + u(4.0);
    let line_h = masks.first().map_or(0, |m| m.h as i32);
    let hh = line_h * masks.len() as i32 + u(1.2);
    let hx = mid - hw / 2;
    let hy = panel_h + u(1.0);
    canvas.rounded(hx, hy, hx + hw, hy + hh, u(1.5).max(3), PANEL, if info.focused { PANEL_EDGE } else { CALL });
    for (k, (mask, (_, color))) in masks.iter().zip(lines.iter()).enumerate() {
        canvas.blit_mask(mid - mask.w as i32 / 2, hy + u(0.6) + k as i32 * line_h, mask, *color);
    }

    // contador de combo do lado de quem está batendo
    for i in 0..2 {
        let hits = view.fighters[i].hits;
        if hits >= 2 {
            let cx = if i == 0 { a0 + arena_w / 5 } else { a1 - arena_w / 5 };
            outlined(canvas, text, &format!("{hits} HITS!"), u(4.5).max(14), cx, hy + hh + u(2.0), COMBO);
        }
    }

    // no meio, grande: contagem, faixa do round, resultado ou aviso
    if let Some(big) = banner(view, info) {
        let px = if big.chars().count() <= 2 { u(10.0) } else { u(6.5) };
        let color = if view.flash.is_some() || big.starts_with("K.O") || big.starts_with("PERFEITO") { YELLOW } else { WHITE };
        outlined(canvas, text, &big, px.max(16), mid, hy + hh + u(3.0), color);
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
        Info { names: ["Vini", "Ana"], colors: [0xffd97757, 0xff5b8def], titles: ["", "Faixa preta"], me: 0, focused, notice: None }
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

    #[test]
    fn banners_for_rounds_knockouts_and_the_super() {
        let i = info(true);
        let mut v = crate::duel::Duel::with_rules(crate::duel::Rules::new(3), 0).view();
        assert_eq!(banner(&v, &i).as_deref(), Some("ROUND 1"));
        v.secs = 1;
        assert_eq!(banner(&v, &i).as_deref(), Some("LUTEM!"));
        v.secs = 3;
        v.round = 3;
        v.fighters[0].wins = 1;
        v.fighters[1].wins = 1;
        assert_eq!(banner(&v, &i).as_deref(), Some("ROUND FINAL"));
        v.stage = Stage::RoundEnd;
        v.finish = Some(Finish::Perfect);
        v.stage_t = 100;
        assert_eq!(banner(&v, &i).as_deref(), Some("PERFEITO!"));
        v.stage_t = BANNER_MS + 10;
        v.fighters[1].action = Action::Celebrate;
        assert_eq!(banner(&v, &i).as_deref(), Some("Ana ganhou o round"));
        v.flash = Some(0);
        assert_eq!(banner(&v, &i).as_deref(), Some("SUPER!"));
        // luta de um round só: contagem em números
        let v = Duel::new(0).view();
        assert_eq!(banner(&v, &i).as_deref(), Some("3"));
    }

    #[test]
    fn shots_sparks_combos_and_round_dots_show_up() {
        let mut c = Canvas::new(1, 1);
        let mut v = crate::duel::Duel::with_rules(crate::duel::Rules::new(3), 0).view();
        v.stage = Stage::Fight;
        v.stage_t = 5000;
        let l = draw(&mut c, 3.0, &v, &info(true), &mut Blocks);
        let before = c.px.clone();
        // a bola no meio da arena, na altura dela
        v.shots = vec![crate::duel::ShotView { x: 100.0, dir: 1, owner: 0 }];
        draw(&mut c, 3.0, &v, &info(true), &mut Blocks);
        assert!(c.opaque_at(l.arena_x + 300, l.h - 24));
        assert!(!before.iter().zip(c.px.iter()).all(|(a, b)| a == b));
        // faísca
        v.shots.clear();
        v.spark = Some(crate::duel::Spark { x: 50.0, y: 10.0, kind: 2, age: 0 });
        draw(&mut c, 3.0, &v, &info(true), &mut Blocks);
        assert!(c.opaque_at(l.arena_x + 150, l.h - 30));
        // round ganho: a bolinha acende
        v.fighters[0].wins = 1;
        let k = key(&v, &info(true));
        draw(&mut c, 3.0, &v, &info(true), &mut Blocks);
        let mid = l.w / 2;
        let gap = 14 * 3;
        assert_eq!(c.px[(11.5f32 * 3.0) as usize * c.w + (mid - gap - 6) as usize], WIN_DOT);
        v.fighters[0].hits = 3;
        assert_ne!(k, key(&v, &info(true)), "o combo redesenha");
    }
}
