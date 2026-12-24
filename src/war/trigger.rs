//! A vez de quem joga: escolher a arma, mirar, carregar, clicar no mapa e atirar.

use super::shell::{bombs, shot};
use super::{guns, Fx, Input, Shell, War, Weapon, DT, ENDLESS, FUSES, STEP_MS, TALL};
use crate::geom::clamp;

pub(super) const CHARGE_MS: f32 = 1300.0;
/// Mochila a jato: segundos de combustível.
pub const JET_FUEL: f32 = 3.2;

impl War {
    pub fn has(&self, team: usize, w: Weapon) -> bool {
        let mine = team == self.acting().team;
        let spare = mine && (w == Weapon::Rope && self.throws > 0 || w == Weapon::Swap && self.picking);
        if w == Weapon::Swap && (self.alive(team) < 2 || mine && !self.can_swap()) {
            return false;
        }
        (self.ammo[team][w.slot()] > 0 || spare || (w == Weapon::Shotgun && self.half_done())) && self.works(w) && !self.locked(w)
    }

    /// Serve neste mapa? Na caverna nada cai do céu, e na lua não venta.
    pub(super) fn works(&self, w: Weapon) -> bool {
        match w {
            Weapon::Strike => !self.map.roofed(),
            Weapon::Fan => self.world.windy(),
            _ => true,
        }
    }

    /// A vez de alguém: andar, mirar, carregar, atirar.
    pub(super) fn play(&mut self, input: Input, until: u64) {
        if !input.fire {
            self.armed = true;
        }
        let pressed = input.fire && !self.prev.fire && self.armed;
        if let Some(w) = input.weapon.filter(|_| self.charge.is_none() && !self.half_done()) {
            let team = self.fighters[self.active].team;
            if self.has(team, w) {
                self.weapon = w;
                // granada, dinamite, mina e panela saem até pendurado
                if !self.can_drop() {
                    self.drop_tools();
                }
            }
        }
        if self.charge.is_none() && FUSES.contains(&input.fuse) {
            self.fuse = input.fuse;
        }
        if input.skip && !self.prev.skip {
            self.settle();
            return;
        }
        let f = &mut self.fighters[self.active];
        f.walking = false;
        if input.up != input.down && self.jet.is_none() && self.rope.is_none() {
            f.aim = guns::tilt(f.aim, input);
        }
        if self.charge.is_none() || self.can_drop() {
            self.steer(input);
        }
        if self.now >= until {
            if let Some(power) = self.charge {
                self.fire(power);
            } else {
                self.settle();
            }
            return;
        }
        if let Some(c) = self.charge {
            let c = c + STEP_MS as f32 / CHARGE_MS;
            if !input.fire || c >= 1.0 {
                self.fire(c.min(1.0));
            } else {
                self.charge = Some(c);
            }
        } else if pressed && !self.can_drop() && (self.jet.is_some() || self.drill.is_some() || self.rope.is_some()) {
            self.drop_tools();
        } else if pressed && self.weapon == Weapon::Rope && self.throws > 0 {
            // no ar também vale: solta de um lado e prende do outro
            self.throw_rope();
        } else if pressed && (self.fighters[self.active].grounded || self.can_drop() || self.weapon == Weapon::Umbrella) && self.has(self.fighters[self.active].team, self.weapon) {
            if self.weapon.charges() {
                self.charge = Some(0.0);
            } else if self.weapon.targets() {
                self.aim_at(input.target);
            } else {
                self.fire(1.0);
            }
        }
    }

    /// Armas que usam o lugar do mouse: não vale fora do mapa nem dentro da terra.
    fn aim_at(&mut self, target: Option<(f32, f32)>) {
        let Some((x, y)) = target else { return };
        let (w, i) = (self.world.land.w as f32, self.active);
        if !(6.0..w - 6.0).contains(&x) || !self.can_aim(x, y) {
            return;
        }
        self.spend();
        if matches!(self.weapon, Weapon::Strike | Weapon::Statue | Weapon::Pigeon) {
            self.wind_up();
        }
        match self.weapon {
            Weapon::Wall => self.build(x, y),
            Weapon::Undo => self.undo(x, y),
            Weapon::Pigeon => self.release_pigeon(x, y),
            Weapon::Teleport => {
                let (ox, oy) = (self.fighters[i].x, self.fighters[i].y);
                self.effect(Fx::Warp, ox, oy);
                self.effect(Fx::Warp, x, y);
                let f = &mut self.fighters[i];
                (f.x, f.y, f.vx, f.vy, f.grounded) = (x, y, 0.0, 0.0, false);
                self.settle();
            }
            Weapon::Strike => {
                self.effect(Fx::Plane, x, 26.0);
                let dir = self.fighters[i].dir;
                self.shells.extend(bombs(x, dir, i));
                self.start_retreat();
            }
            _ => {
                self.shells.push(Shell { y: -20.0, vy: 60.0, ..Shell::new(self.weapon, x, i) });
                self.start_retreat();
            }
        }
    }

    /// A arma de clicar de agora vale em (x, y)?
    pub fn can_aim(&self, x: f32, y: f32) -> bool {
        match self.weapon {
            Weapon::Teleport => self.can_warp(x, y),
            Weapon::Wall => self.can_build(x, y),
            Weapon::Undo => self.can_undo(x, y),
            _ => true,
        }
    }

    /// Cabe alguém com os pés em (x, y)?
    pub fn can_warp(&self, x: f32, y: f32) -> bool {
        (6.0..self.world.land.w as f32 - 6.0).contains(&x) && y > TALL as f32 && y < self.world.sea - 2.0 && !self.world.blocked(x, y) && !self.world.bumps(x, y - 4.0)
    }

    /// Gasta a munição da arma de agora.
    pub(super) fn spend(&mut self) {
        let left = &mut self.ammo[self.fighters[self.active].team][self.weapon.slot()];
        if *left != ENDLESS {
            *left = left.saturating_sub(1);
        }
    }

    /// Voando com a mochila: para cima sobe, para os lados empurra.
    pub(super) fn fly_jet(&mut self, input: Input, fuel: f32) {
        let f = &mut self.fighters[self.active];
        let side = f32::from(i8::from(input.right) - i8::from(input.left));
        let mut left = fuel;
        if input.up {
            f.grounded = false;
            f.vy = (f.vy - 620.0 * DT).max(-105.0);
            left -= DT;
        }
        if side != 0.0 {
            f.dir = side;
        }
        if !f.grounded {
            if side != 0.0 {
                f.vx = clamp(f.vx + side * 260.0 * DT, -88.0, 88.0);
                left -= DT * 0.4;
            } else {
                f.vx *= 0.96;
            }
        }
        self.jet = (left > 0.0).then_some(left);
    }

    fn fire(&mut self, power: f32) {
        self.charge = None;
        let i = self.active;
        let f = self.fighters[i].clone();
        if self.weapon == Weapon::Rope {
            self.throw_rope();
            return;
        }
        if self.weapon == Weapon::Umbrella {
            if !self.glide {
                self.spend();
                self.glide = true;
                self.effect(Fx::Puff, f.x, f.y - 14.0);
            }
            return;
        }
        if self.weapon == Weapon::Shotgun {
            self.blast_gun();
            return;
        }
        if self.weapon == Weapon::Shove {
            self.wind_up();
            self.shove(i);
            self.start_retreat();
            return;
        }
        if self.weapon == Weapon::Mine {
            self.lay_mine();
            return;
        }
        if self.weapon == Weapon::Swap {
            self.swap();
            return;
        }
        self.spend();
        match self.weapon {
            Weapon::Jet => {
                self.jet = Some(JET_FUEL);
                return;
            }
            Weapon::Drill => {
                self.start_drill();
                return;
            }
            Weapon::Fan => {
                self.blow(power);
                return;
            }
            _ => self.wind_up(),
        }
        if self.weapon.charges() {
            self.remember(power);
        }
        let mut s = shot(&f, i, self.weapon, power, self.force);
        if self.weapon.timed() {
            s.fuse = self.fuse as u64 * 1000;
        }
        if !f.grounded {
            // pendurado ou voando: sai com o embalo dele
            (s.vx, s.vy) = (s.vx + f.vx, s.vy + f.vy);
        }
        self.shells.push(s);
        self.start_retreat();
    }
}
