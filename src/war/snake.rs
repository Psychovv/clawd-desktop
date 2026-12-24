//! A cobra gigante da Selva. Ela corre pelas grutas, de ilha em ilha, engole quem encontra e cospe
//! todo mundo na próxima margem. (Terra não segura cobra: ela cava.)

use super::{Fighter, Fx, Shell, Thing, War, DT, STEP_MS};
use crate::warmap::{Car, Spot};

/// Quanto tira de quem ela engoliu.
const HIT: i32 = 30;
/// Tamanho dela, em pixels, e até onde a boca alcança.
pub const LONG: i32 = 260;
const BITE: f32 = 16.0;
/// Do meio da cabeça até o meio da boca.
const MOUTH: f32 = 16.0;
/// Onde vai o primeiro engolido, contando da cabeça, e a distância até o seguinte.
const BELLY: i32 = 46;
const NEXT: i32 = 26;
/// Quanto quem foi cuspido passa por cima do lugar em que vai cair.
const ARC: f32 = 40.0;

/// O que a cobra fez com um Clawd.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gulp {
    /// Está na barriga dela.
    Belly,
    /// Voando, cuspido: não bate em nada até chegar nesta altura.
    Spat(f32),
}

impl Fighter {
    /// Dentro da cobra não se vê nem se acerta ninguém.
    pub fn swallowed(&self) -> bool {
        self.gulp == Some(Gulp::Belly)
    }

    /// Um passo de quem está com a cobra. `false`: cai como todo mundo.
    pub(super) fn carried(&mut self, gravity: f32) -> bool {
        match self.gulp {
            None => return false,
            Some(Gulp::Belly) => {}
            Some(Gulp::Spat(low)) => {
                self.vy += gravity * DT;
                (self.x, self.y) = (self.x + self.vx * DT, self.y + self.vy * DT);
                if self.vy > 0.0 && self.y >= low - 12.0 {
                    self.gulp = None;
                }
            }
        }
        true
    }
}

impl War {
    /// Um pedaço da cobra: `back` pixels para trás da cabeça.
    pub fn coil(&self, snake: &Shell, back: i32) -> Option<Car> {
        let rail = &self.world.land.rail;
        let past = rail.ms.last().map_or(0, |ms| snake.age.saturating_sub(u64::from(*ms)));
        // (a cabeça já saiu do mapa e o resto ainda vem vindo)
        rail.car(rail.at(snake.age) as i32 + (past as f32 * 0.165) as i32 - back / 2)
    }

    /// Quantos pixels para trás da cabeça vai o engolido número `n`.
    pub fn belly(&self, n: usize) -> i32 {
        (BELLY + n as i32 * NEXT).min(LONG - 30)
    }

    /// Onde ela cospe: em que ponto do caminho, e para qual margem.
    fn shores(&self) -> Vec<(usize, (i32, i32))> {
        let land = &self.world.land;
        let nests = land.spots.iter().filter(|s| s.0 == Spot::Nest);
        nests
            .filter_map(|&(_, x, y)| {
                // no aberto, com a cabeça fora da água
                let open = land.rail.dots.iter().enumerate().filter(|(_, d)| (0..land.w).contains(&d.0) && land.mat(d.0, d.1) == 0);
                let at = open.min_by_key(|(_, d)| (d.0 - x).abs() + if d.1 > land.h - 60 { 40 } else { 0 })?.0;
                Some((at, (x, y)))
            })
            .collect()
    }

    /// Lugar seco para cair perto de (x, y).
    fn dry(&self, (x, y): (i32, i32)) -> (f32, f32) {
        let near = (0..30).flat_map(|k| [x + k * 3, x - k * 3]);
        let on = |x: i32| self.standing(x as f32).into_iter().filter(|h| *h < self.world.sea - 8.0 && (h - y as f32).abs() < 90.0).min_by_key(|h| (h - y as f32).abs() as i32).map(|h| (x as f32, h));
        near.filter(|x| (8..self.world.land.w - 8).contains(x)).find_map(on).unwrap_or((x as f32, y as f32))
    }

    pub(super) fn spit(&mut self, from: (f32, f32), shore: (i32, i32), hit: i32) {
        let (x, y) = self.dry(shore);
        let g = self.world.gravity;
        for k in 0..self.fighters.len() {
            if !self.fighters[k].swallowed() {
                continue;
            }
            let f = &mut self.fighters[k];
            // uma parábola que acaba bem ali
            let top = from.1.min(y) - ARC;
            let (up, down) = ((2.0 * (from.1 - top) / g).sqrt(), (2.0 * (y - top) / g).sqrt());
            // (cada um cai num canto)
            let x = x + (k % 5) as f32 * 6.0 - 12.0;
            (f.x, f.y) = from;
            (f.vx, f.vy) = ((x - from.0) / (up + down), -up * g);
            f.gulp = Some(Gulp::Spat(y));
            self.effect(Fx::Splash, from.0, from.1);
            self.hurt(k, hit);
        }
    }

    /// Um passo da cobra `i`. `false`: foi embora.
    pub(super) fn slither(&mut self, i: usize) -> bool {
        let rail = &self.world.land.rail;
        let before = rail.at(self.shells[i].age);
        self.shells[i].age += STEP_MS;
        let snake = self.shells[i].clone();
        let (at, last) = (rail.at(snake.age), rail.dots.len());
        let full = self.fighters.iter().any(Fighter::swallowed);
        if snake.age >= snake.fuse {
            // não leva ninguém embora
            if let Some((_, shore)) = self.shores().into_iter().max_by_key(|s| s.0).filter(|_| full) {
                self.spit((shore.0 as f32, shore.1 as f32 + 30.0), shore, HIT);
            }
            return false;
        }
        let shore = if full { self.shores().into_iter().find(|s| (before..at).contains(&s.0)) } else { None };
        if let Some(head) = self.coil(&snake, 0) {
            let s = &mut self.shells[i];
            (s.x, s.y, s.vx, s.vy) = (head.x, head.y, head.dx * 100.0, head.dy * 100.0);
            self.bite(i, (head.x + head.dx * MOUTH, head.y + head.dy * MOUTH));
            if let Some((_, shore)) = shore {
                self.spit((head.x + head.dx * MOUTH, head.y + head.dy * MOUTH), shore, HIT);
            }
        }
        // quem está dentro vai junto
        let inside: Vec<usize> = (0..self.fighters.len()).filter(|k| self.fighters[*k].swallowed()).collect();
        for (n, k) in inside.into_iter().enumerate() {
            if let Some(c) = self.coil(&snake, self.belly(n)).or_else(|| self.world.land.rail.car(if at >= last { last as i32 - 1 } else { 0 })) {
                (self.fighters[k].x, self.fighters[k].y) = (c.x, c.y + 4.0);
            }
        }
        true
    }

    /// Tudo o que está na frente da boca vai para dentro.
    fn bite(&mut self, i: usize, (x, y): (f32, f32)) {
        let near = |px: f32, py: f32| (px - x).hypot(py - y) < BITE;
        for k in 0..self.fighters.len() {
            let f = &mut self.fighters[k];
            let (cx, cy) = f.center();
            // uma vez só cada um
            if !f.alive || self.shells[i].hits >> k & 1 == 1 || !near(cx, cy) {
                continue;
            }
            self.shells[i].hits |= 1 << k;
            (f.vx, f.vy, f.grounded, f.walking, f.flip_at) = (0.0, 0.0, false, false, None);
            f.gulp = Some(Gulp::Belly);
            self.effect(Fx::Puff, cx, cy);
        }
        while let Some(k) = self.crates.iter().position(|k| near(k.x, k.y - 4.0)) {
            let k = self.crates.remove(k);
            self.effect(Fx::Puff, k.x, k.y - 5.0);
        }
        // mina e barril ela engole sem mastigar
        while let Some(p) = self.props.iter().position(|p| matches!(p.thing, Thing::Barrel | Thing::Mine) && near(p.x, p.y - 4.0)) {
            let p = self.props.remove(p);
            self.effect(Fx::Puff, p.x, p.y - 5.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::war::{Input, Phase};
    use crate::warmap::Map;

    /// A vez em que ela passa, com `who` esperando na gruta, nos pontos `at` (em centésimos do caminho).
    fn waiting(seed: u64, at: &[usize]) -> War {
        let mut war = War::new(Map::Jungle, seed);
        war.props.clear();
        while war.turn < 5 {
            war.step(Input { skip: matches!(war.phase, Phase::Turn { .. }), ..Default::default() });
        }
        war.crates.clear();
        let dots = war.world.land.rail.dots.clone();
        for (k, at) in at.iter().enumerate() {
            let (x, y) = dots[dots.len() * at / 100];
            let floor = war.standing(x as f32).into_iter().find(|h| (y as f32..y as f32 + 26.0).contains(h)).unwrap_or_else(|| panic!("semente {seed}: sem chão em {x},{y}"));
            let f = &mut war.fighters[k];
            (f.x, f.y, f.grounded) = (x as f32, floor, true);
            assert!(war.on_the_line(x as f32, floor), "semente {seed}");
        }
        war
    }

    /// Engole quem está no caminho, em qualquer ilha, e cospe todo mundo vivo numa margem seca.
    #[test]
    fn she_swallows_whoever_is_in_the_caves_and_spits_them_ashore() {
        std::thread::scope(|all| {
            for part in 0..4 {
                all.spawn(move || {
                    for seed in (0..16).filter(|n| n % 4 == part) {
                        let mut war = waiting(seed, &[14, 45, 80]);
                        let hp: Vec<i32> = war.fighters.iter().map(|f| f.hp).collect();
                        let was: Vec<f32> = war.fighters.iter().map(|f| f.x).collect();
                        let mut eaten = [false; 3];
                        while war.turn < 6 && war.finished().is_none() {
                            war.step(Input { skip: matches!(war.phase, Phase::Turn { .. }), ..Default::default() });
                            (0..3).for_each(|k| eaten[k] |= war.fighters[k].swallowed());
                        }
                        assert_eq!(eaten, [true; 3], "semente {seed}");
                        for k in 0..3 {
                            let f = &war.fighters[k];
                            assert!(f.alive && f.grounded && f.gulp.is_none(), "semente {seed}: {f:?}");
                            assert_eq!(f.hp, hp[k] - HIT, "semente {seed}: {f:?}");
                            assert!((f.x - was[k]).abs() > 60.0 && f.y < war.world.sea - 40.0, "semente {seed}: caiu em {},{}", f.x, f.y);
                        }
                        // quem ficou lá em cima nem viu
                        assert!((3..6).all(|k| war.fighters[k].hp == hp[k]) || (3..6).any(|k| war.fighters[k].y > 440.0), "semente {seed}");
                    }
                });
            }
        });
    }

    /// O computador, na vez em que ela vem, sai da gruta.
    #[test]
    fn the_robot_leaves_the_caves_in_time() {
        use crate::war::{Bot, Level};
        let mut safe = 0;
        for (seed, at) in [(0, 45), (1, 45), (2, 80), (3, 14), (4, 80), (5, 14), (6, 45), (7, 80)] {
            let mut war = waiting(seed, &[at]);
            war.crates.clear();
            // é a vez dele
            (war.fighters[0].x, war.fighters[war.active].x) = (war.fighters[war.active].x, war.fighters[0].x);
            (war.fighters[0].y, war.fighters[war.active].y) = (war.fighters[war.active].y, war.fighters[0].y);
            let me = war.active;
            let mut bot = Bot::new(Level::Normal, seed);
            let mut eaten = false;
            while war.turn == 5 && war.finished().is_none() {
                let input = bot.input(&war);
                war.step(input);
                eaten |= war.fighters[me].swallowed();
            }
            safe += i32::from(!eaten);
        }
        assert!(safe >= 5, "{safe} de 8");
    }

    /// Com a maré cobrindo as margens, ninguém fica preso na barriga.
    #[test]
    fn nobody_stays_inside_even_with_the_shores_under_water() {
        let mut war = waiting(2, &[45]);
        (war.world.sea, war.sea_goal) = (560.0, 560.0);
        war.depart();
        war.phase = Phase::Flying;
        war.fighters[0].gulp = Some(Gulp::Belly);
        (0..1200).for_each(|_| war.step(Input::default()));
        assert!(war.fighters.iter().all(|f| !f.swallowed()));
    }

    /// O outro PC vê a mesma cobra, com as mesmas pessoas dentro.
    #[test]
    fn the_guest_sees_who_is_inside() {
        let (mut host, mut guest) = (waiting(3, &[14, 45]), War::new(Map::Jungle, 3));
        let mut inside = 0;
        while host.turn < 6 {
            host.step(Input { skip: matches!(host.phase, Phase::Turn { .. }), ..Default::default() });
            let state = crate::warnet::state_json(&host, guest.holes.len()).to_string();
            crate::warnet::apply(&mut guest, &serde_json::from_str(&state).unwrap()).unwrap();
            assert!(host.fighters.iter().map(Fighter::swallowed).eq(guest.fighters.iter().map(Fighter::swallowed)));
            let head = |w: &War| w.visitor().and_then(|s| w.coil(s, 0)).map(|c| (c.x as i32, c.y as i32));
            assert_eq!(head(&host), head(&guest));
            inside += host.fighters.iter().filter(|f| f.swallowed()).count();
        }
        assert!(inside > 50);
    }

    /// O caminho dela liga as três grutas, sem salto, em qualquer sorteio.
    #[test]
    fn the_path_is_whole_on_every_seed() {
        for seed in 0..24 {
            let war = crate::warmap::sketch(Map::Jungle, seed);
            let rail = &war.rail;
            assert!(rail.dots.iter().zip(&rail.dots[1..]).all(|(a, b)| (a.0 - b.0).abs() <= 3 && (a.1 - b.1).abs() <= 3), "semente {seed}");
            let long = *rail.ms.last().unwrap();
            assert!((6000..11_000).contains(&long), "semente {seed}: {long} ms");
            let cave = rail.dots.iter().filter(|d| (0..war.w).contains(&d.0) && !war.at(d.0, d.1)).count();
            assert!(cave * 10 > rail.dots.len() * 7, "semente {seed}: {cave} de {}", rail.dots.len());
        }
    }
}
