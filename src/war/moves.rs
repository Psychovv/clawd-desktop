//! Andar e pular de quem joga: o passo que pega embalo e freia, os três pulos (para a frente, reto e o
//! mortal para trás) e a fuga depois do tiro.

use super::body::step_along;
use super::{Fighter, Fx, Input, War, Weapon, DT, HALF, JUMP_VX, JUMP_VY, STEP_MS};

const WALK: f32 = 30.0;
/// Caiu de um pulo: se ajeita antes de andar ou pular de novo. Sem isto, pular sem parar é o jeito
/// mais rápido de ir a qualquer lugar.
pub(crate) const REST_MS: u64 = 500;
/// Segundos para pegar o passo e para parar.
const PICKUP: f32 = 0.1;
const BRAKE: f32 = 0.06;
/// Um toque mais curto que isso só vira o Clawd (ms).
const TURN_MS: u64 = 80;
/// Cada pixel de subida custa isto de caminhada: ladeira é mais devagar.
const UPHILL: f32 = 0.5;
/// Pulo reto e mortal para trás.
const HOP_VY: f32 = 160.0;
pub(crate) const FLIP_VX: f32 = 24.0;
pub(crate) const FLIP_VY: f32 = 190.0;
/// Até quando o segundo Enter vira mortal (ms).
const FLIP_MS: u64 = 250;
/// Acabou de sair da beirada: ainda dá para pular. Apertou um pouco antes de poder: pula assim que der.
const LATE_MS: u64 = 80;
const EARLY_MS: u64 = 250;
/// Depois do tiro, quanto dá para fugir, e quanto tempo parado encerra a fuga.
pub(super) const RETREAT_MS: u64 = 3000;
const LINGER_MS: u64 = 500;
/// Encostado na parede o pulo guarda o embalo até cair mais rápido que isto: é assim que se sobe um degrau.
pub(crate) const CLING: f32 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hop {
    Front,
    Up,
}

/// O passo de quem joga.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Gait {
    speed: f32,
    /// Subida que falta pagar.
    debt: f32,
    turn_until: u64,
    /// Última vez no chão, se não foi um pulo que tirou de lá.
    floor_at: Option<u64>,
    /// Pulo pedido no ar ou se ajeitando.
    wish: Option<(u64, Hop)>,
    /// O pulo para a frente que ainda pode virar mortal: quando e de onde.
    front: Option<(u64, f32, f32)>,
    /// Saiu do chão pulando.
    hopped: bool,
    /// O vapor jogou: a queda não machuca.
    pub(super) soft: bool,
    /// Última vez que ele se mexeu na fuga.
    moved_at: u64,
}

impl Gait {
    /// Saiu do chão levado por alguma coisa do mapa. `soft`: a queda não machuca.
    pub(super) fn launched(now: u64, soft: bool) -> Gait {
        Gait { hopped: true, soft, moved_at: now, ..Gait::default() }
    }
}

impl War {
    /// Atirou: agora é correr.
    pub(super) fn start_retreat(&mut self) {
        self.retreat = self.now + RETREAT_MS;
        self.gait.moved_at = self.now;
        self.phase = super::Phase::Flying;
    }

    /// Dá para andar depois do tiro? (Quem se machucou não foge mais.)
    fn can_flee(&self) -> bool {
        let f = self.acting();
        let lit = self.shells.iter().any(|s| s.weapon == Weapon::Dynamite);
        f.alive && f.hp > 0 && f.hurt_until <= self.now && (self.now < self.retreat || lit)
    }

    /// Depois do tiro: foge ou fica parado.
    pub(super) fn flee(&mut self, input: Input) {
        if !self.can_flee() {
            self.fighters[self.active].walking = false;
            return;
        }
        if input.fire && !self.prev.fire {
            self.drop_tools();
        }
        self.steer(input);
        if input.left != input.right || input.jump || input.hop || !self.acting().grounded {
            self.gait.moved_at = self.now;
        }
    }

    /// Ainda está fugindo? (Parado, a vez acaba logo.)
    pub(super) fn fleeing(&self) -> bool {
        self.can_flee() && self.now < self.gait.moved_at + LINGER_MS
    }

    /// Acabou de cair de um pulo e ainda está se ajeitando? (Mirar e atirar pode.)
    pub fn resting(&self) -> bool {
        let f = self.acting();
        self.gait.hopped && f.grounded && self.now < f.landed_at + REST_MS
    }

    /// Andar e pular de quem está jogando.
    pub(super) fn steer(&mut self, input: Input) {
        if let Some(left) = self.drill {
            self.bore(input, left);
            return;
        }
        if let Some(fuel) = self.jet {
            self.fly_jet(input, fuel);
        }
        if let Some(rope) = self.rope {
            self.swing(input, rope);
        }
        let now = self.now;
        let ask = if input.jump && !self.prev.jump {
            Some(Hop::Front)
        } else {
            (input.hop && !self.prev.hop).then_some(Hop::Up)
        };
        if ask.is_some() && self.rope.is_some() && !self.acting().grounded {
            // Enter também solta a corda (com outra arma na mão, é o jeito)
            self.rope = None;
            return;
        }
        let resting = self.resting();
        let f = &mut self.fighters[self.active];
        f.walking = false;
        if resting {
            if input.left != input.right {
                f.dir = if input.right { 1.0 } else { -1.0 };
            }
            if let Some(hop) = ask {
                self.gait.wish = Some((now, hop));
            }
            return;
        }
        if f.grounded {
            self.gait.hopped = false;
            self.gait.floor_at = Some(now);
            self.gait.front = None;
            let early = self.gait.wish.take().filter(|w| now <= w.0 + EARLY_MS).map(|w| w.1);
            match ask.or(early) {
                Some(hop) => {
                    if !self.ride() {
                        self.leap(hop);
                    }
                }
                None => self.stroll(input),
            }
            return;
        }
        if self.throws > 0 && input.left != input.right {
            // no ar entre uma corda e outra: vira para mirar
            f.dir = if input.right { 1.0 } else { -1.0 };
        }
        self.gait.speed = 0.0;
        let Some(hop) = ask.filter(|_| self.jet.is_none() && self.rope.is_none()) else { return };
        match self.gait.front {
            Some((at, x, y)) if hop == Hop::Front && now <= at + FLIP_MS => self.flip(x, y),
            _ if self.gait.floor_at.is_some_and(|at| now <= at + LATE_MS) => self.leap(hop),
            _ => self.gait.wish = Some((now, hop)),
        }
    }

    fn leap(&mut self, hop: Hop) {
        let f = &mut self.fighters[self.active];
        (f.vx, f.vy) = if hop == Hop::Front { (JUMP_VX * f.dir, -JUMP_VY) } else { (0.0, -HOP_VY) };
        f.grounded = false;
        let (x, y) = (f.x, f.y);
        self.gait = Gait { front: (hop == Hop::Front).then_some((self.now, x, y)), hopped: true, moved_at: self.gait.moved_at, ..Gait::default() };
        self.effect(Fx::Dust, x, y);
    }

    /// O segundo Enter: o pulo que saiu de (x, y) vira um mortal para trás. Chega na mesma altura e no
    /// mesmo lugar, não importa a pressa.
    fn flip(&mut self, x: f32, y: f32) {
        let (g, now) = (self.world.gravity, self.now);
        let f = &mut self.fighters[self.active];
        let (gone, up) = ((f.x - x).abs(), (y - f.y).max(0.0));
        f.vx = -f.dir * (FLIP_VX + gone * g / (2.0 * FLIP_VY));
        f.vy = -(FLIP_VY * FLIP_VY - 2.0 * g * up).max(0.0).sqrt();
        f.flip_at = Some(now);
        self.gait.front = None;
    }

    /// No chão: anda, vira ou freia.
    fn stroll(&mut self, input: Input) {
        let now = self.now;
        let (f, g) = (&mut self.fighters[self.active], &mut self.gait);
        if input.left == input.right {
            g.speed = (g.speed - WALK * DT / BRAKE).max(0.0);
            let far = g.speed * DT;
            self.walk(far, true);
            return;
        }
        let dir = if input.right { 1.0 } else { -1.0 };
        if f.dir != dir {
            f.dir = dir;
            (g.speed, g.turn_until) = (0.0, now + TURN_MS);
        }
        if now >= g.turn_until {
            f.walking = true;
            g.speed = (g.speed + WALK * DT / PICKUP).min(WALK);
            let far = g.speed * DT;
            self.walk(far, false);
        }
    }

    /// Anda `far` para onde ele olha. `careful`: freando, não passa da beirada.
    fn walk(&mut self, far: f32, careful: bool) {
        let (f, g) = (&mut self.fighters[self.active], &mut self.gait);
        let paid = g.debt.min(far);
        g.debt -= paid;
        if far - paid <= 0.0 {
            return;
        }
        let Some((x, y)) = step_along(&self.world, f.x, f.y, f.dir * (far - paid)) else { return };
        if careful && !self.world.support(x, y) {
            g.speed = 0.0;
            return;
        }
        g.debt = (f.y - y).max(0.0) * UPHILL;
        (f.x, f.y) = (x, y);
    }
}

/// O computador subindo um paredão: vira de costas e dá o mortal.
#[derive(Clone, Copy, Debug)]
pub(super) struct Scale {
    dir: f32,
    tick: u32,
}

impl Scale {
    /// Do lado `dir` tem um lugar alto demais para o pulo comum e baixo o bastante para o mortal?
    pub(super) fn new(war: &War, me: &Fighter, dir: f32) -> Option<Scale> {
        let w = &war.world;
        let fits = |x: f32, up: i32| w.support(x, me.y - up as f32) && !w.blocked(x, me.y - up as f32);
        let ledge = |up: &i32| (HALF + 4..HALF + 16).step_by(4).any(|d| fits(me.x + dir * d as f32, *up));
        let up = (5..=50).find(ledge).filter(|up| *up > 26)?;
        (0..up + 4).all(|d| !w.blocked(me.x, me.y - d as f32)).then_some(Scale { dir, tick: 0 })
    }

    /// O que apertar agora. `None`: já caiu no chão.
    pub(super) fn input(&mut self, war: &War) -> Option<Input> {
        self.tick += 1;
        let jump = matches!(self.tick, 4 | 7);
        if self.tick > 7 + (2000 / STEP_MS) as u32 || (self.tick > 8 && war.acting().grounded) {
            return None;
        }
        let turn = self.tick == 1 && war.acting().dir == self.dir;
        Some(Input { left: turn && self.dir > 0.0, right: turn && self.dir < 0.0, jump, ..Input::default() })
    }
}
