//! A espingarda (tiro reto, dois por vez), a marca do último tiro e a maré que avisa antes.

use super::bot::Plan;
use super::{Fighter, Fx, Input, War, Weapon, DT, HALF, TALL};
use crate::geom::clamp;

/// Quantos tiros a espingarda dá na mesma vez, quanto cada um tira e até onde vai.
pub const BARRELS: u8 = 2;
const PELLETS: i32 = 25;
const RANGE: i32 = 260;
/// Buraco que ela abre na terra.
const NICK: f32 = 6.0;
/// Maré: quanto sobe na primeira vez, quanto acelera por vez e o máximo; e a pressa da água (px/s).
const TIDE_FIRST: f32 = 5.0;
const TIDE_MORE: f32 = 1.0;
const TIDE_MAX: f32 = 14.0;
const TIDE_SPEED: f32 = 16.0;
/// Pavio da granada, em segundos.
pub const FUSES: std::ops::RangeInclusive<u8> = 1..=5;
pub(super) const FUSE: u8 = 3;

/// O último tiro de um Clawd: para que lado, o ângulo e a força.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub dir: f32,
    pub aim: f32,
    pub power: f32,
}

/// O que o tiro da espingarda encontrou.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hit {
    x: f32,
    y: f32,
    who: Option<usize>,
    /// Pegou no chefe (`true`: no ponto fraco).
    boss: Option<bool>,
}

impl War {
    /// Segue a mira em linha reta até a primeira coisa.
    fn trace(&self, dir: f32, aim: f32) -> Hit {
        let me = self.acting();
        let ((cx, cy), a) = (me.center(), aim.to_radians());
        let (dx, dy) = (a.cos() * dir, -a.sin());
        let at = |d: i32| (cx + dx * d as f32, cy + dy * d as f32);
        for d in 4..=RANGE {
            let (x, y) = at(d);
            super::toil(2);
            let body = |f: &Fighter| {
                let (fx, fy) = f.center();
                f.alive && (x - fx).abs() <= HALF as f32 + 1.0 && (y - fy).abs() <= TALL as f32 / 2.0 + 1.0
            };
            let who = (0..self.fighters.len()).find(|&i| i != self.active && body(&self.fighters[i]));
            let thing = self.props.iter().any(|p| (p.x - x).hypot(p.y - 4.0 - y) < 5.0) || self.crates.iter().any(|c| (c.x - x).hypot(c.y - 4.0 - y) < 5.0);
            let boss = self.world.bulk.iter().find(|p| (p.x - x).powi(2) + (p.y - y).powi(2) <= p.r * p.r).map(|p| p.weak);
            if who.is_some() || boss.is_some() || thing || self.world.land.at(x.round() as i32, y.round() as i32) {
                return Hit { x, y, who, boss: boss.filter(|_| who.is_none()) };
            }
        }
        let (x, y) = at(RANGE);
        Hit { x, y, who: None, boss: None }
    }

    /// Um tiro de espingarda. O primeiro gasta a arma e deixa a vez correr; o segundo encerra.
    pub(super) fn blast_gun(&mut self) {
        if self.barrels == 0 {
            self.spend();
            self.barrels = BARRELS;
        }
        self.barrels -= 1;
        self.wind_up();
        let (dir, aim) = (self.acting().dir, self.acting().aim);
        let hit = self.trace(dir, aim);
        self.effect(Fx::Trace, hit.x, hit.y);
        if let Some(i) = hit.who {
            let (dx, dy) = self.acting().aim_dir();
            let f = &mut self.fighters[i];
            f.vx += dx * 75.0;
            f.vy += dy * 60.0 - 50.0;
            f.grounded = false;
            self.hurt(i, PELLETS * self.power(Weapon::Shotgun) as i32);
        }
        if let Some(weak) = hit.boss {
            self.wound(PELLETS * self.power(Weapon::Shotgun) as i32, weak);
        }
        let q = |v: f32| (v * 10.0).round() / 10.0;
        if hit.who.is_some() || self.world.land.at(hit.x.round() as i32, hit.y.round() as i32) {
            self.dig(q(hit.x), q(hit.y), NICK);
        }
        self.chain(hit.x, hit.y, NICK);
        // o segundo tiro, ou não sobrou em quem atirar
        if self.barrels == 0 || self.beaten() {
            self.barrels = 0;
            self.start_retreat();
        }
    }

    /// Ainda falta o segundo tiro: não dá para trocar de arma.
    pub fn half_done(&self) -> bool {
        self.barrels > 0
    }

    /// Na primeira rodada é só mira: nada do que faz estrago fácil ou leva para o colo do inimigo.
    pub fn locked(&self, w: Weapon) -> bool {
        self.turn <= 2 && matches!(w, Weapon::Cat | Weapon::Strike | Weapon::Statue | Weapon::Triple | Weapon::Dynamite | Weapon::Teleport | Weapon::Mole | Weapon::Pigeon | Weapon::Cooker)
    }

    /// Pendurado na corda ou voando: o que se larga da mão ainda dá para soltar.
    pub(super) fn can_drop(&self) -> bool {
        matches!(self.weapon, Weapon::Grenade | Weapon::Dynamite | Weapon::Sticky | Weapon::Mine | Weapon::Cooker) && (self.jet.is_some() || self.rope.is_some() || (self.glide && !self.acting().grounded))
    }

    /// Quanto a água sobe no turno `turn`.
    fn rise(&self, turn: u32) -> f32 {
        let since = turn.checked_sub(self.tide_turn());
        since.map_or(0.0, |n| (TIDE_FIRST + n as f32 * TIDE_MORE).min(TIDE_MAX))
    }

    pub(super) fn raise_tide(&mut self) {
        self.sea_goal -= self.rise(self.turn);
    }

    /// A água vai subindo aos poucos até onde tem que chegar.
    pub(super) fn move_tide(&mut self) {
        self.world.sea = (self.world.sea - TIDE_SPEED * DT).max(self.sea_goal);
    }

    /// Até onde a água vai estar quando este mesmo Clawd jogar de novo. `None`: ainda não vai subir.
    pub fn tide_mark(&self) -> Option<f32> {
        let round = 2 * self.alive(self.acting().team).max(1) as u32;
        let more: f32 = (1..=round).map(|n| self.rise(self.turn + n)).sum();
        (more > 0.0).then_some(self.sea_goal - more)
    }

    /// O último tiro de quem joga agora.
    pub fn mark(&self) -> Option<Mark> {
        self.acting().mark
    }

    /// Guarda a mira e a força, para acertar da próxima.
    pub(super) fn remember(&mut self, power: f32) {
        let f = &mut self.fighters[self.active];
        f.mark = Some(Mark { dir: f.dir, aim: f.aim, power });
    }
}

/// Os jeitos de apontar a espingarda.
pub(super) fn aims(me: &Fighter) -> impl Iterator<Item = Plan> {
    let base = Plan { weapon: Weapon::Shotgun, ..Plan::idle(me) };
    [-1.0, 1.0].into_iter().flat_map(move |dir| (0..76).map(move |a| Plan { dir, aim: -70.0 + a as f32 * 2.0, ..base }))
}

/// Apontando assim tem alguém do outro time na linha? Quanto vale.
pub(super) fn sight(war: &War, p: Plan) -> Option<f32> {
    let hit = war.trace(p.dir, p.aim);
    let hits = if war.half_done() { 1 } else { BARRELS as i32 };
    if let Some(weak) = hit.boss {
        return Some((PELLETS * hits) as f32 * if weak { 1.5 } else { 1.0 } + 6.0);
    }
    let foe = hit.who.map(|i| &war.fighters[i]).filter(|f| war.rival(war.acting().team, f.team) && f.hp > 0)?;
    // é tiro certo: vale um pouco mais que um tirão que pode errar
    let dmg = (PELLETS * hits).min(foe.hp + 10) as f32 + 6.0;
    Some(dmg + if foe.hp <= PELLETS * hits { 25.0 } else { 0.0 })
}

/// Mira devagar (com Shift) ou no passo normal.
pub(super) fn tilt(aim: f32, input: Input) -> f32 {
    let speed = super::AIM_SPEED * if input.fine { 0.15 } else { 1.0 };
    let d = if input.up { 1.0 } else { -1.0 };
    clamp(aim + d * speed * DT, super::AIM_MIN, super::AIM_MAX)
}

