//! As manobras do computador: atravessar na corda, cavar um túnel, virar o vento. Cada uma é
//! testada numa cópia do jogo antes, e só vale se deixar um tiro melhor do que o de agora.

use super::trigger::CHARGE_MS;
use super::mull::Mull;
use super::{Bot, Breath, Input, Phase, War, Weapon, STEP_MS};

/// Desiste da manobra depois disso (passos).
const LONG: u16 = 600;
/// Quanto sobe pela corda antes de só balançar (passos).
const CLIMB: u16 = 28;
/// O trabalho de um passo do jogo inteiro (ver `breath`).
const STEP: u32 = 25;

#[derive(Clone, Copy, Debug)]
pub(super) struct Stunt {
    weapon: Weapon,
    dir: f32,
    aim: f32,
    /// Balançando para o lado até este passo; aí solta.
    ride: u16,
    /// Passos desde que usou a ferramenta.
    tick: u16,
    /// Passos arrumando a mira.
    ready: u16,
}

impl Stunt {
    /// As que valem tentar, na direção `dir`.
    pub(super) fn all(dir: f32) -> Vec<Stunt> {
        let s = |weapon, dir, aim, ride| Stunt { weapon, dir, aim, ride, tick: 0, ready: 0 };
        let mut out = Vec::new();
        for aim in [40.0, 55.0, 70.0] {
            out.extend([70, 120].map(|ride| s(Weapon::Rope, dir, aim, ride)));
        }
        out.extend([-15.0, 0.0, 20.0].map(|aim| s(Weapon::Drill, dir, aim, 0)));
        out.extend([1.0, -1.0].map(|side| s(Weapon::Fan, side * dir, 20.0, 0)));
        out
    }

    /// O que apertar agora. `None`: acabou.
    pub(super) fn input(&mut self, war: &War) -> Option<Input> {
        let (me, mut input) = (war.acting(), Input::default());
        if self.tick == 0 {
            self.ready += 1;
            if self.ready > LONG {
                return None;
            }
            let off = self.aim - me.aim;
            if war.weapon != self.weapon {
                input.weapon = Some(self.weapon);
            } else if me.dir != self.dir {
                (input.left, input.right) = (self.dir < 0.0, self.dir > 0.0);
            } else if off.abs() > 1.0 {
                (input.up, input.down) = (off > 0.0, off < 0.0);
            } else {
                input.fire = true;
                self.tick = 1;
            }
            return Some(input);
        }
        self.tick += 1;
        if self.tick > LONG {
            return None;
        }
        match self.weapon {
            Weapon::Fan => {
                input.fire = war.charge.is_some();
                return (input.fire || self.tick < (CHARGE_MS / STEP_MS as f32) as u16 / 2).then_some(input);
            }
            Weapon::Rope if war.rope.is_some() => {
                (input.left, input.right) = (self.dir < 0.0, self.dir > 0.0);
                input.up = self.tick < CLIMB;
                input.fire = self.tick >= self.ride;
            }
            _ if war.drill.is_some() => {}
            _ => return (!me.grounded).then_some(input),
        }
        Some(input)
    }

    /// Faz a manobra numa cópia do jogo. `None`: não prestou (caiu, se machucou, acabou a vez).
    fn rehearse(mut self, war: &War) -> Option<War> {
        let mut war = war.clone();
        let (me, hp, turn) = (war.active, war.acting().hp, war.turn);
        while let Some(input) = self.input(&war) {
            war.step(input);
            super::toil(STEP);
            if war.turn != turn || !matches!(war.phase, Phase::Turn { .. }) || war.fighters[me].hp < hp {
                return None;
            }
        }
        war.acting().grounded.then_some(war)
    }
}

/// Uma manobra sendo testada: o jogo como fica depois dela, e o tiro que dá para dar dali.
pub(super) struct Trial {
    stunt: Stunt,
    after: War,
    mull: Mull,
}

impl Bot {
    /// Testa as manobras aos poucos, para não travar a tela. `true`: ainda está pensando.
    pub(super) fn ponder(&mut self, war: &War, score: f32, breath: &Breath) -> bool {
        if self.trial.is_none() && self.ideas.is_empty() {
            return false;
        }
        while !breath.out() {
            if let Some(t) = &mut self.trial {
                let Some(plan) = t.mull.more(&t.after, self.level, breath) else { return true };
                let (got, stunt) = (plan.map_or(0.0, |p| p.score), t.stunt);
                self.trial = None;
                // só se o que vem depois compensa
                if got > 18.0 && got > score + 10.0 && self.best.is_none_or(|(s, _)| got > s) {
                    self.best = Some((got, stunt));
                }
            } else if let Some(stunt) = self.ideas.pop() {
                if war.has(war.acting().team, stunt.weapon) {
                    self.trial = stunt.rehearse(war).map(|after| Trial { stunt, mull: Mull::new(&after, self.level), after });
                }
            } else {
                self.stunt = self.best.take().map(|b| b.1);
                break;
            }
        }
        true
    }
}
