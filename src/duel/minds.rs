//! O adversário do treino: o que ele aperta e quando. Cada lutador tem o seu jeito; o do Clawd é o
//! de sempre.

use super::{Duel, Fighter, Input, Move, ShotKind, Who, Zone, FIREBALL, GRAB, JUMP, KICK, MAX_METER, PUNCH, SPECIAL, SUPER, SWEEP, UPPER};
use crate::behavior::Action;
use crate::rng::Rng;

/// Adversário do treino: chega perto, bate, emenda combos, solta especiais, às vezes defende
/// (agachado quando o golpe é baixo) ou pula a bola de laser.
pub struct Bot {
    rng: Rng,
    input: Input,
    think_at: u64,
    /// Lento para reagir de propósito (dá para ganhar).
    reaction_ms: u64,
    /// Próximo botão do combo e quando apertar.
    follow: Option<(usize, u64)>,
}

impl Bot {
    pub fn new(seed: u64) -> Bot {
        Bot { rng: Rng::new(seed), input: Input::default(), think_at: 0, reaction_ms: 260, follow: None }
    }

    fn tap(&mut self, b: usize) {
        self.input.taps[b] = self.input.taps[b].wrapping_add(1);
    }

    /// Segura para trás (defende) e, se `low`, agachado.
    fn guard(&mut self, toward: bool, low: bool) {
        self.input.left = toward;
        self.input.right = !toward;
        self.input.down = low;
    }

    /// O que o computador aperta agora, lutando como `me`. `now`: o mesmo relógio do `tick`.
    pub fn input(&mut self, duel: &Duel, me: usize, now: u64) -> Input {
        if let Some((b, at)) = self.follow {
            if now >= at {
                self.follow = None;
                self.tap(b);
            }
        }
        if now < self.think_at {
            return self.input;
        }
        self.think_at = now + self.reaction_ms / 2 + (self.rng.next() * self.reaction_ms as f32) as u64;
        let (f, foe) = (&duel.fighters[me], &duel.fighters[1 - me]);
        let gap = foe.center() - f.center();
        let dist = gap.abs();
        let toward = gap > 0.0;
        self.input.left = false;
        self.input.right = false;
        self.input.down = false;
        // bola de laser vindo: pula ou defende
        if let Some(s) = foe.shot {
            let coming = (f.center() - s.x) * s.dir as f32 > 0.0 && (f.center() - s.x).abs() < 45.0;
            if coming && self.rng.chance(0.6) {
                if self.rng.chance(0.4) {
                    self.tap(JUMP);
                } else {
                    self.guard(toward, s.kind == ShotKind::Barrel);
                }
                return self.input;
            }
        }
        // o outro está batendo e eu estou perto: às vezes defende (baixo se for golpe baixo)
        if let Some(s) = foe.strike.filter(|s| !s.landed) {
            if (dist < 34.0 || matches!(s.mv, Move::Own(o) if o.far() && dist < 72.0)) && self.rng.chance(0.45) {
                self.guard(toward, s.zone() == Zone::Low);
                return self.input;
            }
        }
        // pulou perto de mim: gancho
        if foe.y > 4.0 && dist < 26.0 && self.rng.chance(0.5) {
            self.tap(UPPER);
            return self.input;
        }
        if f.meter >= MAX_METER && dist < 80.0 && self.rng.chance(0.5) {
            self.tap(SUPER);
        } else if f.meter >= 1.0 && dist < 22.0 && self.rng.chance(0.4) {
            self.tap(SPECIAL);
        } else if f.who != Who::Clawd {
            self.own_way(f, foe, now);
        } else if dist < 20.0 && foe.action == Action::Block && self.rng.chance(0.4) {
            // defendendo em pé? agarra ou vai por baixo
            let b = if self.rng.chance(0.5) { GRAB } else { SWEEP };
            self.tap(b);
        } else if dist < 21.0 {
            let r = self.rng.next();
            if r < 0.3 {
                // soco e emenda
                self.tap(PUNCH);
                let next = if self.rng.chance(0.5) { KICK } else { FIREBALL };
                self.follow = Some((next, now + 150));
            } else if r < 0.45 {
                self.tap(KICK);
            } else if r < 0.55 {
                self.input.down = true;
                self.tap(KICK);
            } else if r < 0.62 {
                self.tap(SWEEP);
            } else if r < 0.68 {
                self.tap(GRAB);
            } else if r < 0.8 {
                // recua um pouco
                self.input.left = toward;
                self.input.right = !toward;
            } else {
                let low = self.rng.chance(0.4);
                self.guard(toward, low);
            }
        } else if dist < 70.0 && f.shot.is_none() && self.rng.chance(0.3) {
            self.tap(FIREBALL);
        } else {
            self.input.left = !toward;
            self.input.right = toward;
            if self.rng.chance(0.06) {
                self.tap(JUMP);
            }
        }
        self.input
    }

    /// Aperta `b` e, `wait` ms depois, `next`.
    fn then(&mut self, b: usize, next: usize, wait: u64, now: u64) {
        self.tap(b);
        self.follow = Some((next, now + wait));
    }

    /// Longe demais para o que ele sabe fazer: chega perto (às vezes pulando).
    fn approach(&mut self, toward: bool, hop: f32) {
        self.input.left = !toward;
        self.input.right = toward;
        if self.rng.chance(hop) {
            self.tap(JUMP);
        }
    }

    /// O jeito de cada um dos outros lutadores.
    fn own_way(&mut self, f: &Fighter, foe: &Fighter, now: u64) {
        let gap = foe.center() - f.center();
        let (dist, toward) = (gap.abs(), gap > 0.0);
        let blocking = matches!(foe.action, Action::Block | Action::Crouch);
        let r = self.rng.next();
        // de perto, sem nada especial para fazer: recua ou defende
        let rest = |bot: &mut Bot| {
            if bot.rng.chance(0.5) {
                bot.input.left = toward;
                bot.input.right = !toward;
            } else {
                let low = bot.rng.chance(0.4);
                bot.guard(toward, low);
            }
        };
        match f.who {
            Who::Clawd => {}
            Who::Cat => match dist {
                d if d < 21.0 => match r {
                    r if r < 0.25 => self.then(PUNCH, SWEEP, 150, now),
                    r if r < 0.35 => self.then(PUNCH, KICK, 150, now),
                    r if r < 0.55 => self.tap(SWEEP),
                    r if r < 0.65 => {
                        self.input.down = true;
                        self.tap(KICK);
                    }
                    r if r < 0.65 + if blocking { 0.2 } else { 0.08 } => self.tap(GRAB),
                    _ => rest(self),
                },
                d if (30.0..62.0).contains(&d) && r < 0.4 => self.tap(FIREBALL),
                _ => self.approach(toward, 0.06),
            },
            Who::Pirate => match dist {
                d if d < 22.0 => match r {
                    r if r < 0.22 => self.then(PUNCH, KICK, 150, now),
                    r if r < 0.38 => self.tap(KICK),
                    r if r < 0.5 => {
                        self.input.down = true;
                        self.tap(KICK);
                    }
                    r if r < 0.5 + if blocking { 0.2 } else { 0.08 } => self.tap(GRAB),
                    r if r < 0.7 => self.tap(PUNCH),
                    _ => rest(self),
                },
                // puxa e emenda um soco
                d if d < 68.0 && r < 0.2 => self.then(FIREBALL, PUNCH, 700, now),
                d if d > 36.0 && r < 0.36 && f.shot.is_none() => self.tap(SWEEP),
                _ => self.approach(toward, 0.05),
            },
            Who::Viking => match dist {
                d if d < 23.0 => match r {
                    r if r < 0.25 => self.then(PUNCH, KICK, 150, now),
                    r if r < 0.45 => self.tap(KICK),
                    r if r < 0.6 => self.tap(SWEEP),
                    r if r < 0.6 + if blocking { 0.25 } else { 0.12 } => self.tap(GRAB),
                    _ => rest(self),
                },
                // investe por dentro do tiro
                d if d < 66.0 && (r < 0.3 || foe.shot.is_some() && r < 0.6) => self.tap(FIREBALL),
                d if d < 50.0 && r < 0.42 => self.tap(SWEEP),
                _ => self.approach(toward, 0.03),
            },
            Who::Astronaut if !f.grounded() => {
                self.input.left = !toward;
                self.input.right = toward;
                match dist {
                    d if d < 14.0 && f.y > 10.0 && r < 0.6 => self.tap(SWEEP),
                    d if d < 24.0 && f.y < 14.0 && r < 0.6 => self.tap(KICK),
                    d if (24.0..75.0).contains(&d) && f.y > 10.0 && r < 0.5 => self.tap(FIREBALL),
                    _ if f.fuel && r < 0.8 => self.tap(JUMP),
                    _ => {}
                }
            }
            Who::Astronaut => match dist {
                d if d < 21.0 => match r {
                    r if r < 0.25 => self.then(PUNCH, KICK, 150, now),
                    r if r < 0.4 => self.tap(UPPER),
                    r if r < 0.5 => self.tap(SWEEP),
                    r if r < 0.5 + if blocking { 0.2 } else { 0.08 } => self.tap(GRAB),
                    r if r < 0.75 => self.approach(!toward, 1.0),
                    _ => rest(self),
                },
                d if d < 90.0 && r < 0.4 => self.approach(toward, 1.0),
                d if d < 80.0 && r < 0.55 && f.shot.is_none() => self.tap(FIREBALL),
                _ => self.approach(toward, 0.1),
            },
        }
    }
}
