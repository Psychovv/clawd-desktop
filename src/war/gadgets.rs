//! As armas que vieram do Worms: a mina de mão, a bomba de fedor e o veneno dela, o pombo-correio, a
//! toupeira, a panela de pressão e o Escolher o Clawd.

use super::blast::blast_on;
use super::shell::{shot, Flight};
use super::{Fighter, Fx, Prop, Shell, Thing, War, Weapon, World, DT};

/// Veneno: quanto tira de cada vez, por quantas vezes do time. Nunca mata: para em 1 de vida.
pub(super) const POISON: i32 = 8;
pub(super) const POISON_TURNS: u8 = 3;
/// Quanto do empurrão de uma explosão o fedor dá.
const WAFT: f32 = 0.3;
/// Pombo: velocidade, quanto vira por segundo (e quanto isso aumenta), quando começa a virar e quanto voa.
const PIGEON_SPEED: f32 = 165.0;
const PIGEON_TURN: (f32, f32) = (2.4, 1.5);
const PIGEON_WAIT: u64 = 200;
const PIGEON_MS: u64 = 6000;
/// Toupeira: velocidade embaixo da terra, por quantos passos cava e o raio do túnel.
const MOLE_SPEED: f32 = 90.0;
const MOLE_STEPS: u16 = 50;
const MOLE_R: f32 = 5.0;
/// Panela: quanto dura no máximo, e quanto apita depois de parar.
pub(super) const COOKER_MS: u64 = 8000;
pub const WHISTLE_MS: u64 = 1500;
/// Minas, barris e o resto: o máximo no mapa (é o que cabe no pacote da rede).
pub const MAX_PROPS: usize = 20;
/// Saiu do lugar mais que isto: não troca mais de Clawd.
const STAY: f32 = 3.0;

impl War {
    /// Deixa uma mina no pé. Ela só acorda na próxima vez.
    pub(super) fn lay_mine(&mut self) {
        self.spend();
        let f = self.acting();
        let ahead = f.x + f.dir * 5.0;
        let x = if (1..5).any(|d| self.world.land.at(ahead.round() as i32, f.y as i32 - d)) { f.x } else { ahead };
        let mine = Prop { thing: Thing::Mine, x, y: f.y - 1.0, vy: 0.0, fuse: None, born: self.turn };
        if self.props.len() >= MAX_PROPS {
            // já tem mina demais: some a mais velha das que alguém deixou
            let old = (0..self.props.len()).filter(|&i| self.props[i].born > 0).min_by_key(|&i| self.props[i].born);
            self.props.remove(old.unwrap_or(0));
        }
        self.props.push(mine);
        self.start_retreat();
    }

    /// A bomba de fedor abriu: quase não machuca, mas envenena quem estiver perto. A terra fica inteira.
    pub(super) fn reek(&mut self, x: f32, y: f32, r: f32, dmg: f32) {
        self.effect(Fx::Gas { r }, x, y);
        for i in 0..self.fighters.len() {
            let f = &mut self.fighters[i];
            let Some((force, dx, dy)) = blast_on(f, x, y, r).filter(|_| f.alive && !f.swallowed()) else { continue };
            f.vx += dx * 230.0 * force * WAFT;
            f.vy += (dy * 200.0 - 90.0) * force * WAFT;
            f.grounded = false;
            f.walking = false;
            f.poison = POISON_TURNS;
            self.hurt(i, (dmg * force).round() as i32);
        }
        self.stink_boss(x, y, r, dmg, POISON_TURNS);
    }

    /// Começou a vez do time: o veneno tira mais um pouco de cada um dele.
    pub(super) fn sicken(&mut self) {
        let team = self.acting().team;
        for i in 0..self.fighters.len() {
            let f = &mut self.fighters[i];
            if f.team != team || !f.alive || f.poison == 0 {
                continue;
            }
            f.poison -= 1;
            let lost = POISON.min(f.hp - 1);
            if lost > 0 {
                f.hp -= lost;
                let (x, y) = (f.x, f.y - 16.0);
                self.effect(Fx::Damage(lost), x, y);
            }
        }
    }

    /// Solta o pombo na direção da mira; ele faz a curva até (x, y).
    pub(super) fn release_pigeon(&mut self, x: f32, y: f32) {
        self.shells.push(pigeon(self.acting(), self.active, (x, y)));
        self.start_retreat();
    }

    /// Ainda dá para trocar quem joga? Só antes de sair do lugar, e se tiver com quem trocar.
    pub(super) fn can_swap(&self) -> bool {
        let f = self.acting();
        let free = self.throws == 0 && !self.glide && !self.half_done();
        free && self.alive(f.team) > 1 && (f.x - self.from.0).abs() < STAY && (f.y - self.from.1).abs() < STAY
    }

    /// Passa a vez para o próximo do mesmo time. Gasta na primeira; depois, é só ir passando.
    pub(super) fn swap(&mut self) {
        if !self.can_swap() {
            return;
        }
        if !self.picking {
            self.spend();
            self.picking = true;
        }
        let (size, team) = (self.rules.team(), self.acting().team);
        let at = self.active - team * size;
        let Some(pick) = (1..size).map(|d| (at + d) % size).find(|&i| self.fighters[team * size + i].alive) else { return };
        self.fighters[self.active].walking = false;
        self.active = team * size + pick;
        self.next[team] = (pick + 1) % size;
        self.gait = super::moves::Gait::default();
        self.stand();
        let (x, y) = self.from;
        self.effect(Fx::Warp, x, y);
    }

    /// Guarda de onde quem joga começou.
    pub(crate) fn stand(&mut self) {
        self.from = (self.acting().x, self.acting().y);
    }

    /// A toupeira cavando: abre o túnel por onde passou.
    pub(super) fn burrow(&mut self, s: &Shell) {
        if s.weapon == Weapon::Mole && s.dive && s.hits % 3 == 1 {
            let q = |v: f32| (v * 10.0).round() / 10.0;
            self.dig(q(s.x), q(s.y), MOLE_R);
        }
    }
}

pub(super) fn pigeon(f: &Fighter, owner: usize, goal: (f32, f32)) -> Shell {
    Shell { goal, ..shot(f, owner, Weapon::Pigeon, 1.0, PIGEON_SPEED) }
}

impl Shell {
    /// A panela já parou e está apitando?
    pub fn whistling(&self) -> bool {
        self.weapon == Weapon::Cooker && self.fuse != COOKER_MS
    }
}

/// O pombo vira aos poucos para onde mandaram, cada vez mais fechado. `true`: chegou, ou cansou.
pub(super) fn steer(s: &mut Shell) -> bool {
    let (dx, dy) = (s.goal.0 - s.x, s.goal.1 - s.y);
    if s.age >= PIGEON_MS || dx.hypot(dy) < 4.0 {
        return true;
    }
    if s.age > PIGEON_WAIT {
        let now = s.vy.atan2(s.vx);
        let off = (dy.atan2(dx) - now + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let most = (PIGEON_TURN.0 + PIGEON_TURN.1 * s.age as f32 / 1000.0) * DT;
        let a = now + off.clamp(-most, most);
        (s.vx, s.vy) = (a.cos() * PIGEON_SPEED, a.sin() * PIGEON_SPEED);
    }
    false
}

/// A toupeira: voa como uma pedra e, onde cair, continua por baixo da terra no mesmo rumo.
pub(super) fn tunnel(world: &World, s: &mut Shell, touches: impl Fn(&Shell) -> bool) -> Flight {
    if s.dive {
        s.hits += 1;
        (s.x, s.y) = (s.x + s.vx * DT, s.y + s.vy * DT);
        if touches(s) || s.hits >= MOLE_STEPS {
            return Flight::Boom;
        }
    } else {
        s.vy += world.gravity * DT;
        let n = (s.vx.abs().max(s.vy.abs()) * DT).ceil().max(1.0);
        for _ in 0..n as i32 {
            (s.x, s.y) = (s.x + s.vx * DT / n, s.y + s.vy * DT / n);
            if touches(s) {
                return Flight::Boom;
            }
            if world.land.at(s.x.round() as i32, s.y.round() as i32) {
                let v = s.vx.hypot(s.vy).max(1.0);
                (s.vx, s.vy) = (s.vx / v * MOLE_SPEED, s.vy / v * MOLE_SPEED);
                (s.dive, s.hits) = (true, 0);
                break;
            }
        }
    }
    if world.outside(s.x, s.y) { Flight::Gone } else { Flight::On }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{flat, none, run, throw, until_next_turn};
    use super::super::*;
    use super::*;

    /// Campo liso com uma de cada na mão.
    fn armed() -> War {
        let mut war = flat();
        war.ammo.iter_mut().for_each(|a| a[Weapon::Sticky.slot()..].fill(1));
        war
    }

    fn pick(war: &mut War, w: Weapon) {
        run(war, 2, Input { weapon: Some(w), ..none() });
        assert_eq!(war.weapon, w);
    }

    /// Onde foi a (última) explosão.
    fn boom(war: &mut War) -> (f32, f32) {
        while !war.shells.is_empty() {
            war.step(none());
        }
        let e = war.effects.iter().rev().find(|e| matches!(e.fx, Fx::Boom { .. })).expect("explodiu");
        (e.x, e.y)
    }

    #[test]
    fn the_sticky_grenade_stays_where_it_hits_even_on_the_ceiling() {
        let mut war = armed();
        war.world.land.rect(0, 120, 640, 10, 1);
        war.fighters[0].aim = 70.0;
        war.step(Input { fuse: 4, ..none() });
        throw(&mut war, Weapon::Sticky, 60);
        run(&mut war, 60, none());
        let s = war.shells[0].clone();
        assert!(s.grounded && (128.0..134.0).contains(&s.y), "{s:?}");
        run(&mut war, 60, none());
        assert_eq!((war.shells[0].x, war.shells[0].y), (s.x, s.y));
        // tiraram o teto: cai
        let mut fall = war.clone();
        fall.world.land.rect(0, 120, 640, 10, 0);
        run(&mut fall, 20, none());
        assert!(fall.shells[0].y > s.y + 8.0);
        assert_eq!(boom(&mut war), (s.x, s.y));
        assert!(war.now >= s.fuse);
    }

    #[test]
    fn the_mole_digs_and_blows_under_the_ground() {
        let mut war = armed();
        war.fighters[1].x = 600.0;
        war.fighters[3].x = 620.0;
        war.fighters[0].aim = -45.0;
        throw(&mut war, Weapon::Mole, 1);
        let (_, y) = boom(&mut war);
        assert!(y > 230.0, "{y}");
        assert!(war.holes.len() > 5 && !war.world.land.at(war.holes[1].0 as i32, war.holes[1].1 as i32));
        // Espaço explode antes
        let mut war = armed();
        war.fighters[0].aim = -45.0;
        throw(&mut war, Weapon::Mole, 1);
        run(&mut war, 12, none());
        war.step(Input { fire: true, ..none() });
        war.step(none());
        assert!(war.shells.is_empty());
    }

    #[test]
    fn a_laid_mine_sleeps_until_the_next_turn() {
        let mut war = armed();
        war.fighters[3].x = 72.0;
        throw(&mut war, Weapon::Mine, 1);
        assert_eq!((war.props.len(), war.ammo[0][Weapon::Mine.slot()]), (1, 0));
        // correr em cima não acorda
        run(&mut war, 40, Input { right: true, ..none() });
        run(&mut war, 40, Input { left: true, ..none() });
        assert!(war.props[0].fuse.is_none() && war.fighters[3].hp == 100);
        until_next_turn(&mut war);
        run(&mut war, 200, none());
        assert!(war.props.is_empty() && war.fighters[3].hp < 80);
    }

    #[test]
    fn mines_never_pile_up_past_the_limit() {
        let mut war = armed();
        let mine = |n: u32| Prop { thing: Thing::Mine, x: 300.0 + 3.0 * n as f32, y: 200.0, vy: 0.0, fuse: None, born: n };
        war.fighters.iter_mut().skip(1).for_each(|f| f.x = 620.0);
        war.props = (0..MAX_PROPS as u32).map(mine).collect();
        war.turn = 90;
        war.lay_mine();
        assert_eq!(war.props.len(), MAX_PROPS);
        assert!(war.props.iter().any(|p| p.born == 0) && !war.props.iter().any(|p| p.born == 1), "sai a mais velha das deixadas");
    }

    #[test]
    fn the_stink_poisons_three_turns_and_never_kills() {
        let mut war = armed();
        war.fighters[3].x = 160.0;
        war.fighters[3].hp = 100;
        let (r, dmg) = Weapon::Stink.blast();
        war.reek(160.0, 195.0, r, dmg);
        assert_eq!((war.fighters[3].hp, war.fighters[3].poison), (85, 3));
        assert!(war.holes.is_empty(), "a terra fica inteira");
        let mut left = Vec::new();
        for _ in 0..9 {
            war.step(Input { skip: true, ..none() });
            until_next_turn(&mut war);
            left.push(war.fighters[3].hp);
        }
        assert_eq!(left.iter().min(), Some(&61), "{left:?}");
        assert_eq!(left[0], 77, "já dói na primeira vez do time");
        // com pouca vida para em 1, e a caixa de vida cura
        let f = &mut war.fighters[3];
        (f.hp, f.poison) = (3, 3);
        war.active = 3;
        war.sicken();
        war.sicken();
        assert_eq!((war.fighters[3].hp, war.fighters[3].alive), (1, true));
        war.crates.push(Crate { x: war.fighters[3].x, y: war.fighters[3].y, loot: Loot::Health, grounded: true });
        run(&mut war, 3, none());
        assert_eq!((war.fighters[3].hp, war.fighters[3].poison), (1 + HEAL, 0));
    }

    #[test]
    fn the_pigeon_turns_around_a_wall() {
        let mut war = armed();
        war.fighters[1].x = 600.0;
        war.fighters[3].x = 260.0;
        // muro no meio: em linha reta não passa
        war.world.land.rect(150, 145, 12, 55, 1);
        war.fighters[0].aim = 75.0;
        pick(&mut war, Weapon::Pigeon);
        war.step(Input { fire: true, target: Some((260.0, 193.0)), ..none() });
        assert_eq!(war.shells.len(), 1);
        let (x, y) = boom(&mut war);
        assert!((x - 260.0).abs() < 12.0 && y > 180.0, "{x} {y}");
        assert!(war.fighters[3].hp < 75);
    }

    #[test]
    fn the_cooker_stops_whistles_and_blows() {
        let mut war = armed();
        war.fighters[1].x = 600.0;
        war.fighters[3].x = 620.0;
        war.fighters[0].aim = 45.0;
        throw(&mut war, Weapon::Cooker, 40);
        let (mut quiet, mut loud) = (0, 0);
        while let Some(s) = war.shells.first() {
            if s.whistling() { loud += 1 } else { quiet += 1 }
            war.step(none());
        }
        assert!(quiet > 20 && (WHISTLE_MS / STEP_MS).abs_diff(loud) <= 1, "{quiet} {loud}");
        assert!(war.effects.iter().any(|e| matches!(e.fx, Fx::Boom { r } if r == 28.0)));
    }

    #[test]
    fn swapping_only_works_before_moving_and_costs_one() {
        let mut war = armed();
        let press = |war: &mut War| {
            war.step(none());
            war.step(Input { fire: true, ..none() });
        };
        let (until, team) = (war.phase, war.rules.team());
        war.stand();
        pick(&mut war, Weapon::Swap);
        press(&mut war);
        assert_eq!((war.active, war.ammo[0][Weapon::Swap.slot()]), (1, 0));
        assert_eq!(war.phase, until, "a vez continua");
        // continua trocando sem gastar, até dar a volta
        (1..team).for_each(|_| press(&mut war));
        assert_eq!(war.active, 0);
        press(&mut war);
        assert_eq!(war.active, 1);
        run(&mut war, 30, Input { right: true, ..none() });
        press(&mut war);
        assert_eq!(war.active, 1, "já andou");
        // e a próxima vez do time é do seguinte
        assert_eq!(war.next[0], 2 % team);
        // sozinho não tem com quem trocar
        let mut war = armed();
        war.stand();
        war.fighters.iter_mut().take(team).skip(1).for_each(|f| f.alive = false);
        assert!(!war.has(0, Weapon::Swap));
    }
}
