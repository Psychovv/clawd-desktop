//! O ídolo de ouro da Selva: quem pega bate em dobro uma vez, mas o templo acorda e solta uma pedra
//! atrás dele. Ela rola pela pirâmide até quebrar.

use super::{Boost, Fighter, Fx, Shell, Thing, War, Weapon, World, DT, STEP_MS};
use crate::warmap::{Map, Spot};

/// O tempo para fugir: quanto o templo treme antes de a pedra cair.
pub const TREMBLE: u64 = 1300;
/// Quanto tira de quem ela pega.
const HIT: i32 = 35;
/// Tamanho da pedra.
pub const ROUND: f32 = 12.0;
/// Rolando.
const ROLL: f32 = 115.0;
/// Até quanto ela sobe sem bater.
const BUMP: i32 = 4;
/// Uma hora ela quebra.
const LIFE: u64 = 14_000;
/// O teto em que ela espera, contando do pé do ídolo.
const LOFT: f32 = 39.0;

/// Como acabou um passo da pedra.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Rolled {
    On,
    /// Caiu em algum lugar.
    Thud,
    Crash,
    Sunk,
}

/// Um passo da pedra. O (x, y) dela é onde ela encosta no chão.
fn tumble(world: &World, s: &mut Shell, dir: f32) -> Rolled {
    super::toil(4);
    s.age += STEP_MS;
    if s.age < TREMBLE {
        return Rolled::On;
    }
    // (degrau de tábua ela atravessa)
    let firm = |x: f32, y: i32| world.land.at(x as i32, y) && world.land.at(x as i32, y + 5);
    let wall = |x: f32, y: i32| (BUMP + 2..2 * ROUND as i32 - 3).step_by(3).any(|k| (3..=ROUND as i32).step_by(3).all(|d| firm(x + dir * d as f32, y - k - 5)));
    if !firm(s.x, s.y as i32) {
        s.vy = (s.vy + world.gravity * DT).min(360.0);
        let mut left = s.vy * DT;
        while left > 0.0 && !firm(s.x, s.y as i32) {
            s.y += left.min(1.0);
            left -= 1.0;
        }
        // no ar ela só vai para a frente se couber
        let x = s.x + dir * ROLL * 0.4 * DT;
        if s.vx != 0.0 && !wall(x, s.y as i32) {
            s.x = x;
        }
        if firm(s.x, s.y as i32) {
            s.y = s.y.floor();
            let hard = s.vy > 90.0;
            (s.vx, s.vy, s.grounded) = (dir * ROLL, 0.0, true);
            return if hard { Rolled::Thud } else { Rolled::On };
        }
    } else {
        let x = s.x + dir * ROLL * DT;
        let Some(up) = (0..=BUMP).find(|&up| !firm(x, s.y as i32 - up - 1)) else { return Rolled::Crash };
        if wall(x, s.y as i32) {
            return Rolled::Crash;
        }
        (s.x, s.y) = (x, s.y - up as f32);
        // descida suave: não desgruda do chão
        if let Some(down) = (0..=BUMP).find(|&k| firm(s.x, s.y as i32 + k)) {
            s.y += down as f32;
        }
    }
    if s.y > world.sea + ROUND || world.outside(s.x, s.y) {
        Rolled::Sunk
    } else if s.age > LIFE {
        Rolled::Crash
    } else {
        Rolled::On
    }
}

impl War {
    /// O ídolo já foi: tochas vermelhas, olhos acesos. (Sai só do que os dois PCs já sabem.)
    pub fn awake(&self) -> bool {
        self.map == Map::Jungle && self.world.land.spot(Spot::Idol).is_some() && !self.props.iter().any(|p| p.thing == Thing::Idol)
    }

    /// Para que lado a pedra rola: o do alçapão.
    pub fn slope(&self) -> f32 {
        let at = |s| self.world.land.spot(s).map_or(0, |(x, _)| x);
        if at(Spot::Hatch) < at(Spot::Idol) { -1.0 } else { 1.0 }
    }

    pub fn boulder(&self) -> Option<&Shell> {
        self.shells.iter().find(|s| s.weapon == Weapon::Boulder)
    }

    /// Onde a pedra espera, presa no teto.
    pub fn loft(&self) -> Option<(f32, f32)> {
        self.world.land.spot(Spot::Idol).map(|(x, y)| (x as f32, y as f32 - LOFT))
    }

    /// Alguém encostou no ídolo: é dele, e o templo acorda.
    pub(super) fn grab(&mut self, (x, y): (f32, f32)) -> bool {
        let near = |f: &Fighter| f.alive && f.hp > 0 && !f.swallowed() && (f.x - x).abs() <= 11.0 && (-8.0..=24.0).contains(&(y - f.y));
        let Some(who) = self.fighters.iter().position(near) else { return false };
        self.boost(who, Boost::Double);
        self.effect(Fx::Idol, self.fighters[who].x, self.fighters[who].y - 14.0);
        if let Some((x, y)) = self.loft() {
            self.shells.push(Shell { y, fuse: LIFE, ..Shell::new(Weapon::Boulder, x, who) });
        }
        true
    }

    /// Um passo da pedra `i`. `false`: quebrou.
    pub(super) fn tumble(&mut self, i: usize) -> bool {
        let dir = self.slope();
        let end = tumble(&self.world, &mut self.shells[i], dir);
        let s = self.shells[i].clone();
        let (x, y) = (s.x, s.y - ROUND);
        match end {
            Rolled::On => {}
            Rolled::Thud => {
                [-9.0, 0.0, 9.0].into_iter().for_each(|d| self.effect(Fx::Dust, s.x + d, s.y));
            }
            Rolled::Crash => {
                self.shells.remove(i);
                self.explode(x + dir * 6.0, y, 13.0, 0.0);
                return false;
            }
            Rolled::Sunk => {
                self.shells.remove(i);
                self.effect(Fx::Splash, s.x, self.world.sea);
                return false;
            }
        }
        if s.age < TREMBLE {
            return true;
        }
        for k in 0..self.fighters.len() {
            let f = &mut self.fighters[k];
            let (cx, cy) = f.center();
            // uma vez só cada um
            if !f.alive || f.swallowed() || self.shells[i].hits >> k & 1 == 1 || (cx - x).hypot(cy - y) > ROUND + 5.0 {
                continue;
            }
            self.shells[i].hits |= 1 << k;
            (f.vx, f.vy, f.grounded, f.walking, f.flip_at) = (dir * 120.0, -150.0, false, false, None);
            self.hurt(k, HIT);
        }
        while let Some(k) = self.crates.iter().position(|k| (k.x - x).hypot(k.y - 4.0 - y) < ROUND + 4.0) {
            let k = self.crates.remove(k);
            self.effect(Fx::Puff, k.x, k.y - 5.0);
        }
        // mina e barril explodem embaixo dela
        while let Some(k) = self.props.iter().position(|p| matches!(p.thing, Thing::Barrel | Thing::Mine) && (p.x - x).hypot(p.y - 4.0 - y) < ROUND + 4.0) {
            let p = self.props.remove(k);
            let (r, dmg) = p.thing.blast();
            self.explode(p.x, p.y - 3.0, r, dmg);
        }
        true
    }

    /// Por onde a pedra ainda vai passar.
    pub(super) fn roll_path(&self) -> Vec<(f32, f32)> {
        let Some(mut s) = self.boulder().cloned() else { return Vec::new() };
        let dir = self.slope();
        let mut path = Vec::new();
        while matches!(tumble(&self.world, &mut s, dir), Rolled::On | Rolled::Thud) {
            if path.last().is_none_or(|&(x, y): &(f32, f32)| (s.x - x).hypot(s.y - ROUND - y) > 4.0) {
                path.push((s.x, s.y - ROUND));
            }
        }
        path
    }
}

/// Alguém com os pés em (x, y) está no caminho dela?
pub(super) fn crushed(path: &[(f32, f32)], x: f32, y: f32) -> bool {
    path.iter().any(|p| (p.0 - x).hypot(p.1 - (y - 5.0)) < ROUND + 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::war::{Input, Phase};

    /// O Clawd `active` em cima do altar, pegando o ídolo, sem mais nada no caminho.
    fn thief(seed: u64) -> War {
        let mut war = War::new(Map::Jungle, seed);
        war.props.retain(|p| p.thing == Thing::Idol);
        war.crates.clear();
        let (x, y) = war.world.land.spot(Spot::Idol).unwrap();
        for (k, f) in war.fighters.iter_mut().enumerate() {
            // o resto lá em cima da árvore, fora disso
            (f.x, f.y, f.gulp) = (980.0 + 8.0 * k as f32, 60.0, None);
        }
        let me = war.active;
        (war.fighters[me].x, war.fighters[me].y) = (x as f32, y as f32);
        war
    }

    #[test]
    fn the_idol_is_there_once_and_nobody_starts_next_to_it() {
        std::thread::scope(|all| {
            for part in 0..4 {
                all.spawn(move || {
                    for seed in (0..24).filter(|n| n % 4 == part) {
                        let war = War::new(Map::Jungle, seed);
                        let idols: Vec<_> = war.props.iter().filter(|p| p.thing == Thing::Idol).collect();
                        assert_eq!(idols.len(), 1, "semente {seed}");
                        assert!(!war.awake() && war.world.support(idols[0].x, idols[0].y), "semente {seed}");
                        let close = |x: f32, y: f32| (x - idols[0].x).hypot(y - idols[0].y) < 60.0;
                        assert!(!war.fighters.iter().any(|f| close(f.x, f.y)), "semente {seed}");
                        assert!(!war.props.iter().any(|p| p.thing != Thing::Idol && close(p.x, p.y)), "semente {seed}");
                    }
                });
            }
        });
    }

    /// Pega, ganha o dobro, e a pedra desce a pirâmide toda, espelhada ou não.
    #[test]
    fn the_stone_rolls_down_to_the_basement_on_every_seed() {
        std::thread::scope(|all| {
            for part in 0..4 {
                all.spawn(move || {
                    for seed in (0..24).filter(|n| n % 4 == part) {
                        let mut war = thief(seed);
                        let (me, (ix, iy)) = (war.active, war.world.land.spot(Spot::Idol).unwrap());
                        war.step(Input::default());
                        assert!(war.fighters[me].double && war.awake() && war.boulder().is_some(), "semente {seed}");
                        // foge por onde for
                        (war.fighters[me].x, war.fighters[me].y) = (1040.0, 60.0);
                        let (mut deep, mut far, mut ms) = (0.0f32, 0.0f32, 0);
                        while let Some(s) = war.boulder().cloned() {
                            (deep, far) = (deep.max(s.y - iy as f32), far.max((s.x - ix as f32) * war.slope()));
                            war.step(Input::default());
                            ms += STEP_MS;
                            assert!(ms < 20_000, "semente {seed}");
                        }
                        assert!(deep > 90.0 && far > 330.0, "semente {seed}: desceu {deep}, andou {far}, em {ms} ms");
                    }
                });
            }
        });
    }

    #[test]
    fn whoever_stays_is_hit_once_and_the_turn_is_over() {
        for seed in [1, 7] {
            let mut war = thief(seed);
            let me = war.active;
            war.step(Input::default());
            let hp = war.fighters[me].hp;
            while war.now < war.turn_at + TREMBLE {
                war.step(Input::default());
            }
            assert_eq!(war.fighters[me].hp, hp, "dá tempo de fugir");
            while war.boulder().is_some() {
                war.step(Input::default());
            }
            assert_eq!(war.fighters[me].hp, hp - HIT, "semente {seed}");
            assert!(!matches!(war.phase, Phase::Turn { .. }), "semente {seed}");
        }
    }

    /// O caminho que o computador imagina é o que ela faz.
    #[test]
    fn the_path_it_guesses_is_the_path_it_takes() {
        let mut war = thief(5);
        war.step(Input::default());
        let me = war.active;
        (war.fighters[me].x, war.fighters[me].y) = (1040.0, 60.0);
        let path = war.roll_path();
        assert!(path.len() > 60);
        while let Some(s) = war.boulder().cloned() {
            assert!(s.age < TREMBLE || path.iter().any(|p| (p.0 - s.x).hypot(p.1 - (s.y - ROUND)) < 8.0));
            war.step(Input::default());
        }
    }

    /// O computador vai buscar, e depois sai da frente.
    #[test]
    fn the_robot_steals_it_and_gets_away() {
        use crate::war::{Bot, Level};
        let mut safe = 0;
        for seed in 0..6 {
            let mut war = thief(seed);
            let me = war.active;
            war.fighters[me].x += war.slope() * 60.0;
            war.fighters[me].y += 14.0;
            let mut bot = Bot::new(Level::Normal, seed);
            while war.turn == 1 && (!war.awake() || war.boulder().is_some()) {
                let input = bot.input(&war);
                war.step(input);
            }
            assert!(war.awake(), "semente {seed}");
            safe += i32::from(war.fighters[me].hp == war.rules.hp());
        }
        assert!(safe >= 5, "{safe} de 6");
    }

    /// O outro PC vê o ídolo, a pedra e o templo acordado.
    #[test]
    fn the_guest_sees_the_temple_wake_up() {
        let (mut host, mut guest) = (thief(3), War::new(Map::Jungle, 3));
        let tell = |host: &War, guest: &mut War| {
            let state = crate::warnet::state_json(host, guest.holes.len()).to_string();
            crate::warnet::apply(guest, &serde_json::from_str(&state).unwrap()).unwrap();
        };
        tell(&host, &mut guest);
        assert!(!guest.awake());
        host.step(Input::default());
        tell(&host, &mut guest);
        assert!(guest.awake() && guest.boulder().is_some() && guest.effects.iter().any(|e| e.fx == Fx::Idol));
    }
}
