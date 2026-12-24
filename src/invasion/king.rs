//! O Rei Grude: grandão, de coroa, com barra de vida. Anda aos pulinhos e tem dois ataques, sempre
//! avisados: o **pisão** (agacha, marca no chão onde vai cair e cai tremendo tudo) e a **cusparada**
//! (enche as bochechas e solta três bolas de gosma). Com metade da vida fica bravo e chama ajuda.

use super::critter::{Critter, Mood, On, Scene};
use super::Cue;
use crate::rng::Rng;
use crate::sim::Desktop;

/// Até onde o tremor do pisão pega (pixels do sprite, do meio dele) e quanto a onda aparece.
pub const REACH: f32 = 27.0;
pub const RING_MS: u64 = 420;
/// Dano do pisão e de cada cuspe.
pub const STOMP: f32 = 22.0;
pub const SPIT: f32 = 11.0;
/// O aviso de cada ataque (o pisão marca o chão desde o começo dele).
const CROUCH_MS: u64 = 850;
const PUFF_UP_MS: u64 = 650;
/// Atolado depois do pisão: a hora de bater.
const STUCK_MS: u64 = 1300;
/// Altura do pulo do pisão, em pixels do sprite.
const LEAP: f32 = 58.0;

/// O que ele vem preparando (`turns` conta os ataques: par é pisão, ímpar é cusparada).
fn stomps(turns: u32) -> bool {
    turns.is_multiple_of(2)
}

impl Critter {
    pub(super) fn king<D: Desktop>(&mut self, w: &Scene<D>, rng: &mut Rng, cues: &mut Vec<Cue>) {
        let (now, s) = (w.now, w.s);
        let area = w.d.work_area(self.x, self.y - 2.0);
        let angry = self.hp * 2 <= self.max;
        match self.mood {
            Mood::Walk => {
                // pulinhos na direção dele
                self.facing = if w.prey.x >= self.x { 1 } else { -1 };
                let hop = (now.saturating_sub(self.since) % 460) as f32 / 460.0;
                if hop > 0.35 && (w.prey.x - self.x).abs() > 25.0 * s {
                    self.walk(w.prey.x, 0.045, &area, s, w.dt);
                }
                if self.over(now) {
                    if stomps(self.turns) {
                        let half = self.kind.size().0 * s / 2.0;
                        let x = w.prey.x.clamp(area.left + half, (area.right - half).max(area.left + half));
                        self.goal = (x, area.bottom);
                        cues.push(Cue::Target { x, y: area.bottom, until: now + CROUCH_MS + 760 });
                    }
                    self.turn_to(Mood::Aim, if stomps(self.turns) { CROUCH_MS } else { PUFF_UP_MS }, now);
                }
            }
            Mood::Aim if self.over(now) => {
                if stomps(self.turns) {
                    let up = LEAP * s;
                    let g = super::critter::gravity(s) * 1.6;
                    let t = 2.0 * (2.0 * up / g).sqrt();
                    self.vy = -(2.0 * g * up).sqrt();
                    self.vx = (self.goal.0 - self.x) / t;
                    self.on = On::Air;
                    self.turn_to(Mood::Jump, 0, now);
                } else {
                    let (x, y) = (self.x + self.facing as f32 * 9.0 * s, self.y - 9.0 * s);
                    for k in [-26.0, 0.0, 26.0] {
                        cues.push(Cue::Spit { x, y, to: w.prey.x + k * s });
                    }
                    self.rest(if angry { 700 } else { 1100 }, now);
                }
            }
            Mood::Jump => {
                // desce mais pesado do que os outros
                self.vy += super::critter::gravity(s) * 0.6 * w.dt;
                if self.fall(w) {
                    cues.push(Cue::Quake { x: self.x, y: self.y });
                    self.rest(STUCK_MS, now);
                }
            }
            Mood::Daze if self.over(now) => {
                if angry && self.turns.is_multiple_of(3) {
                    cues.push(Cue::Call { x: self.x });
                }
                let wait = if angry { 700.0 } else { 1200.0 };
                self.turn_to(Mood::Walk, (wait + rng.next() * 900.0) as u64, now);
            }
            Mood::Aim | Mood::Daze => {}
            // (qualquer outra coisa não é dele)
            _ => self.rest(400, now),
        }
    }

    fn rest(&mut self, ms: u64, now: u64) {
        self.turns += 1;
        self.vx = 0.0;
        self.vy = 0.0;
        self.turn_to(Mood::Daze, ms, now);
    }
}
