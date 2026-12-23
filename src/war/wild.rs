//! O que cada mapa apronta: o vulcão entra em erupção, a neve desce em avalanche, a caverna solta
//! estalactites, o foguete decola, a impressora cospe papel, o cacto espeta e o barco sobe com a maré.

use super::moves::Gait;
use super::{Fighter, Fx, Phase, Prop, Shell, Thing, War, Weapon, DT, HALF, HEADROOM, TALL};
use crate::warmap::{Map, Spot, SHEET_W, THORN};
use crate::warpath::Paths;

/// De quantas em quantas vezes o vulcão acorda e a impressora trabalha.
const ERUPTION: u32 = 5;
const PRINT: u32 = 3;
/// E uma janela trava e fecha.
const CRASH: u32 = 4;
const EMBERS: i32 = 7;
const SNOWBALLS: i32 = 5;
/// Estalactite: até onde uma explosão balança, quanto tira de quem está embaixo e o tamanho dela.
const SHAKE: f32 = 80.0;
const SPIKE_HIT: i32 = 25;
const SPIKE_LONG: f32 = 13.0;
/// Cacto: quanto tira.
const PRICK: i32 = 8;
/// Foguete: quanto tempo sobe antes de cair (ms) e a força do motor.
pub(super) const ROCKET_MS: u64 = 1300;
const ROCKET_PUSH: f32 = 520.0;
const ROCKET_TOP: f32 = 170.0;
/// Quanto a folha de papel leva para chegar (ms).
const PAPER_MS: u64 = 1500;
/// Até onde do meio do respiro (ou da boca) ainda vale, e a velocidade com que ele joga.
const PAD: (f32, f32) = (9.0, 8.0);
const GUSH: (f32, f32) = (66.0, 300.0);
/// Códigos de `War::dig` que não são buracos.
pub(super) const WALL: f32 = -1.0;
pub(super) const SHEET: f32 = -2.0;
pub(super) const FLOAT: f32 = -3.0;
pub const UNDO: f32 = -4.0;
pub const CLOSE: f32 = -5.0;

/// O motor do foguete neste passo: a velocidade de subida que ele fica tendo.
pub(super) fn thrust(vy: f32) -> f32 {
    (vy - ROCKET_PUSH * DT).max(-ROCKET_TOP)
}

/// As surpresas já feitas.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Wild {
    /// Último turno em que o mapa aprontou e em que teve avalanche.
    pub(super) done: u32,
    slid: u32,
    /// Linha da água em que o barco boia agora.
    boat: i32,
}

impl Map {
    /// O que tem de diferente neste mapa, para o começo do jogo.
    pub fn tip(self) -> &'static str {
        match self {
            Map::Isles => "o barco sobe com a maré",
            Map::Cave => "explosão perto do teto derruba as estalactites",
            Map::Snow => "explosão no alto do morro vira avalanche",
            Map::Desert => "os cactos espetam!",
            Map::Moon => "pule no portal: ele leva ao asteroide",
            Map::Cheese => "pule na ratoeira: ela joga você longe",
            Map::Office => "a impressora cospe papel que serve de degrau",
            Map::Volcano => "pule no vapor: ele joga lá em cima",
            Map::Desktop => "janela que não responde fecha sozinha!",
            Map::Park => "o palhaço está contando… no zero, o trem passa!",
            Map::Jungle => "a cobra vem pelas grutas… e quem tiver coragem que pegue o ídolo!",
        }
    }
}

impl War {
    /// Põe no mapa as estalactites, o foguete e o barco.
    pub(super) fn prepare(&mut self) {
        for (spot, x, y) in self.world.land.spots.clone() {
            let (thing, y) = match spot {
                Spot::Spike => (Thing::Spike, y as f32 + SPIKE_LONG),
                Spot::Rocket => (Thing::Rocket, y as f32),
                Spot::Idol => (Thing::Idol, y as f32),
                Spot::Boat => {
                    self.wild.boat = y;
                    continue;
                }
                Spot::Vent | Spot::Printer | Spot::Cactus | Spot::Spring | Spot::Portal | Spot::Hatch | Spot::Nest => continue,
            };
            self.props.push(Prop { thing, x: x as f32, y, vy: 0.0, fuse: None, born: 0 });
        }
    }

    /// Aviso do que o mapa vai fazer no fim desta vez.
    pub fn warning(&self) -> Option<&'static str> {
        if self.map == Map::Volcano && self.turn.is_multiple_of(ERUPTION) {
            return Some("o vulcão vai explodir no fim desta vez!");
        }
        if self.visit_in() == Some(1) {
            return Some(if self.map == Map::Jungle { "a cobra gigante passa no fim desta vez: saia das grutas!" } else { "o trem fantasma passa no fim desta vez: saia do trilho!" });
        }
        self.stuck_pane().map(|_| "uma janela travou: fecha no fim desta vez!")
    }

    /// A janela que parou de responder e fecha no fim desta vez (posição em `Land::panes`).
    pub fn stuck_pane(&self) -> Option<usize> {
        let n = self.world.land.panes.len();
        let due = self.map == Map::Desktop && self.turn.is_multiple_of(CRASH) && self.wild.done != self.turn && n > 1;
        // (sai só do que os dois PCs já sabem)
        due.then(|| (self.turn / CRASH * 5 + self.id % 7) as usize % n)
    }

    fn crash(&mut self) -> bool {
        // (`surprise` já marcou esta vez como feita)
        self.wild.done = 0;
        let pane = self.stuck_pane().map(|i| self.world.land.panes[i]);
        self.wild.done = self.turn;
        let Some([x, y, w, h]) = pane else { return false };
        self.dig(x as f32, y as f32, CLOSE);
        self.effect(Fx::Puff, (x + w / 2) as f32, (y + h / 2) as f32);
        true
    }

    /// O respiro (ou a boca do buraco de minhoca) em que este Clawd está.
    pub fn pad(&self, f: &Fighter) -> Option<(Spot, i32, i32)> {
        let on = |s: &&(Spot, i32, i32)| {
            matches!(s.0, Spot::Spring | Spot::Portal) && (f.x - s.1 as f32).abs() <= PAD.0 && (f.y - s.2 as f32).abs() <= PAD.1 && self.pad_works(s)
        };
        self.world.land.spots.iter().filter(|_| f.alive && f.grounded).find(on).copied()
    }

    /// Ainda tem chão embaixo, e não está coberto pela maré?
    pub fn pad_works(&self, s: &(Spot, i32, i32)) -> bool {
        let floor = |y: i32| (-3..=3).any(|dx| self.world.land.at(s.1 + dx, y));
        (s.2 as f32) < self.world.sea - 1.0 && (-1..5).any(|k| floor(s.2 + k))
    }

    /// Pulou em cima de um respiro ou na boca do buraco: lá vai ele. `false`: é um pulo comum.
    pub(super) fn ride(&mut self) -> bool {
        let Some((kind, x, y)) = self.pad(self.acting()) else { return false };
        if kind == Spot::Spring {
            let f = &mut self.fighters[self.active];
            (f.vx, f.vy, f.grounded) = (GUSH.0 * f.dir, -GUSH.1 * self.world.lift().sqrt(), false);
            self.gait = Gait::launched(self.now, true);
            self.effect(Fx::Gush, x as f32, y as f32);
            return true;
        }
        let other = self.world.land.spots.iter().find(|s| s.0 == Spot::Portal && (s.1, s.2) != (x, y)).copied();
        let Some((_, ox, oy)) = other.filter(|s| self.pad_works(s)) else { return false };
        // (alguém pode ter posto uma parede ali, ou cavado um pouco)
        let Some(oy) = (-8..=8).map(|k| (oy + k) as f32).find(|&oy| !self.world.blocked(ox as f32, oy) && self.world.support(ox as f32, oy)) else { return false };
        self.effect(Fx::Warp, x as f32, y as f32 - 5.0);
        let f = &mut self.fighters[self.active];
        (f.x, f.y, f.vx, f.vy, f.landed_at) = (ox as f32, oy, 0.0, 0.0, self.now);
        self.gait = Gait::launched(self.now, false);
        self.effect(Fx::Warp, ox as f32, oy - 5.0);
        true
    }

    /// Entre uma vez e outra. `true`: aprontou, espera acabar.
    pub(super) fn surprise(&mut self) -> bool {
        if self.wild.done == self.turn || self.alive(0) == 0 || self.alive(1) == 0 {
            return false;
        }
        self.wild.done = self.turn;
        let done = match self.map {
            Map::Volcano if self.turn.is_multiple_of(ERUPTION) => self.erupt(),
            Map::Office if self.turn.is_multiple_of(PRINT) => self.print(),
            Map::Desktop => self.crash(),
            _ if self.visit_in() == Some(1) => self.depart(),
            _ => false,
        };
        if done {
            self.retreat = 0;
            self.phase = Phase::Flying;
        }
        done
    }

    fn erupt(&mut self) -> bool {
        let Some((x, y)) = self.world.land.spot(Spot::Vent) else { return false };
        // a boca pode estar tapada: sai de onde tiver ar
        let y = (0..=y).rev().find(|&y| !self.world.land.at(x, y)).unwrap_or(0) as f32;
        for i in 0..EMBERS {
            let side = (i - EMBERS / 2) as f32;
            let vx = side * 34.0 + (self.rng.next() - 0.5) * 30.0;
            let vy = -(190.0 + 70.0 * self.rng.next());
            self.shells.push(Shell { y: y - 6.0, vx, vy, ..Shell::new(Weapon::Ember, x as f32 + side * 3.0, self.active) });
        }
        self.effect(Fx::Boom { r: 16.0 }, x as f32, y);
        true
    }

    /// Uma folha sai voando da impressora e para no ar: vira um degrau.
    fn print(&mut self) -> bool {
        let Some((x, y)) = self.world.land.spot(Spot::Printer).filter(|&(x, y)| self.world.land.at(x, y)) else { return false };
        for _ in 0..30 {
            let (tx, ty) = (50.0 + 860.0 * self.rng.next(), 110.0 + 150.0 * self.rng.next());
            let half = SHEET_W / 2 + 2;
            let clear = (-16..8).all(|dy| (-half..=half).all(|dx| !self.world.land.at(tx as i32 + dx, ty as i32 + dy)));
            if clear && !self.someone_in(tx - 30.0, ty - 24.0, tx + 30.0, ty + 24.0) {
                let (y, secs) = (y as f32 - 16.0, PAPER_MS as f32 / 1000.0);
                let paper = Shell::new(Weapon::Paper, x as f32, self.active);
                self.shells.push(Shell { y, vx: (tx - x as f32) / secs, vy: (ty - y) / secs, fuse: PAPER_MS, ..paper });
                return true;
            }
        }
        false
    }

    /// Uma explosão em (x, y): o que ela solta em volta.
    pub(super) fn stir(&mut self, x: f32, y: f32, r: f32) {
        for p in self.props.iter_mut().filter(|p| p.thing == Thing::Spike && p.vy == 0.0) {
            if (p.x - x).hypot(p.y - y) < SHAKE + r {
                p.vy = 1.0;
            }
        }
        while let Some(i) = self.props.iter().position(|p| p.thing == Thing::Rocket && (p.x - x).abs() < r + 8.0 && (p.y - 25.0 - y).abs() < r + 26.0) {
            let p = self.props.remove(i);
            // cai em algum lugar do mapa, não muito longe
            let to = (p.x + (self.rng.next() * 2.0 - 1.0) * 220.0).clamp(60.0, self.world.land.w as f32 - 60.0);
            let (g, v) = (self.world.gravity, ROCKET_TOP);
            let secs = ROCKET_MS as f32 / 1000.0 + (v + (v * v + 2.0 * g * v).sqrt()) / g;
            let vx = (to - p.x) / secs;
            self.shells.push(Shell { y: p.y - 10.0, vx, vy: -20.0, ..Shell::new(Weapon::Rocket, p.x, self.active) });
        }
        self.avalanche(x, y, r);
    }

    /// Explodiu no alto de um morro de neve: bolas rolam para os dois lados.
    fn avalanche(&mut self, x: f32, y: f32, r: f32) {
        let high = self.world.land.h as f32 - 128.0;
        if !self.map.ice() || self.wild.slid == self.turn || r < 12.0 || y > high {
            return;
        }
        // só conta o morro que vai até embaixo (as ilhotas não têm neve para tanto)
        let (left, right) = (x as i32 - r as i32 - 6, x as i32 + r as i32 + 6);
        // (pode ter uma caverna no caminho)
        let deep = |x: i32| (0..100).step_by(10).filter(|d| self.world.land.at(x, y as i32 + r as i32 + 10 + d)).count() >= 6;
        if !deep(left) && !deep(right) {
            return;
        }
        self.wild.slid = self.turn;
        for i in 0..SNOWBALLS {
            let dir = if i % 2 == 0 { 1.0 } else { -1.0 };
            let vx = dir * (45.0 + 40.0 * self.rng.next());
            let vy = -(40.0 + 50.0 * self.rng.next());
            self.shells.push(Shell { y: y - r, vx, vy, ..Shell::new(Weapon::Snow, x + dir * i as f32 * 2.0, self.active) });
        }
    }

    /// A estalactite solta cai e quebra. `false`: acabou.
    pub(super) fn drop_spike(&mut self, p: &mut Prop) -> bool {
        let anchor = (p.y - SPIKE_LONG) as i32;
        if p.vy == 0.0 {
            if (anchor - 3..=anchor).any(|y| self.world.land.at(p.x as i32, y)) {
                return true;
            }
            p.vy = 1.0;
        }
        p.vy = (p.vy + self.world.gravity * DT).min(420.0);
        let n = (p.vy * DT).ceil().max(1.0);
        for _ in 0..n as i32 {
            p.y += p.vy * DT / n;
            let under = |f: &Fighter| f.alive && (f.x - p.x).abs() <= HALF as f32 + 3.0 && p.y >= f.y - TALL as f32 && p.y - SPIKE_LONG < f.y;
            let hit: Vec<usize> = (0..self.fighters.len()).filter(|&i| under(&self.fighters[i])).collect();
            for &i in &hit {
                self.hurt(i, SPIKE_HIT);
            }
            // quem ela atravessa logo que solta é o teto: só quebra depois
            let floor = p.y - SPIKE_LONG > anchor as f32 + 4.0 && self.world.land.at(p.x as i32, p.y as i32);
            if !hit.is_empty() || floor {
                self.effect(Fx::Puff, p.x, p.y - 4.0);
                return false;
            }
        }
        p.y < self.world.sea
    }

    /// Encostou no cacto: ai! E pula para trás.
    pub(super) fn prick(&mut self, i: usize) {
        let f = &self.fighters[i];
        if self.map != Map::Desert || !f.alive || f.hp <= 0 || f.hurt_until > self.now {
            return;
        }
        let (x, y) = (f.x.round() as i32, f.y.round() as i32);
        let thorn = (x - HALF - 1..=x + HALF + 1).find(|&cx| (y - TALL..=y).any(|cy| self.world.land.mat(cx, cy) == THORN));
        let Some(at) = thorn else { return };
        let f = &mut self.fighters[i];
        let away = if at > x || (at == x && f.dir > 0.0) { -1.0 } else { 1.0 };
        (f.vx, f.vy, f.grounded) = (away * 55.0, -80.0, false);
        self.hurt(i, PRICK);
    }

    /// O barco acompanha a água, com quem estiver em cima.
    pub(super) fn float_boat(&mut self) {
        let Some((x, _)) = self.world.land.spot(Spot::Boat) else { return };
        while (self.world.sea.floor() as i32) < self.wild.boat && self.wild.boat > HEADROOM as i32 + 40 {
            self.dig(x as f32, self.wild.boat as f32, FLOAT);
            self.wild.boat -= 1;
            for f in self.fighters.iter_mut().filter(|f| f.alive && f.grounded) {
                if self.world.blocked(f.x, f.y) && !self.world.blocked(f.x, f.y - 1.0) {
                    f.y -= 1.0;
                }
            }
            let land = &self.world.land;
            let sunk = |x: f32, y: f32| land.at(x.round() as i32, y.round() as i32 - 1);
            self.props.iter_mut().filter(|p| p.thing != Thing::Spike && sunk(p.x, p.y)).for_each(|p| p.y -= 1.0);
            self.crates.iter_mut().filter(|c| c.grounded && sunk(c.x, c.y)).for_each(|c| c.y -= 1.0);
        }
    }

    /// Espalha os times, misturados e longe um do outro. Ninguém nasce num canto sem saída, e os dois
    /// times ficam na mesma altura, em média.
    pub(super) fn starts(&mut self, lanes: &[(f32, f32)]) -> Vec<Option<(f32, f32)>> {
        let paths = Paths::new(&self.world.land, self.world.sea as i32, self.world.lift());
        // na ladeira pode; na beira de um buraco, não
        let ledge = |x: f32, y: i32| (-7..=7).any(|k| self.world.support(x, (y + k) as f32));
        let roomy = |x: i32, y: i32| [-7.0, 7.0].iter().all(|d| ledge(x as f32 + d, y)) && (y as f32) < self.world.sea - 26.0;
        // em cima de ponte, espeto ou gelo fino o primeiro tiro já derruba (mesa e janela são assim mesmo)
        let firm = |x: i32, y: i32| matches!(self.map, Map::Office | Map::Desktop) || (0..14).all(|k| self.world.land.at(x, y + k));
        let idol = self.world.land.spot(Spot::Idol);
        let away = |x: i32, y: i32| idol.is_none_or(|(ix, iy)| (x - ix).pow(2) + (y - iy).pow(2) > 62 * 62);
        let good: Vec<(f32, f32)> =
            paths.spots.iter().zip(&paths.free).filter(|(s, free)| **free && away(s.0, s.1) && roomy(s.0, s.1) && firm(s.0, s.1)).map(|(s, _)| (s.0 as f32, s.1 as f32)).collect();
        let places: Vec<Vec<(f32, f32)>> = lanes
            .iter()
            .map(|&(a, b)| {
                let here: Vec<(f32, f32)> = good.iter().copied().filter(|p| (a..b).contains(&p.0)).collect();
                if !here.is_empty() {
                    return here;
                }
                // faixa só de encosta ou de água: os lugares bons mais perto
                let off = |p: &(f32, f32)| (p.0 - (a + b) / 2.0).abs();
                let near = good.iter().map(off).fold(f32::MAX, f32::min);
                good.iter().copied().filter(|p| off(p) < near + 90.0).collect()
            })
            .collect();
        let half = lanes.len() / 2;
        let mean = |team: &[Option<(f32, f32)>]| team.iter().flatten().map(|p| p.1).sum::<f32>() / half as f32;
        // quanto o sorteio está ruim: diferença de altura entre os times e gente colada
        let gap = |all: &[Option<(f32, f32)>]| {
            let put: Vec<(f32, f32)> = all.iter().flatten().copied().collect();
            let close = put.iter().enumerate().map(|(i, a)| put[i + 1..].iter().filter(|b| (a.0 - b.0).hypot(a.1 - b.1) < 30.0).count()).sum::<usize>();
            (mean(&all[..half]) - mean(&all[half..])).abs() + close as f32 * 1000.0
        };
        let mut pick = |list: &[(f32, f32)]| (!list.is_empty()).then(|| list[((self.rng.next() * list.len() as f32) as usize).min(list.len() - 1)]);
        let mut best: Vec<_> = places.iter().map(|list| pick(list)).collect();
        // troca o lugar de um de cada vez, enquanto isso aproximar as alturas; se empacar, recomeça
        for _ in 0..12 {
            let mut now: Vec<_> = places.iter().map(|list| pick(list)).collect();
            for k in 0..60 {
                let i = k % lanes.len();
                let old = (now[i], gap(&now));
                now[i] = pick(&places[i]);
                if gap(&now) > old.1 {
                    now[i] = old.0;
                }
            }
            if gap(&now) < gap(&best) {
                best = now;
            }
            if gap(&best) < 12.0 {
                break;
            }
        }
        // time grande em mapa apertado: quem ainda ficou colado vai para o lugar bom mais perto com folga
        for i in 1..best.len() {
            let Some(me) = best[i] else { continue };
            let room = |p: (f32, f32), far: f32| best.iter().enumerate().all(|(j, o)| j == i || o.is_none_or(|o| (p.0 - o.0).hypot(p.1 - o.1) >= far));
            if !room(me, 16.0) {
                let off = |p: &(f32, f32)| (p.0 - me.0).hypot(p.1 - me.1);
                best[i] = good.iter().copied().filter(|p| room(*p, 30.0)).min_by(|a, b| off(a).total_cmp(&off(b))).or(best[i]);
            }
        }
        best
    }
}
