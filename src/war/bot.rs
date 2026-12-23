//! O computador: onde ir, em quem atirar e com o quê. As manobras com ferramentas ficam em `stunt` e
//! o caminho até um lugar em `route`.

use super::blast::{blast_on, in_reach};
use super::gadgets::{pigeon, POISON, POISON_TURNS};
use super::shell::{bombs, fly, shot, Flight};
use super::stunt::Stunt;
use super::{guns, idol, moves, route, Fighter, Input, Phase, Shell, Thing, War, Weapon, AIM_MAX, AIM_MIN, FUSES, STEP_MS, TALL};
use crate::geom::clamp;
use crate::rng::Rng;
use crate::warmap::{self, Map};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Easy,
    Normal,
    Hard,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Plan {
    pub(super) weapon: Weapon,
    pub(super) dir: f32,
    pub(super) aim: f32,
    pub(super) power: f32,
    pub(super) score: f32,
    /// Passarinho: com que idade mergulha.
    pub(super) dive: Option<u64>,
    /// Armas de clicar no mapa.
    pub(super) target: Option<(f32, f32)>,
    /// Pavio da granada (segundos).
    pub(super) fuse: u8,
}

impl Plan {
    /// Parado, com a mira de agora.
    pub(super) fn idle(me: &Fighter) -> Plan {
        Plan { weapon: Weapon::Bazooka, dir: me.dir, aim: me.aim, power: 1.0, score: 1.0, dive: None, target: None, fuse: 0 }
    }
}

/// O computador: testa vários tiros na cabeça, escolhe o melhor e mira com a mão meio torta.
pub struct Bot {
    rng: Rng,
    level: Level,
    pub(super) turn: u32,
    plan: Option<Plan>,
    /// Andando até quando, para achar uma posição melhor.
    pub(super) walk_until: u64,
    walks: u8,
    /// Turno em que já pensou em se esconder atrás de uma parede.
    hid: u32,
    /// Manobras que faltam testar, a melhor até agora e a que está fazendo.
    pub(super) ideas: Vec<Stunt>,
    pub(super) best: Option<(f32, Stunt)>,
    pub(super) stunt: Option<Stunt>,
    /// Já mirou de novo para o segundo tiro da espingarda.
    again: bool,
    /// Indo para algum lugar, e quantas vezes já tentou fugir da água nesta vez.
    route: Option<route::Route>,
    climbs: u8,
    /// Subindo um paredão com o mortal.
    pub(super) scale: Option<moves::Scale>,
    /// Já pensou nas manobras nesta vez.
    mused: bool,
    ready_at: u64,
    stuck: (f32, u64),
}

impl Bot {
    pub fn new(level: Level, seed: u64) -> Bot {
        Bot { rng: Rng::new(seed ^ 0x5eed), level, turn: 0, plan: None, walk_until: 0, walks: 0, hid: 0, ideas: Vec::new(), best: None, stunt: None, again: false, route: None, climbs: 0, scale: None, mused: false, ready_at: 0, stuck: (0.0, 0) }
    }

    /// O que o computador aperta agora.
    pub fn input(&mut self, war: &War) -> Input {
        let mut input = Input::default();
        if war.phase == Phase::Flying {
            return self.follow(war);
        }
        if !matches!(war.phase, Phase::Turn { .. }) {
            return input;
        }
        if self.turn != war.turn {
            self.turn = war.turn;
            self.plan = None;
            self.walks = 0;
            self.walk_until = 0;
            (self.stunt, self.best, self.mused, self.scale) = (None, None, false, None);
            self.ideas.clear();
            (self.again, self.route, self.climbs) = (false, None, 0);
            self.climb(war);
            // pensa um pouco, para dar para ver de quem é a vez
            self.ready_at = war.now + 900 + (self.rng.next() * 700.0) as u64;
            self.fetch(war);
            if self.route.is_none() && near_crate(war).is_some() {
                self.walk_until = self.ready_at + 3000;
                self.stuck = (war.acting().x, war.now);
            }
        }
        if war.resting() {
            // caiu de um pulo: espera poder andar
            self.stuck = (war.acting().x, war.now);
            return input;
        }
        if let Some(stunt) = self.stunt.as_mut() {
            if let Some(input) = stunt.input(war) {
                return input;
            }
            self.stunt = None;
            return input;
        }
        if let Some(scale) = self.scale.as_mut() {
            match scale.input(war) {
                Some(input) => return input,
                None => self.scale = None,
            }
        }
        if let Some(route) = self.route.as_mut().filter(|_| war.now >= self.ready_at) {
            if let Some(input) = route.input(war) {
                return input;
            }
            self.route = None;
            // emperrou no meio da subida: pensa de novo
            if war.acting().grounded {
                self.climb(war);
            }
            return input;
        }
        let me = war.acting();
        if war.now < self.ready_at || !me.grounded {
            return input;
        }
        if war.now < self.walk_until {
            return self.walk(war);
        }
        // o primeiro tiro empurrou alguém: mira de novo
        if war.half_done() && !std::mem::replace(&mut self.again, true) {
            self.plan = self.sight(war).or(self.plan);
            return input;
        }
        if self.hid != war.turn {
            self.hid = war.turn;
            self.plan = self.hide(war);
        }
        // a parede já está de pé: agora sim, o tiro
        if self.plan.is_some_and(|p| p.weapon == Weapon::Wall && !p.target.is_some_and(|(x, y)| war.can_build(x, y))) {
            self.plan = None;
            return input;
        }
        let Some(plan) = self.plan else {
            let best = self.think(war);
            // vai alagar aqui, e o tiro não é daqueles: some para um lugar alto
            let wet = war.tide_mark().filter(|line| me.y >= *line && self.level != Level::Easy && best.is_none_or(|p| p.score < 45.0));
            if let Some(p) = wet.and_then(|line| self.warp(war, line - 6.0)) {
                self.plan = Some(p);
                return input;
            }
            let good = best.is_some_and(|p| p.score >= 18.0);
            if !good && self.walks == 0 && self.level != Level::Easy {
                // daqui não dá: chega mais perto de alguém
                self.walks = 1;
                let foes: Vec<(f32, f32)> = war.fighters.iter().filter(|f| f.alive && f.team != me.team).map(|f| (f.x, f.y)).collect();
                let dry = war.tide_mark().unwrap_or(war.world.sea);
                self.route = route::Route::new(war, 9_000, |x, y| y < dry && foes.iter().any(|f| (45.0..90.0).contains(&(f.0 - x).abs()) && (f.1 - y).abs() < 45.0));
                if self.route.is_some() {
                    return input;
                }
            }
            if !good && self.walks < 3 {
                self.walks += 1;
                self.walk_until = war.now + 1800;
                self.stuck = (me.x, war.now);
                return input;
            }
            // nada bom daqui, nem andando: uma manobra?
            if !good && self.level != Level::Easy {
                if !std::mem::replace(&mut self.mused, true) {
                    let foes = war.fighters.iter().filter(|f| f.alive && f.team != me.team);
                    let foe = foes.min_by(|a, b| (a.x - me.x).abs().total_cmp(&(b.x - me.x).abs()));
                    self.ideas = Stunt::all(if foe.is_some_and(|f| f.x < me.x) { -1.0 } else { 1.0 });
                }
                if self.ponder(war, best.map_or(0.0, |p| p.score)) {
                    return input;
                }
            }
            match best.filter(|p| p.score > 0.0) {
                Some(p) => self.plan = Some(self.sloppy(p)),
                None => match self.warp(war, war.world.sea) {
                    Some(p) => self.plan = Some(p),
                    None => input.skip = true,
                },
            }
            return input;
        };
        if war.weapon != plan.weapon {
            input.weapon = Some(plan.weapon);
            return input;
        }
        if me.dir != plan.dir && war.charge.is_none() {
            input.right = plan.dir > 0.0;
            input.left = !input.right;
            return input;
        }
        let off = plan.aim - me.aim;
        if off.abs() > 1.0 && war.charge.is_none() {
            input.up = off > 0.0;
            input.down = !input.up;
            return input;
        }
        input.target = plan.target;
        input.fuse = plan.fuse;
        input.fire = war.charge.is_none_or(|c| c < plan.power) && !(plan.weapon == Weapon::Shotgun && war.prev.fire);
        input
    }

    /// A água vem aí: o caminho para cima, se tiver.
    fn climb(&mut self, war: &War) {
        let me = war.acting();
        if self.climbs < 3 && self.level != Level::Easy {
            // pegou o ídolo: sai da frente da pedra, para onde der
            let path = war.roll_path();
            if idol::crushed(&path, me.x, me.y) {
                self.climbs += 1;
                self.route = route::Route::new(war, 4_000, |x, y| !idol::crushed(&path, x, y));
                return;
            }
        }
        if self.climbs < 3 && self.level != Level::Easy && war.on_the_line(me.x, me.y) {
            // o trem (ou a cobra) passa por aqui no fim desta vez; das grutas, a saída é mais longe
            self.climbs += 1;
            let (max, far) = if war.map == Map::Jungle { (11_000, 420.0) } else { (5_000, 160.0) };
            self.route = route::Route::new(war, max, |x, y| (x - me.x).abs() < far && !war.on_the_line(x, y));
            return;
        }
        let Some(line) = war.tide_mark().filter(|line| war.acting().y >= *line) else { return };
        if self.climbs < 3 {
            self.climbs += 1;
            self.route = route::Route::new(war, 15_000, |_, y| y < line - 2.0);
        }
    }

    /// Tem caixa no chão que dá para buscar e ainda atirar? Vai lá.
    fn fetch(&mut self, war: &War) {
        let max = match self.level {
            Level::Easy => return,
            Level::Normal => 5_000,
            Level::Hard => 8_000,
        };
        let line = war.tide_mark().unwrap_or(war.world.sea);
        let loot: Vec<(f32, f32)> = war.crates.iter().filter(|c| c.grounded && c.y < line).map(|c| (c.x, c.y)).collect();
        let idol = war.props.iter().filter(|p| p.thing == Thing::Idol).map(|p| (p.x, p.y));
        let loot: Vec<(f32, f32)> = loot.into_iter().chain(idol).collect();
        if self.route.is_none() && !loot.is_empty() {
            let max = max.min(war.rules.turn_ms() as u32 / 3);
            self.route = route::Route::new(war, max, |x, y| loot.iter().any(|c| (c.0 - x).abs() <= 7.0 && (c.1 - y).abs() <= 8.0));
        }
    }

    /// De vez em quando põe uma parede entre ele e o inimigo mais perto.
    fn hide(&mut self, war: &War) -> Option<Plan> {
        let me = war.acting();
        if self.level == Level::Easy || !war.has(me.team, Weapon::Wall) || !self.rng.chance(0.25) {
            return None;
        }
        let foes = war.fighters.iter().filter(|f| f.alive && f.team != me.team);
        let foe = foes.min_by(|a, b| (a.x - me.x).abs().total_cmp(&(b.x - me.x).abs())).filter(|f| (f.x - me.x).abs() > 70.0)?;
        let at = (me.x + (foe.x - me.x).signum() * 18.0, me.y - 10.0);
        let plan = Plan { weapon: Weapon::Wall, dir: me.dir, aim: me.aim, power: 1.0, score: 1.0, target: Some(at), ..Plan::idle(me) };
        war.can_build(at.0, at.1).then_some(plan)
    }

    /// Depois do tiro: mergulha o passarinho na hora certa e foge da dinamite.
    fn follow(&self, war: &War) -> Input {
        let mut input = Input::default();
        let Some(plan) = self.plan else { return input };
        let me = war.acting();
        let mut flee = |from: f32| {
            let away = -plan.dir;
            if (me.x - from).abs() < 60.0 && safe_run(war, me, away, 8.0) {
                input.right = away > 0.0;
                input.left = !input.right;
            }
        };
        if war.weapon == Weapon::Mine {
            flee(war.props.last().map_or(me.x, |p| p.x));
            return input;
        }
        let Some(s) = war.shells.iter().find(|s| s.weapon != Weapon::Boulder) else { return input };
        match s.weapon {
            Weapon::Bird => input.fire = plan.dive.is_some_and(|at| s.age + STEP_MS >= at),
            Weapon::Dynamite | Weapon::Grenade | Weapon::Sticky | Weapon::Cooker => flee(s.x),
            _ => {}
        }
        input
    }

    /// Vai na direção do inimigo mais perto, pulando o que atrapalha e parando na beirada.
    pub(super) fn walk(&mut self, war: &War) -> Input {
        let me = war.acting();
        let mut input = Input::default();
        let foes = war.fighters.iter().filter(|f| f.alive && f.team != me.team);
        let Some(foe) = foes.min_by(|a, b| (a.x - me.x).abs().total_cmp(&(b.x - me.x).abs())) else { return input };
        // caixa por perto vale o passeio
        let goal = near_crate(war).unwrap_or(foe.x);
        let dir = if goal >= me.x { 1.0 } else { -1.0 };
        // tem chão ali na frente (no máximo um tombo leve)?
        let ground = |ahead: f32| (0..45).any(|d| war.world.support(me.x + dir * ahead, me.y - 4.0 + d as f32) && me.y + (d as f32) < war.world.sea);
        if !ground(5.0) || !ground(9.0) {
            if ground(26.0) && ground(32.0) && me.dir == dir {
                input.jump = true;
            } else {
                self.walk_until = 0;
                self.walks = 3;
            }
            return input;
        }
        // mina ou cacto no caminho: melhor não
        let thorn = (5..12).any(|d| (0..TALL).any(|k| war.world.land.mat((me.x + dir * d as f32) as i32, me.y as i32 - k) == warmap::THORN));
        if thorn || war.props.iter().any(|p| p.thing == Thing::Mine && (0.0..22.0).contains(&((p.x - me.x) * dir)) && (p.y - me.y).abs() < 16.0) {
            self.walk_until = 0;
            self.walks = 3;
            return input;
        }
        input.right = dir > 0.0;
        input.left = !input.right;
        if war.now > self.stuck.1 + 300 {
            if (me.x - self.stuck.0).abs() < 2.0 && ground(20.0) {
                self.scale = moves::Scale::new(war, me, dir);
                if self.scale.is_some() {
                    return Input::default();
                }
                input.jump = true;
            }
            self.stuck = (me.x, war.now);
        }
        input
    }

    /// Ninguém ao alcance, ou a água chegando: aparece perto de um inimigo, com os pés acima de `line`.
    fn warp(&mut self, war: &War, line: f32) -> Option<Plan> {
        let me = war.acting();
        if !war.has(me.team, Weapon::Teleport) {
            return None;
        }
        let foes: Vec<&Fighter> = war.fighters.iter().filter(|f| f.alive && f.team != me.team).collect();
        if foes.is_empty() {
            return None;
        }
        (0..30).find_map(|_| {
            let foe = foes[((self.rng.next() * foes.len() as f32) as usize).min(foes.len() - 1)];
            let x = (foe.x + (self.rng.next() * 2.0 - 1.0) * 130.0).round();
            let y = *war.standing(x).iter().filter(|y| **y < line).min_by(|a, b| (*a - foe.y).abs().total_cmp(&(*b - foe.y).abs()))?;
            let good = (x - foe.x).abs() > 40.0 && war.can_warp(x, y - 1.0) && war.world.support(x - 6.0, y) && war.world.support(x + 6.0, y);
            good.then_some(Plan { weapon: Weapon::Teleport, dir: me.dir, aim: me.aim, power: 1.0, score: 1.0, target: Some((x, y - 1.0)), ..Plan::idle(me) })
        })
    }

    /// Quanto vale explodir em (x, y): dano nos outros menos dano nos meus.
    fn worth(war: &War, x: f32, y: f32, weapon: Weapon) -> f32 {
        let team = war.acting().team;
        let (r, dmg) = weapon.blast();
        let mut score = 0.0;
        for (i, f) in war.fighters.iter().enumerate().filter(|(_, f)| f.alive) {
            let Some((force, dx, _)) = blast_on(f, x, y, r) else { continue };
            // o veneno continua tirando depois
            let later = if weapon == Weapon::Stink && f.poison == 0 { (POISON * POISON_TURNS as i32) as f32 } else { 0.0 };
            let mut v = (dmg * force + later).min(f.hp as f32 + 10.0);
            if dmg * force >= f.hp as f32 {
                v += 25.0;
            }
            // jogar na água vale mais
            let edge = f.x + dx.signum() * 35.0 * force;
            let wet = !(0..80).any(|d| war.world.support(edge, f.y + d as f32) && f.y + (d as f32) < war.world.sea);
            if wet && force > 0.3 {
                v += 30.0;
            }
            // sem o rei acaba o jogo
            if war.king(f.team) == Some(i) {
                v *= 1.6;
            }
            score += match (f.team == team, i == war.active) {
                (true, true) => -2.0 * v,
                (true, false) => -1.4 * v,
                _ => v,
            };
        }
        score
    }

    pub(super) fn think(&mut self, war: &War) -> Option<Plan> {
        let me = war.acting().clone();
        let mut best: Option<Plan> = None;
        let mut keep = |p: Plan| {
            if best.is_none_or(|b| p.score > b.score) {
                best = Some(p);
            }
        };
        for dir in [-1.0, 1.0] {
            let mut f = me.clone();
            f.dir = dir;
            let triple = (self.level != Level::Easy && war.has(me.team, Weapon::Triple)).then_some(Weapon::Triple);
            for a in 0..18 {
                f.aim = -25.0 + a as f32 * 6.5;
                for p in 1..=11 {
                    let power = p as f32 / 11.0;
                    for weapon in [Some(Weapon::Bazooka), triple].into_iter().flatten() {
                        if let Some((x, y)) = land_at(war, &f, weapon, power) {
                            // os pedaços da tripla espalham: vale mais, mas longe de mim
                            let score = Self::worth(war, x, y, weapon);
                            let score = match weapon {
                                Weapon::Triple if (x - me.x).hypot(y - me.y) < 60.0 => 0.0,
                                Weapon::Triple => score * 1.7,
                                _ => score,
                            };
                            keep(Plan { weapon, dir, aim: f.aim, power, score, ..Plan::idle(&me) });
                        }
                    }
                    for (fuse, x, y) in bounces(war, &f, power, self.level != Level::Easy) {
                        keep(Plan { weapon: Weapon::Grenade, dir, aim: f.aim, power, score: Self::worth(war, x, y, Weapon::Grenade), fuse, ..Plan::idle(&me) });
                    }
                }
            }
            // as do Worms que se jogam: menos tentativas, e na dúvida elas ganham da granada
            for weapon in [Weapon::Sticky, Weapon::Mole, Weapon::Stink, Weapon::Cooker] {
                if self.level == Level::Easy || !war.has(me.team, weapon) {
                    continue;
                }
                for (a, p) in (0..10).flat_map(|a| (1..=7).map(move |p| (a, p))) {
                    f.aim = -20.0 + a as f32 * 11.0;
                    let power = p as f32 / 7.0;
                    if let Some((x, y)) = land_at(war, &f, weapon, power) {
                        keep(Plan { weapon, dir, aim: f.aim, power, score: Self::worth(war, x, y, weapon) * 1.25, ..Plan::idle(&me) });
                    }
                }
            }
            // o pombo desvia do que está no caminho: tenta sair para cima, reto e para baixo
            if self.level != Level::Easy && war.has(me.team, Weapon::Pigeon) {
                for foe in war.fighters.iter().filter(|o| o.alive && o.team != me.team) {
                    for aim in [-10.0, 15.0, 40.0, 65.0, 85.0] {
                        f.aim = aim;
                        let goal = (foe.x, foe.y - 5.0);
                        if let Some((x, y)) = ends_at(war, pigeon(&f, war.active, goal)) {
                            keep(Plan { weapon: Weapon::Pigeon, dir, aim, target: Some(goal), score: Self::worth(war, x, y, Weapon::Pigeon) * 1.25, ..Plan::idle(&me) });
                        }
                    }
                }
            }
            // mina no pé de quem está colado: ela acorda na vez dele
            if self.level != Level::Easy && war.has(me.team, Weapon::Mine) && safe_run(war, &me, -dir, 45.0) {
                let (r, dmg) = Thing::Mine.blast();
                let at = me.x + dir * 5.0;
                let wakes = war.fighters.iter().any(|o| o.alive && o.team != me.team && (o.x - at).abs() < 11.0 && (o.y - me.y).abs() < 9.0);
                let others = war.fighters.iter().enumerate().filter(|(i, o)| *i != war.active && o.alive);
                let hits = others.filter_map(|(_, o)| blast_on(o, at, me.y - 2.0, r).map(|b| dmg * b.0 * if o.team == me.team { -1.4 } else { 0.8 }));
                if wakes {
                    keep(Plan { weapon: Weapon::Mine, dir, score: hits.sum(), ..Plan::idle(&me) });
                }
            }
            // empurrão: vale muito se tem água ou buraco do outro lado
            f.aim = 25.0;
            for foe in war.fighters.iter().filter(|o| o.team != me.team && in_reach(&f, o)) {
                let far = foe.x + dir * 55.0;
                let wet = !(0..90).any(|d| war.world.support(far, foe.y - 10.0 + d as f32) && foe.y - 10.0 + (d as f32) < war.world.sea);
                keep(Plan { weapon: Weapon::Shove, dir, aim: 25.0, power: 1.0, score: if wet { 120.0 } else { 16.0 }, ..Plan::idle(&me) });
            }
            if self.level != Level::Easy && war.has(me.team, Weapon::Bird) {
                for a in 0..9 {
                    f.aim = 5.0 + a as f32 * 8.0;
                    for p in 2..=8 {
                        let power = p as f32 / 8.0;
                        if let Some((at, x, y)) = dive_at(war, &f, power) {
                            // empatou com arma que não acaba: guarda o passarinho
                            keep(Plan { weapon: Weapon::Bird, dir, aim: f.aim, power, score: Self::worth(war, x, y, Weapon::Bird) - 8.0, dive: Some(at), ..Plan::idle(&me) });
                        }
                    }
                }
            }
            // dinamite: alguém colado na frente e para onde correr
            if war.has(me.team, Weapon::Dynamite) && safe_run(war, &me, -dir, 45.0) {
                let gain: f32 = war
                    .fighters
                    .iter()
                    .enumerate()
                    .filter(|(i, o)| *i != war.active && o.alive && (o.x - me.x) * dir > -4.0)
                    .filter_map(|(_, o)| blast_on(o, me.x, me.y - 2.0, Weapon::Dynamite.blast().0).map(|b| (o, b.0)))
                    .map(|(o, force)| Weapon::Dynamite.blast().1 * force * if o.team == me.team { -1.4 } else { 1.0 })
                    .sum();
                keep(Plan { weapon: Weapon::Dynamite, dir, aim: me.aim, power: 1.0, score: gain, ..Plan::idle(&me) });
            }
            if war.has(me.team, Weapon::Cat) && self.level != Level::Easy {
                f.aim = me.aim;
                if let Some((x, y)) = land_at(war, &f, Weapon::Cat, 1.0) {
                    keep(Plan { weapon: Weapon::Cat, dir, aim: me.aim, power: 1.0, score: Self::worth(war, x, y, Weapon::Cat), ..Plan::idle(&me) });
                }
            }
        }
        // do céu: em cima de cada inimigo que não está debaixo de nada, contando com o vento
        for weapon in [Weapon::Strike, Weapon::Statue] {
            if self.level == Level::Easy || !war.has(me.team, weapon) {
                continue;
            }
            for foe in war.fighters.iter().filter(|o| o.alive && o.team != me.team) {
                for off in if weapon == Weapon::Strike { -2..=2 } else { 0..=0 } {
                    let at = foe.x + off as f32 * 12.0;
                    let score = if weapon == Weapon::Strike {
                        let bombs = bombs(at, me.dir, war.active).into_iter().filter_map(|s| ends_at(war, s));
                        bombs.map(|(x, y)| Self::worth(war, x, y, Weapon::Bomb)).sum::<f32>() * 0.7 - 10.0
                    } else {
                        let y = (0..war.world.sea as i32).find(|&y| war.world.land.at(at as i32, y)).unwrap_or(war.world.sea as i32) as f32;
                        Self::worth(war, at, y.min(foe.y), weapon) * 0.7 - 10.0
                    };
                    keep(Plan { weapon, score, target: Some((at, foe.y)), ..Plan::idle(&me) });
                }
            }
        }
        if self.level != Level::Easy && war.has(me.team, Weapon::Shotgun) {
            self.sight(war).into_iter().for_each(&mut keep);
        }
        best
    }

    /// Erra um pouco, conforme o nível.
    fn sloppy(&mut self, mut p: Plan) -> Plan {
        if let Some((x, y)) = p.target.filter(|_| p.weapon == Weapon::Pigeon) {
            let off = if self.level == Level::Hard { 3.0 } else { 11.0 };
            p.target = Some((x + (self.rng.next() * 2.0 - 1.0) * off, y + (self.rng.next() * 2.0 - 1.0) * off));
        }
        if !p.weapon.charges() && p.weapon != Weapon::Shotgun {
            return p;
        }
        let (aim, power) = match self.level {
            Level::Easy => (9.0, 0.13),
            Level::Normal => (4.0, 0.055),
            Level::Hard => (1.0, 0.012),
        };
        p.aim = clamp(p.aim + (self.rng.next() * 2.0 - 1.0) * aim, AIM_MIN, AIM_MAX);
        p.power = clamp(p.power + (self.rng.next() * 2.0 - 1.0) * power, 0.03, 1.0);
        p
    }
}

/// A caixa no chão mais perto, se for só dar uns passos.
fn near_crate(war: &War) -> Option<f32> {
    let me = war.acting();
    let near = war.crates.iter().filter(|c| c.grounded && (c.x - me.x).abs() < 60.0 && (c.y - me.y).abs() < 14.0);
    near.map(|c| c.x).min_by(|a, b| (a - me.x).abs().total_cmp(&(b - me.x).abs()))
}

/// Dá para andar `far` para o lado `dir` sem cair na água nem dar de cara num buraco?
fn safe_run(war: &War, me: &Fighter, dir: f32, far: f32) -> bool {
    let steps = (far / 4.0) as i32;
    (1..=steps).all(|i| {
        let x = me.x + dir * i as f32 * 4.0;
        (-10..30).any(|d| war.world.support(x, me.y + d as f32) && me.y + (d as f32) < war.world.sea)
    })
}

/// O melhor ponto para o passarinho mergulhar neste voo: (idade, onde explode).
fn dive_at(war: &War, f: &Fighter, power: f32) -> Option<(u64, f32, f32)> {
    let mut s = shot(f, war.active, Weapon::Bird, power, war.force);
    while fly(&war.world, &war.fighters, &mut s, war.wind) == Flight::On && s.age < 6000 {
        let above = |o: &Fighter| o.alive && o.team != f.team && (o.x - s.x).abs() < 4.0 && o.y > s.y + 14.0;
        if s.age > 250 && war.fighters.iter().any(above) {
            let mut d = s.clone();
            d.dive();
            for _ in 0..200 {
                match fly(&war.world, &war.fighters, &mut d, war.wind) {
                    Flight::On => {}
                    Flight::Boom => return Some((s.age, d.x, d.y)),
                    Flight::Gone => break,
                }
            }
        }
    }
    None
}

/// Onde este tiro explodiria (`None`: some na água ou fora da tela).
pub(super) fn land_at(war: &War, f: &Fighter, weapon: Weapon, power: f32) -> Option<(f32, f32)> {
    ends_at(war, shot(f, war.active, weapon, power, war.force))
}

fn ends_at(war: &War, mut s: Shell) -> Option<(f32, f32)> {
    for _ in 0..800 {
        match fly(&war.world, &war.fighters, &mut s, war.wind) {
            // grudou, ou parou para apitar: não sai mais dali
            Flight::On if s.weapon == Weapon::Sticky && s.grounded || s.whistling() => return Some((s.x, s.y)),
            Flight::On => {}
            Flight::Boom => return Some((s.x, s.y)),
            Flight::Gone => return None,
        }
    }
    None
}

/// Onde a granada estaria com cada pavio (ou só com o normal): (segundos, x, y).
fn bounces(war: &War, f: &Fighter, power: f32, all: bool) -> Vec<(u8, f32, f32)> {
    let last = if all { *FUSES.end() } else { guns::FUSE };
    let mut s = Shell { fuse: last as u64 * 1000, ..shot(f, war.active, Weapon::Grenade, power, war.force) };
    let mut out = Vec::new();
    loop {
        let end = fly(&war.world, &war.fighters, &mut s, war.wind);
        if end == Flight::Gone {
            return out;
        }
        if s.age / 1000 > (s.age - STEP_MS) / 1000 && (all || end == Flight::Boom) {
            out.push(((s.age / 1000) as u8, s.x, s.y));
        }
        if end == Flight::Boom {
            return out;
        }
    }
}
