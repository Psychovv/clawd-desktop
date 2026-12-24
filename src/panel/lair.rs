//! A página do Chefão em Dupla na aba Guerra: qual chefe, em que dificuldade e com quem. Em cima, no
//! cartaz, uma luta de verdade com o escolhido.

use super::arena::{friends, leave, sides, GOLD};
use super::*;
use crate::field;
use crate::war::{Kind, BOSSES};

const LEVELS: [&str; 3] = ["Fácil", "Normal", "Difícil"];

/// O chefe escolhido.
pub(super) fn chosen(st: &State) -> Kind {
    BOSSES[(st.boss as usize).min(BOSSES.len() - 1)]
}

/// O nome e o que ele faz, por cima do cartaz.
pub(super) fn pitch(st: &State) -> (String, String) {
    let about = match chosen(st) {
        Kind::Cobra => "Bote, mergulho e chuva de veneno. Mire na boca aberta.",
        Kind::Clown => "Trem, balões-bomba e gargalhada. Mire no nariz.",
        Kind::Giant => "Pulão, patada e móveis voando. Pegue ele tonto.",
    };
    (chosen(st).name().to_string(), about.to_string())
}

pub(super) fn draw<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    let more = cx.h - H;
    play(cx, st, 178.0 + more);
    bosses(cx, st, 250.0 + more);
    let (y, lw) = (362.0 + more, (0.45 * cx.cw).round());
    cx.write("Chamar um colega para a dupla", CX + 2.0, y, 13.0, MUTED, true, None);
    friends(cx, st, y + 22.0, lw, Act::BossAsk);
    felled(cx, st, CX + lw + 14.0, y, cx.cw - lw - 14.0);
    let line = "Os dois times jogam do mesmo lado. O chefe marca o que vai fazer, e só faz quando os dois jogaram.";
    cx.write(line, CX + 2.0, 540.0 + more, 12.0, MUTED, false, Some(cx.cw));
}

/// O cartão de jogar: a dificuldade e o robô de parceiro.
fn play<T: TextRaster>(cx: &mut Ctx<T>, st: &State, y: f32) {
    let h = 58.0;
    cx.framed(CX, y, cx.cw, h, 14.0, CARD, if st.warring { GOLD } else { BORDER });
    if st.warring {
        return leave(cx, y, h);
    }
    let levels: Vec<(&str, Act, bool)> = LEVELS.iter().enumerate().map(|(i, l)| (*l, Act::BossLevel(i as u8), st.boss_level as usize == i)).collect();
    cx.write_mid("Dificuldade", CX + 14.0, y + h / 2.0, 13.5, TEXT, true);
    let x = CX + 14.0 + cx.measure("Dificuldade", 13.5, true).0 + 12.0;
    cx.chips(x, y + 14.0, &levels, 22.0);
    let robot = &sides(st)[1];
    let w = 206.0;
    cx.arcade((CX + cx.cw - w - 12.0, y + 9.0, w, 42.0), "Jogar com o robô", ACCENT, Act::BossPlay, st.can_duel, Some((robot, Skin::Bandana)));
}

/// Retrato de cada chefe, feito uma vez por tamanho.
fn portrait<R>(kind: Kind, w: usize, h: usize, show: impl FnOnce(&Canvas) -> R) -> R {
    static CACHE: std::sync::Mutex<Vec<(Kind, Canvas)>> = std::sync::Mutex::new(Vec::new());
    let mut list = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let at = list.iter().position(|(k, c)| *k == kind && (c.w, c.h) == (w, h)).unwrap_or_else(|| {
        // (mudou a escala do monitor: os de antes não servem mais)
        if list.len() > 2 * BOSSES.len() {
            list.clear();
        }
        list.push((kind, field::boss_portrait(kind, w, h)));
        list.len() - 1
    });
    show(&list[at].1)
}

/// Os três, lado a lado.
fn bosses<T: TextRaster>(cx: &mut Ctx<T>, st: &State, y: f32) {
    let (gap, th, strip) = (8.0, 98.0, 20.0);
    let tw = (cx.cw - gap * 2.0) / 3.0;
    for (i, kind) in BOSSES.into_iter().enumerate() {
        let x = CX + i as f32 * (tw + gap);
        let (act, on) = (Act::Boss(i as u8), chosen(st) == kind);
        let hover = !on && cx.hovered(act);
        if on || hover {
            let edge = if on { 2.0 } else { 1.0 };
            cx.rect(x - edge, y - edge, tw + 2.0 * edge, th + 2.0 * edge, 10.0 + edge, if on { ACCENT } else { MUTED });
        }
        let (pw, ph, low) = ((tw * cx.s).round() as usize, (th * cx.s).round() as usize, (strip * cx.s).round() as usize);
        let mut tile = Canvas::new(pw, ph);
        portrait(kind, pw, ph - low, |pic| tile.px[..pic.px.len()].copy_from_slice(&pic.px));
        tile.fill(0, (ph - low) as i32, pw as i32, ph as i32, if on { ACCENT } else { 0xff191724 });
        cx.picture(&tile, cx.d(x).round() as i32, cx.d(y).round() as i32, [10.0 * cx.s; 4]);
        cx.write_center(kind.name(), x + tw / 2.0, y + th - strip / 2.0, 12.0, if on || hover { 0xffffffff } else { 0xffe6e3da }, true);
        if !on {
            cx.hit(x, y, tw, th, act);
        }
    }
}

/// Quantas vezes cada um já caiu, e a mais rápida.
fn felled<T: TextRaster>(cx: &mut Ctx<T>, st: &State, x: f32, y: f32, w: f32) {
    cx.write("Derrubados", x + 2.0, y, 13.0, MUTED, true, None);
    let (top, rh) = (y + 22.0, 36.0);
    cx.framed(x, top, w, rh * BOSSES.len() as f32, 12.0, CARD, BORDER);
    for (i, kind) in BOSSES.into_iter().enumerate() {
        let cy = top + (i as f32 + 0.5) * rh;
        let (n, best) = (st.record.bosses[i], st.record.boss_best[i]);
        cx.write_mid(kind.name(), x + 14.0, cy, 13.0, if n > 0 { TEXT } else { FAINT }, n > 0);
        let line = if n > 0 { format!("{n}× · recorde: {best} vezes") } else { "ainda de pé".to_string() };
        let lw = cx.measure(&line, 12.0, true).0;
        cx.write_mid(&line, x + w - 14.0 - lw, cy, 12.0, if n > 0 { MUTED } else { FAINT }, true);
    }
}
