//! O trem fantasma do Parque. O palhaço do fundo conta as vezes; no zero, o trem sai do túnel, corre a
//! montanha-russa inteira e atropela quem estiver no trilho. (Trilho quebrado não segura fantasma.)

use super::{Crate, Fx, Phase, Shell, Thing, War, Weapon, HALF, STEP_MS, TALL};
use crate::warmap::{Car, Map};

/// De quantas em quantas vezes ele passa.
const EVERY: u32 = 5;
/// Quanto tira de quem está no trilho.
const HIT: i32 = 25;
/// Força com que ele joga quem pega: para a frente e para cima.
const TOSS: (f32, f32) = (150.0, 165.0);
/// Vagões, contando a locomotiva, e a distância de um ao outro, em pontos do trilho.
const CARS: i32 = 5;
const LINK: i32 = 12;
/// Com quantas vezes faltando cai a isca.
const BAIT: u32 = 3;
/// Do meio do vagão até a ponta, e a altura dele.
const LONG: f32 = 12.0;
const HIGH: f32 = 17.0;

impl War {
    /// Em quantas vezes o trem passa: 1 é no fim desta. (Sai só do que os dois PCs já sabem.)
    pub fn train_in(&self) -> Option<u32> {
        (self.map == Map::Park && !self.world.land.rail.dots.is_empty()).then(|| EVERY - (self.turn.max(1) - 1) % EVERY)
    }

    /// O trem que está passando.
    pub fn train(&self) -> Option<&Shell> {
        self.shells.iter().find(|s| s.weapon == Weapon::Train)
    }

    /// Os vagões dele, com a locomotiva na frente.
    pub fn cars(&self, train: &Shell) -> Vec<Car> {
        let rail = &self.world.land.rail;
        let head = rail.at(train.age) as i32;
        (0..CARS).filter_map(|n| Some(Car { n, ..rail.car(head - n * LINK)? })).collect()
    }

    /// Faltando três vezes, o palhaço deixa um presente bem no alto do trilho. Quem vai buscar?
    pub(super) fn bait(&mut self) {
        if self.train_in() != Some(BAIT) {
            return;
        }
        let rail = &self.world.land.rail;
        let sunk = self.world.sea - 200.0;
        // (em cima do looping não: ali ele passa por dentro, de cabeça para baixo)
        let flat = |c: &Car| c.uy < -0.93 && c.y < sunk && self.world.land.at(c.x as i32, c.y as i32 + 1);
        let tops: Vec<(i32, i32)> = (0..rail.dots.len()).filter(|&i| rail.car(i as i32).as_ref().is_some_and(flat)).map(|i| rail.dots[i]).collect();
        if tops.is_empty() {
            return;
        }
        let (x, y) = tops[((self.rng.next() * tops.len() as f32) as usize).min(tops.len() - 1)];
        let loot = self.loot();
        self.crates.push(Crate { x: x as f32, y: (y - 60) as f32, loot, grounded: false });
    }

    pub(super) fn depart(&mut self) -> bool {
        let rail = &self.world.land.rail;
        let (Some(&(x, y)), Some(last)) = (rail.dots.first(), rail.ms.last()) else { return false };
        // some quando o último vagão entra no túnel
        let fuse = u64::from(*last) + 350;
        self.shells.push(Shell { y: y as f32, fuse, ..Shell::new(Weapon::Train, x as f32, self.active) });
        true
    }

    /// Um passo do trem `i`. `false`: foi embora.
    pub(super) fn chug(&mut self, i: usize) -> bool {
        self.shells[i].age += STEP_MS;
        let train = self.shells[i].clone();
        if train.age >= train.fuse {
            return false;
        }
        let cars = self.cars(&train);
        if let Some(head) = cars.first() {
            let s = &mut self.shells[i];
            (s.x, s.y, s.vx, s.vy) = (head.x, head.y, head.dx * 100.0, head.dy * 100.0);
        }
        for car in cars {
            let on = |x: f32, y: f32, room: f32| {
                let (x, y) = (x - car.x, y - car.y);
                (x * car.dx + y * car.dy).abs() <= LONG + room && (-room..=HIGH + room).contains(&(x * car.ux + y * car.uy))
            };
            for k in 0..self.fighters.len() {
                let f = &self.fighters[k];
                let (cx, cy) = f.center();
                // uma vez só cada um
                if !f.alive || self.shells[i].hits >> k & 1 == 1 || !on(cx, cy, (HALF as f32 + TALL as f32) / 4.0) {
                    continue;
                }
                self.shells[i].hits |= 1 << k;
                let f = &mut self.fighters[k];
                (f.vx, f.vy) = (car.dx * TOSS.0, car.dy * 50.0 - TOSS.1);
                (f.grounded, f.walking) = (false, false);
                self.hurt(k, HIT);
            }
            // presente que ninguém buscou, ele leva
            while let Some(k) = self.crates.iter().position(|k| on(k.x, k.y - 4.0, 2.0)) {
                let k = self.crates.remove(k);
                self.effect(Fx::Puff, k.x, k.y - 5.0);
            }
            // barril e mina no caminho vão junto
            while let Some(p) = self.props.iter().position(|p| matches!(p.thing, Thing::Barrel | Thing::Mine) && on(p.x, p.y - 4.0, 2.0)) {
                let p = self.props.remove(p);
                let (r, dmg) = p.thing.blast();
                self.explode(p.x, p.y - 3.0, r, dmg);
            }
        }
        true
    }

    /// Este lugar fica no caminho do trem que sai no fim desta vez?
    pub fn on_the_line(&self, x: f32, y: f32) -> bool {
        if self.train_in() != Some(1) || !matches!(self.phase, Phase::Turn { .. }) {
            return false;
        }
        let rail = &self.world.land.rail;
        rail.dots.iter().enumerate().any(|(i, &(rx, ry))| {
            let (dx, dy) = (x - rx as f32, y - ry as f32);
            // do lado do trilho em que ele anda
            dx.abs() < 24.0 && dy.abs() < 24.0 && rail.car(i as i32).is_some_and(|c| (dx * c.dx + dy * c.dy).abs() < 14.0 && (-6.0..20.0).contains(&(dx * c.ux + dy * c.uy)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::war::Input;

    /// Passa a vez até o trem sair; devolve quantas vezes ele saiu até o turno `turn`.
    fn skip_to(war: &mut War, turn: u32) -> usize {
        let (mut left, mut on) = (0, false);
        while war.turn < turn && war.finished().is_none() {
            war.step(Input { skip: matches!(war.phase, Phase::Turn { .. }), ..Default::default() });
            let now = war.train().is_some();
            left += usize::from(now && !on);
            on = now;
        }
        left
    }

    #[test]
    fn the_clown_counts_down_and_the_train_comes_every_five_turns() {
        let mut war = War::new(Map::Park, 4);
        assert_eq!(War::new(Map::Moon, 4).train_in(), None);
        for turn in 1..=11 {
            assert_eq!(war.train_in(), Some([1, 5, 4, 3, 2][turn as usize % 5]));
            assert_eq!(war.warning().is_some(), turn % 5 == 0);
            assert_eq!(skip_to(&mut war, turn + 1), usize::from(turn % 5 == 0), "{turn}");
        }
    }

    /// O presente cai no trilho com três vezes de antecedência; se ninguém pega, o trem leva.
    #[test]
    fn the_bait_waits_on_the_track_until_the_train_takes_it() {
        for seed in 0..8 {
            let mut war = War::new(Map::Park, seed);
            skip_to(&mut war, 3);
            // (é a última que caiu; o paraquedas leva uns segundos)
            let x = war.crates.last().unwrap().x;
            (0..400).for_each(|_| war.step(Input::default()));
            let bait = |w: &War| w.crates.iter().find(|c| c.x == x).map(|c| (c.y, c.grounded));
            let (y, down) = bait(&war).unwrap();
            assert!(down && war.world.land.rail.dots.iter().any(|d| (d.0 as f32 - x).abs() < 3.0 && (d.1 as f32 - y).abs() < 6.0), "semente {seed}: {x},{y}");
            skip_to(&mut war, 6);
            assert_eq!(bait(&war), None, "semente {seed}");
        }
    }

    /// Quem está no trilho leva uma vez só e voa; quem está embaixo dele, ou dentro da terra, não.
    #[test]
    fn it_runs_over_whoever_is_on_the_track() {
        for seed in 0..4 {
            let mut war = War::new(Map::Park, seed);
            war.props.clear();
            war.crates.clear();
            while war.turn < 5 {
                war.step(Input { skip: matches!(war.phase, Phase::Turn { .. }), ..Default::default() });
            }
            // o alto da primeira subida
            let (x, y) = *war.world.land.rail.dots.iter().min_by_key(|d| d.1).unwrap();
            let hp: Vec<i32> = war.fighters.iter().map(|f| f.hp).collect();
            (war.fighters[0].x, war.fighters[0].y) = (x as f32, y as f32);
            (war.fighters[1].x, war.fighters[1].y) = (x as f32, y as f32 + 40.0);
            assert!(war.on_the_line(x as f32, y as f32) && !war.on_the_line(x as f32, y as f32 + 40.0));
            let (mut high, mut after, mut hits) = (f32::MAX, None, 0);
            while war.turn < 6 {
                war.step(Input { skip: matches!(war.phase, Phase::Turn { .. }), ..Default::default() });
                hits = war.train().map_or(hits, |t| t.hits);
                if war.train().is_some_and(|t| t.hits & 1 == 1) {
                    high = high.min(war.fighters[0].y);
                    after.get_or_insert(war.fighters[0].hp);
                }
            }
            // (depois ainda tem o tombo)
            assert_eq!(after, Some(hp[0] - HIT), "semente {seed}");
            assert_eq!(hits & 3, 1, "semente {seed}");
            assert!(high < y as f32 - 25.0, "voou: {high} de {y}");
        }
    }

    /// O caminho começa e acaba embaixo da terra, não tem salto e é rápido, em qualquer sorteio.
    #[test]
    fn the_track_is_whole_on_every_seed() {
        std::thread::scope(|s| {
            for part in 0..4 {
                s.spawn(move || {
                    for seed in (0..24).filter(|n| n % 4 == part) {
                        let land = crate::warmap::sketch(Map::Park, seed);
                        let rail = &land.rail;
                        assert_eq!(rail.dots.len(), rail.ms.len());
                        for (a, b) in rail.dots.iter().zip(&rail.dots[1..]) {
                            assert!((a.0 - b.0).abs() <= 3 && (a.1 - b.1).abs() <= 3, "semente {seed}: {a:?} {b:?}");
                        }
                        assert!(rail.ms.windows(2).all(|m| m[0] <= m[1]));
                        let long = *rail.ms.last().unwrap();
                        assert!((4000..9000).contains(&long), "semente {seed}: {long} ms");
                        for (x, y) in [rail.dots[0], *rail.dots.last().unwrap()] {
                            assert!((20..80).any(|k| land.at(x, y - k)) || (0..90).any(|k| land.at(x + 20, y - k) || land.at(x - 20, y - k)), "semente {seed}: {x},{y}");
                            assert!(y < land.h - 60, "semente {seed}: na água");
                        }
                        // o trilho está lá, de ponta a ponta
                        let on = rail.dots.iter().filter(|d| matches!(land.mat(d.0, d.1 + 1), crate::warmap::RAIL | crate::warmap::TRACK)).count();
                        assert!(on * 10 > rail.dots.len() * 9, "semente {seed}: {on} de {}", rail.dots.len());
                    }
                });
            }
        });
    }

    /// O outro PC vê o mesmo trem, no mesmo lugar.
    #[test]
    fn the_guest_sees_the_same_train() {
        let (mut host, mut guest) = (War::new(Map::Park, 9), War::new(Map::Park, 9));
        let mut seen = 0;
        while host.turn < 6 {
            host.step(Input { skip: matches!(host.phase, Phase::Turn { .. }), ..Default::default() });
            let state = crate::warnet::state_json(&host, guest.holes.len()).to_string();
            crate::warnet::apply(&mut guest, &serde_json::from_str(&state).unwrap()).unwrap();
            assert_eq!(host.train_in(), guest.train_in());
            let cars = |w: &War| w.train().map(|t| w.cars(t).iter().map(|c| (c.x as i32, c.y as i32)).collect::<Vec<_>>());
            assert_eq!(cars(&host), cars(&guest));
            seen += usize::from(guest.train().is_some());
        }
        assert!(seen > 100);
    }
}
