//! O computador: onde ir, em quem atirar e com o quê. A escolha do tiro fica em `mull`, as manobras com
//! ferramentas em `stunt` e o caminho até um lugar em `route`. Tudo isso é pensado aos poucos: ver
//! `breath`.

use super::mull::{safe_run, Mull};
use super::route::Goal;
use super::stunt::{Stunt, Trial};
use super::{idol, moves, route, Breath, Fighter, Input, Phase, Thing, War, Weapon, AIM_MAX, AIM_MIN, STEP_MS, TALL};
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

/// Quanto ele espera, por vez, o que está mudando de lugar acabar (passos).
const PATIENCE: u32 = 150;

/// O computador: testa vários tiros na cabeça, escolhe o melhor e mira com a mão meio torta.
pub struct Bot {
    rng: Rng,
    pub(super) level: Level,
    pub(super) turn: u32,
    plan: Option<Plan>,
    /// Andando até quando, para achar uma posição melhor.
    pub(super) walk_until: u64,
    walks: u8,
    /// Turno em que já pensou em se esconder atrás de uma parede.
    hid: u32,
    /// O tiro que está escolhendo, e há quantos passos espera as coisas pararem quietas.
    mull: Option<Mull>,
    waits: u32,
    /// Manobras que faltam testar, a que está testando, a melhor até agora e a que está fazendo.
    pub(super) ideas: Vec<Stunt>,
    pub(super) trial: Option<Trial>,
    pub(super) best: Option<(f32, Stunt)>,
    pub(super) stunt: Option<Stunt>,
    /// Mirando para o segundo tiro da espingarda, e se já mirou.
    gun: Option<Mull>,
    again: bool,
    /// Procurando um caminho; no começo da vez, o que ainda falta procurar.
    hunt: Option<route::Hunt>,
    errand: Errand,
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

/// O que ele resolve antes de tudo, na ordem.
#[derive(Clone, Copy, PartialEq)]
enum Errand {
    /// Sair de onde é perigoso.
    Climb,
    /// Buscar uma caixa.
    Fetch,
    Done,
}

impl Bot {
    pub fn new(level: Level, seed: u64) -> Bot {
        Bot { rng: Rng::new(seed ^ 0x5eed), level, turn: 0, plan: None, walk_until: 0, walks: 0, hid: 0, mull: None, waits: 0, ideas: Vec::new(), trial: None, best: None, stunt: None, gun: None, again: false, hunt: None, errand: Errand::Done, route: None, climbs: 0, scale: None, mused: false, ready_at: 0, stuck: (0.0, 0) }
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
            (self.stunt, self.mused, self.scale) = (None, false, None);
            self.forget();
            (self.mull, self.gun, self.waits) = (None, None, 0);
            (self.again, self.hunt, self.route, self.climbs) = (false, None, None, 0);
            self.climb(war);
            self.errand = Errand::Climb;
            // pensa um pouco, para dar para ver de quem é a vez
            self.ready_at = war.now + 900 + (self.rng.next() * 700.0) as u64;
        }
        let breath = Breath::new();
        if self.seek(war, &breath) {
            return input;
        }
        // (até lá só pensa)
        let early = war.now < self.ready_at;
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
        if let Some(route) = self.route.as_mut().filter(|_| !early) {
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
        if !me.grounded || early && (self.route.is_some() || war.now < self.walk_until) {
            return input;
        }
        if war.now < self.walk_until {
            return self.walk(war);
        }
        // o primeiro tiro empurrou alguém: mira de novo
        if war.half_done() && !self.again {
            let gun = self.gun.get_or_insert_with(|| Mull::gun(war));
            if let Some(best) = gun.more(war, self.level, &breath) {
                self.plan = best.or(self.plan);
                self.again = true;
            }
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
            let Some(best) = self.muse(war, &breath) else { return input };
            // vai alagar aqui, e o tiro não é daqueles: some para um lugar alto
            let wet = war.tide_mark().filter(|line| me.y >= *line && self.level != Level::Easy && best.is_none_or(|p| p.score < 45.0));
            if early && wet.is_some() {
                return input;
            }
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
                self.hunt = Some(route::Hunt::new(war, 9_000, Goal::Near { foes, dry }));
                return input;
            }
            if !good && self.walks < 3 {
                self.walks += 1;
                let from = war.now.max(self.ready_at);
                self.walk_until = from + 1800;
                self.stuck = (me.x, from);
                return input;
            }
            // nada bom daqui, nem andando: uma manobra?
            if !good && self.level != Level::Easy {
                if !std::mem::replace(&mut self.mused, true) {
                    let foes = war.fighters.iter().filter(|f| f.alive && f.team != me.team);
                    let foe = foes.min_by(|a, b| (a.x - me.x).abs().total_cmp(&(b.x - me.x).abs()));
                    self.ideas = Stunt::all(if foe.is_some_and(|f| f.x < me.x) { -1.0 } else { 1.0 });
                }
                if self.ponder(war, best.map_or(0.0, |p| p.score), &breath) {
                    return input;
                }
            }
            if early {
                return input;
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
        if early {
            return input;
        }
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

    /// Pensa mais um pouco no tiro. `Some`: já sabe o melhor daqui, se tiver algum.
    fn muse(&mut self, war: &War, breath: &Breath) -> Option<Option<Plan>> {
        // a água subindo (e o barco nela), ou alguém caindo: espera parar
        let hasty = self.waits >= PATIENCE;
        let falling = |(i, f): (usize, &Fighter)| i != war.active && f.alive && !f.grounded;
        if !hasty && (war.world.sea > war.sea_goal || war.fighters.iter().enumerate().any(falling)) {
            self.waits += 1;
            return None;
        }
        if !self.mull.as_ref().is_some_and(|m| m.fits(war, hasty)) {
            self.waits += 1;
            // o que ensaiou também não vale mais
            if self.trial.is_some() || !self.ideas.is_empty() {
                self.forget();
                self.mused = false;
            }
            self.mull = Some(Mull::new(war, self.level));
        }
        self.mull.as_mut()?.more(war, self.level, breath)
    }

    /// Esquece as manobras que estava testando.
    fn forget(&mut self) {
        (self.trial, self.best) = (None, None);
        self.ideas.clear();
    }

    /// Procura o caminho mais um pouco. `true`: ainda não sabe para onde vai.
    fn seek(&mut self, war: &War, breath: &Breath) -> bool {
        loop {
            if let Some(hunt) = &mut self.hunt {
                let Some(route) = hunt.search(war, breath) else { return true };
                (self.route, self.hunt) = (route, None);
            }
            match self.errand {
                Errand::Climb if self.route.is_none() => {
                    self.errand = Errand::Fetch;
                    self.fetch(war);
                }
                Errand::Fetch if self.route.is_none() && near_crate(war).is_some() => {
                    self.errand = Errand::Done;
                    self.walk_until = self.ready_at + 3000;
                    self.stuck = (war.acting().x, war.now);
                }
                _ => {
                    self.errand = Errand::Done;
                    return false;
                }
            }
        }
    }

    /// A água vem aí: o caminho para cima, se tiver.
    fn climb(&mut self, war: &War) {
        let me = war.acting();
        if self.climbs < 3 && self.level != Level::Easy {
            // pegou o ídolo: sai da frente da pedra, para onde der
            let path = war.roll_path();
            if idol::crushed(&path, me.x, me.y) {
                self.climbs += 1;
                self.hunt = Some(route::Hunt::new(war, 4_000, Goal::Clear(path)));
                return;
            }
        }
        if self.climbs < 3 && self.level != Level::Easy && war.on_the_line(me.x, me.y) {
            // o trem (ou a cobra) passa por aqui no fim desta vez; das grutas, a saída é mais longe
            self.climbs += 1;
            let (max, far) = if war.map == Map::Jungle { (11_000, 420.0) } else { (5_000, 160.0) };
            self.hunt = Some(route::Hunt::new(war, max, Goal::Aside { x: me.x, far }));
            return;
        }
        let Some(line) = war.tide_mark().filter(|line| war.acting().y >= *line) else { return };
        if self.climbs < 3 {
            self.climbs += 1;
            self.hunt = Some(route::Hunt::new(war, 15_000, Goal::Above(line - 2.0)));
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
        if !loot.is_empty() {
            let max = max.min(war.rules.turn_ms() as u32 / 3);
            self.hunt = Some(route::Hunt::new(war, max, Goal::Loot(loot)));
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
