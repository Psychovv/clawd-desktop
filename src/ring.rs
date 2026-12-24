//! O ringue do duelo: cordas dos lados e o placar em cima (vida, barra de super, tempo, rounds,
//! nomes), mais a contagem, as faixas grandes ("ROUND 2", "K.O.!") e o resultado. Também desenha o
//! que voa pela arena: a bola de laser, o barril, a corda do arpéu, a onda do terremoto, o raio do
//! super e as faíscas das pancadas. Os Clawds são desenhados nas janelas deles, por cima.
//!
//! Atrás de tudo pode ter um cenário (`scenes`).

pub mod scenes;

use crate::behavior::{self, Action};
use crate::canvas::Canvas;
use crate::duel::{moves, Finish, Outcome, ShotKind, Stage, View, ARENA_W, BANNER_MS, MAX_METER};
use crate::render::TextRaster;
use crate::sprite;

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
const YELLOW: u32 = 0xfffde68a;
/// Altura do placar.
const BOARD: f32 = 15.0;

pub const KEYS_HINT: &str = "A/D andar (para trás defende) · S agachar · W pular · J soco · K chute · U agarrar · I especial · Esc sair";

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
    /// Relógio (ms) que move o cenário; parado em 0 com os efeitos reduzidos.
    pub clock: u64,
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

/// A ponta do arpéu ou a onda do terremoto desse lutador, se está no ar: até onde foi e quanto já
/// gastou (0 a 1).
fn long_arm(view: &View, i: usize) -> Option<(f32, f32)> {
    let f = &view.fighters[i];
    match f.action {
        Action::Hook => moves::hook_len(f.t).map(|len| (len, 0.0)),
        Action::Quake => moves::quake_len(f.t),
        _ => None,
    }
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
    let shots: Vec<String> = view.shots.iter().map(|s| format!("{:.0},{:.0}", s.x * 2.0, s.y * 2.0)).collect();
    format!(
        "{:?}{}{:?}{:.2}{:.2}{:.2}{:.2}{}{:?}{}|{}{}{}{}|{:?}|{}|{:?}|{:?}{:?}|{:?}|{:?}{:?}{:?}",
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
        // (a corda fica presa nele: se ele anda, ela anda)
        [0, 1].map(|i| long_arm(view, i).map(|(len, _)| ((view.fighters[i].x + len) * 4.0) as i32)),
        view.scene,
        view.scene.phase(info.clock),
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

/// O que voa pela arena, para o ringue e para o cartaz do painel: as bolas, os raios, a corda do
/// arpéu e a onda do terremoto. `at` leva da arena para a tela e `s` é o tamanho de um pixel.
pub fn flying(canvas: &mut Canvas, view: &View, colors: [u32; 2], s: f32, at: impl Fn(f32, f32) -> (i32, i32)) {
    let one = ((0.5 * s).round() as i32).max(1);
    let mut rect = |x0: f32, y0: f32, x1: f32, y1: f32, color: u32| {
        let ((px0, py0), (px1, py1)) = (at(x0, y0), at(x1, y1));
        canvas.fill(px0, py0, px1.max(px0 + 1), py1.max(py0 + 1), color);
    };
    for i in 0..2 {
        let f = &view.fighters[i];
        let (mid, dir) = (f.x + sprite::W / 2.0, f.facing as f32);
        // raio do super: da frente de quem solta até a ponta da arena
        if let Some(phase) = beam_phase(view, i) {
            let (edge, core) = f.who.beam();
            let (x0, x1) = if f.facing > 0 { (f.x + 19.0, ARENA_W) } else { (0.0, f.x + 1.0) };
            let wob = (phase % 2) as f32;
            rect(x0, f.y + 11.0 + wob, x1, f.y + 2.0 - wob, edge);
            rect(x0, f.y + 8.0, x1, f.y + 5.0, core);
        }
        match (f.action, long_arm(view, i)) {
            (Action::Hook, Some((len, _))) => {
                // corrente: um elo claro, um escuro, e a ponta com as garras
                let mut d = 12.0;
                let mut k = 0;
                while d < len - 1.0 {
                    let x = mid + dir * d;
                    let (h, color) = if k % 2 == 0 { (1.6, 0xffd5dbe3) } else { (0.8, 0xff94a3b8) };
                    rect(x - 0.8, f.y + 6.0 + h / 2.0, x + 0.8, f.y + 6.0 - h / 2.0, color);
                    d += 1.6;
                    k += 1;
                }
                let x = mid + dir * len;
                let mut part = |a: f32, b: f32, y0: f32, y1: f32, color: u32| {
                    let (a, b) = (x + dir * a, x + dir * b);
                    rect(a.min(b), f.y + y0, a.max(b), f.y + y1, color);
                };
                part(-1.5, 1.5, 7.0, 5.0, 0xffe2e8f0);
                part(0.0, 1.5, 10.0, 2.0, 0xffe2e8f0);
                part(-2.0, 0.5, 10.0, 8.8, 0xffcbd5e1);
                part(-2.0, 0.5, 3.2, 2.0, 0xffcbd5e1);
                part(-2.6, -1.4, 9.4, 7.8, 0xffcbd5e1);
                part(-2.6, -1.4, 4.2, 2.6, 0xffcbd5e1);
            }
            (Action::Quake, Some((len, spent))) => {
                // o chão levanta na ponta da onda e vai baixando atrás dela, para os dois lados
                let fade = |color: u32, a: f32| ((255.0 * a.clamp(0.0, 1.0)) as u32) << 24 | (color & 0xffffff);
                for side in [-1.0, 1.0] {
                    for k in 0..6 {
                        let d = len - 4.0 * k as f32;
                        let x = mid + side * d;
                        if d < 9.0 || !(1.0..ARENA_W - 1.0).contains(&x) {
                            continue;
                        }
                        let a = (1.0 - k as f32 / 6.0) * (1.3 - spent);
                        let tall = (7.0 - 1.3 * k as f32) * (1.0 - 0.4 * spent);
                        rect(x - 1.8, tall * 0.6, x + 1.8, 0.0, fade(0xff8a6a4a, a));
                        rect(x - 1.0, tall, x + 1.0, 0.0, fade(0xffc4a57e, a));
                        rect(x + side * 1.6 - 0.6, tall + 2.0, x + side * 1.6 + 0.6, tall + 0.8, fade(0xffe7d3b4, a));
                    }
                }
            }
            _ => {}
        }
    }

    // bolas: a de laser, o barril e o tiro do astronauta, com um rastro atrás
    for shot in &view.shots {
        let (cx, cy) = at(shot.x, shot.y);
        let r = ((2.5 * s).round() as i32).max(3);
        let color = colors[shot.owner] & 0xffffff;
        match shot.kind {
            ShotKind::Laser => {
                for k in 1..=3 {
                    let tx = cx - shot.dir as i32 * k * r;
                    let a = 0xff - k as u32 * 0x40;
                    let tr = r - k * r / 4;
                    canvas.fill(tx - tr, cy - tr / 2, tx + tr, cy + tr / 2 + 1, (a << 24) | color);
                }
                canvas.fill(cx - r, cy - r + one, cx + r, cy + r - one, 0xffef4444);
                canvas.fill(cx - r + one, cy - r, cx + r - one, cy + r, 0xffef4444);
                canvas.fill(cx - r / 2, cy - r / 2, cx + r / 2, cy + r / 2, YELLOW);
            }
            ShotKind::Barrel => {
                let u = |v: f32| (v * s).round() as i32;
                // poeira atrás
                for k in 1..=2 {
                    let tx = cx - shot.dir as i32 * u(4.0 + 3.0 * k as f32);
                    canvas.fill(tx - u(1.2), cy + u(2.4), tx + u(1.2), cy + u(4.0), 0xb0cbbfae - k as u32 * 0x4000_0000);
                }
                canvas.fill(cx - u(3.0), cy - u(4.0), cx + u(3.0), cy + u(4.0), 0xff8a5a34);
                canvas.fill(cx - u(4.0), cy - u(3.0), cx + u(4.0), cy + u(3.0), 0xff8a5a34);
                canvas.fill(cx - u(2.0), cy - u(3.0), cx + u(2.0), cy + u(3.0), 0xffa8703f);
                // o aro gira conforme anda
                let (w, h) = if (shot.x / 6.0) as i32 % 2 == 0 { (4.0, 0.6) } else { (0.6, 4.0) };
                canvas.fill(cx - u(w), cy - u(h), cx + u(w), cy + u(h), 0xff57534e);
                canvas.fill(cx - u(4.0), cy + u(3.4), cx + u(4.0), cy + u(4.0), (0xff << 24) | color);
            }
            ShotKind::Star => {
                for k in 1..=3 {
                    let (tx, ty) = (cx - shot.dir as i32 * k * r, cy - k * r * 5 / 6);
                    let tr = (r - k * r / 4).max(1);
                    canvas.fill(tx - tr, ty - tr / 2, tx + tr, ty + tr / 2 + 1, (0xd0 - k as u32 * 0x38) << 24 | 0x8b5cf6);
                }
                burst(canvas, cx, cy, r, 0xffa5f3fc, WHITE);
            }
        }
    }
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

    let scene = scenes::Place { x: a0, y: u(BOARD), w: arena_w, h: floor - u(BOARD), s };
    scenes::draw(canvas, view.scene, scene, view.scene.phase(info.clock).unwrap_or(0));

    // super: a arena escurece
    if view.flash.is_some() {
        canvas.fill(a0, u(BOARD), a1, floor, 0x99000000);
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

    flying(canvas, view, info.colors, s, at);

    // faísca do último golpe
    if let Some(sp) = view.spark {
        let (cx, cy) = at(sp.x, sp.y);
        let grow = 1.0 + sp.age as f32 / 150.0;
        let (size, color, core) = match sp.kind {
            1 => (2.5, 0xff93c5fd, WHITE),
            2 => (5.0, YELLOW, WHITE),
            3 => (3.5, 0xffd5dbe3, WHITE),
            _ => (3.5, YELLOW, WHITE),
        };
        if sp.age < 220 {
            burst(canvas, cx, cy, u(size * grow), color, core);
        }
    }

    // placar
    let panel_h = u(BOARD);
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
    let lines: Vec<(&str, u32)> = if info.focused { vec![(KEYS_HINT, HINT), (view.fighters[info.me.min(1)].who.hint(), HINT)] } else { vec![("clique aqui para controlar o seu Clawd com o teclado", CALL)] };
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
        Info { names: ["Vini", "Ana"], colors: [0xffd97757, 0xff5b8def], titles: ["", "Faixa preta"], me: 0, focused, notice: None, clock: 0 }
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
    fn scenes_go_behind_everything_and_only_they_move_the_key() {
        let mut v = Duel::new(0).view();
        let (still, later) = (info(true), Info { clock: 5_000, ..info(true) });
        assert_eq!(key(&v, &still), key(&v, &later), "o ringue de sempre não redesenha à toa");
        let mut plain = Canvas::new(1, 1);
        let l = draw(&mut plain, 3.0, &v, &still, &mut Blocks);
        for scene in scenes::SCENES.into_iter().skip(1) {
            v.scene = scene;
            assert_ne!(key(&v, &still), key(&v, &later));
            let mut c = Canvas::new(1, 1);
            draw(&mut c, 3.0, &v, &still, &mut Blocks);
            assert!(c.opaque_at(l.w / 2, l.h - 2));
            // o placar fica igual
            let board = (BOARD * 3.0) as usize * c.w;
            assert_eq!(c.px[..board], plain.px[..board], "{scene:?}");
        }
    }

    #[test]
    fn the_chain_and_the_quake_reach_out_of_the_fighter() {
        let mut v = Duel::new(0).view();
        v.stage = Stage::Fight;
        v.stage_t = 5000;
        v.fighters[0].x = 40.0;
        for (action, t, x, y) in [(Action::Hook, 420, 95.0, 6.0), (Action::Quake, 560, 91.0, 1.0)] {
            v.fighters[0].action = action;
            v.fighters[0].t = 0;
            let mut c = Canvas::new(1, 1);
            let l = draw(&mut c, 3.0, &v, &info(true), &mut Blocks);
            let (px, py) = (l.arena_x + (x * 3.0) as i32, l.h - (y * 3.0) as i32);
            assert!(!c.opaque_at(px, py), "{action:?} ainda não saiu");
            let before = key(&v, &info(true));
            v.fighters[0].t = t;
            draw(&mut c, 3.0, &v, &info(true), &mut Blocks);
            assert!(c.opaque_at(px, py), "{action:?}");
            assert_ne!(before, key(&v, &info(true)));
        }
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
        v.shots = vec![crate::duel::ShotView { kind: ShotKind::Laser, x: 100.0, y: 8.0, dir: 1, owner: 0 }];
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
