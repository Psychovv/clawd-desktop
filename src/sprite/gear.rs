//! O que cada lutador do duelo usa na briga (o gancho e o sabre do pirata, o machado e a barba do
//! viking, o jato do astronauta, as garras do gatinho) e as poses dos golpes que só ele tem.

use super::{dust, impact, lin, ph, st, Kind, Painter, Pose, Skin};
use crate::behavior::Action::{self, *};

const STEEL: u32 = 0xffd5dbe3;
const IRON: u32 = 0xff94a3b8;
const WOOD: u32 = 0xff8a5a34;
const WIND: u32 = 0xffd4d0e0;
const FLAME: u32 = 0xfff59e0b;
const GLOW: u32 = 0xfffde68a;
const CLAW: u32 = 0xfff8fafc;

/// Quando a ponta do arpéu está fora da mão (o ringue desenha), e quando o barril já saiu rolando.
const HOOK_OUT: std::ops::Range<u64> = 210..650;
const BARREL_GONE: u64 = 280;
/// Quando o machado desce, e quando o bote e o meteoro encostam no chão.
const AXE_DOWN: u64 = 380;
const LUNGE_DOWN: u64 = 570;
const METEOR_DOWN: u64 = 710;

/// Cor da borda e do miolo do raio do super.
pub fn beam(kind: Kind, skin: Skin) -> (u32, u32) {
    match (kind, skin) {
        (Kind::Cat, _) => (0xffec4899, 0xfffbcfe8),
        (_, Skin::Pirate) => (0xfff97316, 0xfffef3c7),
        (_, Skin::Viking) => (0xff2563eb, 0xffe0f2fe),
        (_, Skin::Astronaut) => (0xff8b5cf6, 0xffa5f3fc),
        _ => (0xffef4444, 0xfffde68a),
    }
}

pub(super) fn pose(p: &mut Pose, action: Action, t: u64) {
    let ms = t as f32;
    p.brows = true;
    p.eyes = (1.0, 0.0);
    match action {
        Lunge => {
            p.arm_l = (16.0, -2.0);
            if t < 110 {
                p.whole = (-1.5, 0.0, 1.2, 0.7);
            } else if t < LUNGE_DOWN {
                // esticado no ar, garras na frente e patas para trás
                p.whole = (1.0, 0.0, 1.15, 0.9);
                p.arm_r.1 = -1.0;
                p.reach = 3.0;
                p.leg_a = -2.0;
                p.leg_b = -1.0;
                p.mouth = Some(1.0);
            } else {
                let sy = lin(ms, &[(570.0, 0.65), (760.0, 1.0)]);
                p.whole = (0.0, 0.0, 2.0 - sy - 0.15 * (1.0 - sy), sy);
            }
        }
        Claws => {
            // uma mão de cada vez, descendo
            let k = (ms - 60.0) / 110.0;
            let (hand, q) = (k.floor() as i32, k.rem_euclid(1.0));
            p.whole.0 = 1.5;
            p.arm_l = (16.0, -3.0);
            if (0..3).contains(&hand) {
                let (y, out) = (lin(q, &[(0.0, -4.0), (0.6, 1.0)]), lin(q, &[(0.0, 0.0), (0.4, 3.0), (1.0, 1.0)]));
                if hand % 2 == 0 {
                    p.arm_r.1 = y;
                    p.reach = out;
                } else {
                    p.arm_l = (16.0 + out, y);
                }
                p.mouth = Some(0.6);
            }
        }
        Hook => {
            if t < HOOK_OUT.start {
                // gira o braço para trás para jogar
                p.whole.0 = -1.5;
                p.arm_r = (-4.0, st(ph(t, 140, 0), &[(0.0, -7.0), (0.5, -5.0)]));
            } else {
                p.whole.0 = if HOOK_OUT.contains(&t) { 2.0 } else { 0.0 };
                p.reach = if HOOK_OUT.contains(&t) { 3.0 } else { 0.0 };
                p.mouth = Some(0.8);
            }
            p.arm_l = (3.0, 1.0);
        }
        Barrel => {
            if t < BARREL_GONE {
                p.whole = (-1.0, 0.0, 1.05, 0.9);
                p.arm_l = (14.0, -1.0);
                p.arm_r = (0.0, 1.0);
            } else {
                p.whole.0 = lin(ms, &[(280.0, 0.0), (340.0, 3.0), (620.0, 0.0)]);
                p.reach = lin(ms, &[(280.0, 1.0), (340.0, 3.0), (620.0, 0.0)]);
                p.arm_l = (15.0, 1.0);
                p.arm_r.1 = 1.0;
            }
        }
        Charge => {
            if t < 170 {
                // bate o pé no chão, como touro
                p.whole = (-2.0, 0.0, 1.08, 0.88);
                p.leg_a = st(ph(t, 90, 0), &[(0.0, 0.0), (0.5, -1.0)]);
            } else if t < 520 {
                p.whole = (1.0, 0.0, 1.15, 0.9);
                p.torso = (2.0, 1.0);
                p.leg_a = st(ph(t, 110, 0), &[(0.0, 0.0), (0.5, -1.5)]);
                p.leg_b = st(ph(t, 110, -55), &[(0.0, 0.0), (0.5, -1.5)]);
                p.arm_l = (0.0, 1.0);
                p.arm_r = (-1.0, 2.0);
                p.mouth = Some(1.0);
            }
        }
        Quake => {
            if t < 340 {
                // sobe com os dois punhos no alto
                p.whole.1 = lin(ms, &[(0.0, 0.0), (120.0, 0.0), (240.0, -5.0), (340.0, 0.0)]);
                p.arm_l = (3.0, -6.0);
                p.arm_r = (-3.0, -6.0);
            } else {
                let sy = lin(ms, &[(340.0, 0.62), (620.0, 0.68), (860.0, 1.0)]);
                p.whole = (0.0, 0.0, 1.9 - 0.9 * sy, sy);
                p.arm_l = (15.0, 3.0);
                p.arm_r = (1.0, 3.0);
                p.mouth = Some(1.0);
            }
        }
        Axe => {
            let up = t < AXE_DOWN - 40;
            p.whole.0 = if up { lin(ms, &[(0.0, 0.0), (200.0, -2.0)]) } else { lin(ms, &[(340.0, 3.0), (700.0, 3.0), (900.0, 0.0)]) };
            p.arm_l = if up { (6.0, -5.0) } else { (15.0, 1.0) };
            p.arm_r = if up { (-7.0, -5.0) } else { (0.0, 2.0) };
            p.mouth = Some(if up { 0.6 } else { 1.0 });
        }
        Jet => {
            p.whole.1 = -2.0;
            p.leg_a = -1.0;
            p.leg_b = -1.0;
            p.arm_l = (-1.0, 2.0);
            p.arm_r = (1.0, 2.0);
            p.eyes = (1.0, -1.0);
        }
        Star => {
            p.whole.0 = if t < 110 { 0.0 } else { -1.0 };
            p.arm_l = (15.0, 1.0);
            p.arm_r.1 = 1.0;
            p.reach = 1.0;
            p.leg_a = -1.0;
            p.eyes = (1.0, 1.0);
        }
        Meteor => {
            p.eyes = (1.0, 1.0);
            if t < 70 {
                p.whole = (0.0, -1.0, 1.1, 0.85);
            } else if t < METEOR_DOWN {
                // os dois pés para baixo, braços para cima
                p.whole = (0.0, 0.0, 0.92, 1.08);
                p.arm_l = (1.0, -4.0);
                p.arm_r = (-1.0, -4.0);
                p.mouth = Some(1.0);
            } else {
                let sy = lin(ms, &[(710.0, 0.6), (900.0, 1.0)]);
                p.whole = (0.0, 0.0, 1.9 - 0.9 * sy, sy);
            }
        }
        _ => {}
    }
}

/// O que vai nas costas: o machado do viking e o jato do astronauta.
pub(super) fn back(pt: &mut Painter, p: &Pose, action: Action, t: u64) {
    if !pt.armed || pt.kind == Kind::Cat || action == Sleep {
        return;
    }
    pt.push(p.torso.0, p.torso.1);
    match pt.skin {
        Skin::Viking if action != Axe => {
            for (x, y) in [(3.0, 11.0), (2.0, 9.5), (1.0, 8.0), (0.0, 6.5)] {
                pt.rect(x, y, 1.5, 2.0, WOOD);
            }
            pt.rect(-3.0, 4.0, 4.0, 4.0, STEEL);
            pt.rect(-4.0, 3.0, 1.5, 6.0, STEEL);
            pt.rect(-4.0, 3.0, 0.6, 6.0, 0xffffffff);
            pt.rect(-0.5, 5.0, 1.5, 2.0, IRON);
        }
        Skin::Astronaut => {
            pt.rect(1.0, 6.5, 3.0, 6.0, 0xffcbd5e1);
            pt.rect(1.0, 8.5, 3.0, 1.0, 0xffef4444);
            pt.rect(0.4, 6.5, 0.8, 6.0, IRON);
            pt.rect(1.4, 12.5, 2.0, 1.0, 0xff475569);
            if matches!(action, Jet | Uppercut) {
                let flick = st(ph(t, 80, 0), &[(0.0, 0.0), (0.5, 1.0)]);
                pt.rect(1.0, 13.5, 3.0, 1.5 + flick, FLAME);
                pt.rect(1.7, 13.5, 1.5, 1.0 + flick, GLOW);
            }
        }
        _ => {}
    }
    pt.pop();
}

/// O que vai na mão (e a barba do viking), por cima do corpo.
pub(super) fn hands(pt: &mut Painter, p: &Pose, action: Action, t: u64) {
    // (deitado dormindo, guarda tudo)
    if action == Sleep {
        return;
    }
    pt.push(p.torso.0, p.torso.1);
    let tip = if p.long_arm { 3.0 } else { 2.0 } + p.reach;
    match (pt.kind, pt.skin) {
        (Kind::Cat, _) if pt.armed => {
            // unhas para fora
            for (x, (dx, dy)) in [(15.0 + tip, p.arm_r), (4.0, p.arm_l)] {
                for y in [9.8, 11.2] {
                    pt.rect(x + dx, y + dy, 0.8, 0.5, CLAW);
                }
            }
        }
        (Kind::Clawd, Skin::Pirate) if pt.armed => {
            pt.push(p.arm_r.0, p.arm_r.1);
            let x = 16.0 + tip;
            // punho escuro e o gancho
            pt.rect(x - 0.8, 8.6, 1.3, 2.8, 0xff3f3a4a);
            if action == Uppercut {
                // sabre em pé, com a guarda dourada
                for (i, dx) in [0.0, 0.3, 0.8, 1.5, 2.5].into_iter().enumerate() {
                    pt.rect(x - 0.2 + dx, 7.2 - 1.6 * i as f32, 1.3, 1.8, STEEL);
                    pt.rect(x + 0.7 + dx, 7.2 - 1.6 * i as f32, 0.4, 1.8, 0xffffffff);
                }
                pt.rect(x - 1.2, 8.4, 3.0, 0.8, 0xffe8b923);
            } else if action != Hook || !HOOK_OUT.contains(&t) {
                pt.rect(x + 0.4, 9.2, 1.4, 1.0, IRON);
                pt.rect(x + 1.6, 9.2, 1.0, 2.6, STEEL);
                pt.rect(x + 0.4, 11.2, 1.6, 0.8, STEEL);
                pt.rect(x + 0.2, 10.6, 0.6, 0.8, STEEL);
            }
            pt.pop();
        }
        (Kind::Clawd, Skin::Viking) => {
            if pt.armed {
                // barba loira trançada
                let (blond, shade) = (0xfff2c94c, 0xffc99a2e);
                pt.rect(6.5, 10.4, 7.0, 0.8, blond);
                pt.rect(6.5, 11.2, 1.8, 1.8, blond);
                pt.rect(11.7, 11.2, 1.8, 1.8, blond);
                pt.rect(7.0, 13.0, 1.0, 1.2, shade);
                pt.rect(12.0, 13.0, 1.0, 1.2, shade);
            }
        }
        (Kind::Clawd, Skin::Astronaut) if action == Star => {
            // pistolinha apontada para baixo
            pt.push(p.arm_r.0, p.arm_r.1);
            let x = 16.0 + tip;
            pt.rect(x - 0.6, 8.8, 2.6, 1.4, 0xffcbd5e1);
            pt.rect(x + 1.4, 9.8, 1.4, 1.4, 0xff8b5cf6);
            pt.rect(x - 0.4, 10.2, 1.0, 1.4, 0xff475569);
            pt.pop();
        }
        _ => {}
    }
    if action == Axe {
        axe(pt, t);
    }
    pt.pop();
}

/// O machado nas mãos: sobe por trás da cabeça e desce na frente.
fn axe(pt: &mut Painter, t: u64) {
    if t < AXE_DOWN - 40 {
        // cabo em pé, lâmina no alto e um brilho quando vai descer
        let y = lin(t as f32, &[(0.0, 5.0), (220.0, 0.0)]);
        pt.rect(9.2, y - 5.0, 1.4, 11.0, WOOD);
        pt.rect(9.0, y - 6.0, 1.8, 5.0, IRON);
        pt.rect(4.8, y - 6.0, 4.4, 4.6, STEEL);
        pt.rect(3.8, y - 7.0, 1.4, 6.6, STEEL);
        pt.rect(3.8, y - 7.0, 0.5, 6.6, 0xffffffff);
        pt.rect(10.8, y - 5.0, 1.8, 2.6, STEEL);
        if (240..320).contains(&t) {
            pt.rect(2.6, y - 7.6, 2.0, 0.6, 0xffffffff);
            pt.rect(3.3, y - 8.3, 0.6, 2.0, 0xffffffff);
        }
    } else {
        // cravado no chão, na frente
        let lift = lin(t as f32, &[(700.0, 0.0), (900.0, -4.0)]);
        pt.rect(15.0, 11.0 + lift, 9.0, 1.4, WOOD);
        pt.rect(21.6, 9.0 + lift, 3.4, 4.6, IRON);
        pt.rect(21.2, 12.0 + lift, 4.4, 3.0, STEEL);
        pt.rect(20.4, 14.6 + lift, 6.0, 1.3, STEEL);
        pt.rect(20.4, 15.4 + lift, 6.0, 0.5, 0xffffffff);
    }
}

/// Riscos das garras do gatinho no lugar da estrela do soco. Devolve se desenhou.
pub(super) fn scratch(pt: &mut Painter, q: f32, y: f32) -> bool {
    let cat = pt.armed && pt.kind == Kind::Cat;
    if cat {
        slashes(pt, 21.0, y - 3.0, 1.0 - q * 0.6);
    }
    cat
}

/// Três riscos paralelos, na diagonal.
fn slashes(pt: &mut Painter, x: f32, y: f32, alpha: f32) {
    for k in 0..3 {
        for i in 0..5 {
            let (dx, dy) = (k as f32 * 2.4 - i as f32 * 0.9 + 3.0, i as f32 * 1.4);
            let w = if i == 0 || i == 4 { 0.8 } else { 1.3 };
            pt.rect_alpha(x + dx, y + dy, w, 1.5, if k == 1 { 0xfff9a8d4 } else { CLAW }, alpha);
        }
    }
}

/// O barril visto de lado, com o meio em (x, y); `turn` é a volta que ele já deu.
fn barrel(pt: &mut Painter, x: f32, y: f32, turn: u64) {
    let hoop = 0xff57534e;
    pt.rect(x - 3.0, y - 4.0, 6.0, 8.0, WOOD);
    pt.rect(x - 4.0, y - 3.0, 8.0, 6.0, WOOD);
    pt.rect(x - 2.0, y - 3.0, 4.0, 6.0, 0xffa8703f);
    if turn.is_multiple_of(2) {
        pt.rect(x - 4.0, y - 0.5, 8.0, 1.0, hoop);
    } else {
        pt.rect(x - 0.5, y - 4.0, 1.0, 8.0, hoop);
    }
}

/// O canhão do super do pirata.
pub(super) fn cannon(pt: &mut Painter, q: f32) {
    if pt.kind == Kind::Cat || pt.skin != Skin::Pirate || q >= 0.92 {
        return;
    }
    let kick = if q < 0.3 { 0.0 } else { -1.0 };
    pt.rect(16.0 + kick, 6.0, 9.0, 6.0, 0xff374151);
    pt.rect(16.0 + kick, 6.0, 9.0, 1.0, 0xff6b7280);
    pt.rect(24.0 + kick, 5.0, 2.0, 8.0, 0xff1f2937);
    pt.rect(18.0 + kick, 12.0, 4.0, 4.0, WOOD);
    pt.rect(19.0 + kick, 13.0, 2.0, 2.0, 0xff3b2516);
    if q < 0.3 {
        // pavio aceso
        pt.rect(17.0, 4.0, 1.0, 2.0, 0xffe7e5e4);
        pt.rect(16.6, 2.8 + (q * 40.0).sin().abs(), 1.8, 1.4, FLAME);
    }
}

pub(super) fn effects(pt: &mut Painter, action: Action, t: u64) {
    match action {
        Lunge => {
            if (110..LUNGE_DOWN).contains(&t) {
                for (y, off) in [(5.0, 0i64), (9.0, -60), (12.0, -120)] {
                    let q = ph(t, 200, off);
                    pt.rect_alpha(-3.0 - 5.0 * q, y, 5.0, 0.8, WIND, 0.9 - q * 0.8);
                }
                slashes(pt, 21.0, 5.0, 0.8);
            } else if t >= LUNGE_DOWN {
                dust(pt, t);
            }
        }
        Claws => {
            let k = (t as f32 - 100.0) / 110.0;
            if (0.0..3.0).contains(&k) {
                slashes(pt, 20.0, 4.0 + [0.0, 3.0, 1.0][k as usize], 1.0 - k.fract() * 0.8);
            }
        }
        Hook if t < HOOK_OUT.start => {
            // a ponta girando em cima da cabeça
            for i in 0..4 {
                let a = ph(t, 200, i * 14) * std::f32::consts::TAU;
                pt.rect_alpha(11.5 + 6.0 * a.cos(), -2.0 + 2.0 * a.sin(), 1.4, 1.4, STEEL, 0.25 + 0.25 * i as f32);
            }
        }
        Barrel => {
            if t < BARREL_GONE {
                barrel(pt, 20.0 + lin(t as f32, &[(0.0, -1.0), (280.0, 0.0)]), 12.0, t / 90);
            } else {
                dust(pt, t);
            }
        }
        Charge => {
            if t < 170 {
                dust(pt, t);
                // bufando
                let q = ph(t, 170, 0);
                pt.rect_alpha(17.0 + 3.0 * q, 11.0, 2.0, 1.0, 0xffe5e7eb, 0.9 - q * 0.8);
            } else if t < 520 {
                dust(pt, t);
                for (y, len, off) in [(5.0, 5.0, 0i64), (8.0, 8.0, -90), (11.0, 6.0, -180)] {
                    let q = ph(t, 240, off);
                    pt.rect_alpha(-3.0 - len - 2.0 * q, y, len, 1.0, WIND, 0.9 - q * 0.7);
                }
                // o ar abrindo na frente dos chifres
                for (x, y, h) in [(22.5, 3.0, 2.5), (23.5, 5.5, 6.0), (22.5, 11.5, 2.5)] {
                    pt.rect_alpha(x, y, 1.0, h, 0xffffffff, st(ph(t, 100, 0), &[(0.0, 0.9), (0.5, 0.55)]));
                }
            }
        }
        Quake if (340..620).contains(&t) => {
            let a = 1.0 - (t - 340) as f32 / 280.0;
            for (x, y, w) in [(-3.0, 15.0, 5.0), (18.0, 15.0, 5.0), (-1.0, 13.0, 2.0), (19.0, 13.0, 2.0)] {
                pt.rect_alpha(x, y, w, 1.0, 0xffc8bfae, a);
            }
            if t < 440 {
                impact(pt, 2.0, 13.0, t);
                impact(pt, 17.0, 13.0, t);
            }
        }
        Axe if (AXE_DOWN - 40..520).contains(&t) => {
            // o rastro da lâmina, do alto até o chão
            let a = 1.0 - (t - (AXE_DOWN - 40)) as f32 / 180.0;
            for (x, y, w, h) in [(9.0, -8.0, 6.0, 2.0), (15.0, -7.0, 4.0, 2.5), (19.0, -5.0, 3.0, 3.0), (22.0, -2.0, 2.5, 4.0), (24.0, 2.0, 2.0, 5.0), (25.0, 7.0, 1.6, 5.0)] {
                pt.rect_alpha(x, y, w, h, 0xffe5e7eb, a * 0.85);
            }
            impact(pt, 25.0, 13.0, t);
        }
        Jet => {
            let flick = st(ph(t, 80, 0), &[(0.0, 0.0), (0.5, 1.0)]);
            for x in [6.0, 11.5] {
                pt.rect(x, 12.0, 2.5, 2.5 + flick, FLAME);
                pt.rect(x + 0.6, 12.0, 1.3, 1.5 + flick, GLOW);
            }
            for (x, off) in [(3.0, 0i64), (15.0, -90)] {
                let q = ph(t, 180, off);
                pt.rect_alpha(x, 13.0 + q * 1.5, 1.5, 1.5, 0xffe5e7eb, 0.8 - q * 0.7);
            }
        }
        Star if (100..200).contains(&t) => {
            let a = 1.0 - (t - 100) as f32 / 130.0;
            pt.rect_alpha(21.0, 11.0, 3.0, 3.0, 0xffa5f3fc, a);
            pt.rect_alpha(22.0, 12.0, 1.0, 1.0, 0xffffffff, a);
        }
        Meteor => {
            if (70..METEOR_DOWN).contains(&t) {
                // o fogo fica para cima, no rastro da descida
                for (i, x) in [3.0, 6.0, 9.0, 12.0, 15.0].into_iter().enumerate() {
                    let q = ph(t, 200, -(i as i64) * 70);
                    let color = st(q, &[(0.0, GLOW), (0.35, FLAME), (0.7, 0xffef4444)]);
                    pt.rect_alpha(x, 3.0 - 10.0 * q, 2.2, 3.5, color, 0.95 - q * 0.7);
                }
                for (x, w) in [(3.0, 2.0), (15.0, 2.0)] {
                    pt.rect_alpha(x, 6.0, w, 8.0, FLAME, 0.55);
                }
                pt.rect_alpha(4.0, 14.6, 12.0, 1.4, GLOW, 0.9);
            } else if (METEOR_DOWN..840).contains(&t) {
                dust(pt, t);
                impact(pt, 3.0, 13.0, t);
                impact(pt, 17.0, 13.0, t);
            }
        }
        _ => {}
    }
}
