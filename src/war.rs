//! Guerra de Clawds: dois times, por turnos, num mapa que quebra.
//!
//! Aqui fica só a regra do jogo, sem Windows nem desenho: os pulos, o vento, as armas, as
//! explosões, as minas, os turnos, a maré e o computador. Os terrenos ficam em `warmap` e o
//! desenho em `field`. As regras da partida, as notícias e as ferramentas (corda, furadeira…) ficam
//! em `war/`.
//!
//! Medidas em pixels do sprite e segundos (y cresce para baixo). A posição de cada Clawd é o meio
//! dos pés.

mod arms;
mod blast;
mod body;
mod boost;
pub mod daily;
mod guns;
mod moves;
mod news;
pub mod reel;
mod route;
mod rules;
mod shell;
mod stunt;
#[cfg(test)]
mod tests;
mod tools;
mod train;
mod wild;

pub use arms::{Weapon, ENDLESS, WEAPONS};
pub use body::{Fighter, World};
pub use boost::{Boost, BOOSTS, SHIELD};
pub use guns::{Mark, FUSES};
pub(crate) use moves::{CLING, FLIP_VX, FLIP_VY, REST_MS};
pub use news::{News, Talk};
pub use rules::{Rules, Twist, RULES};
pub use shell::Shell;
pub use tools::{Rope, BUILD_REACH, UNDO_R, UNDO_REACH};
pub use wild::{CLOSE, UNDO};

use arms::{AMMO, LOOT};
use blast::{blast_on, in_reach};
use news::Tally;
use shell::{bombs, fly, shot, Flight};
use stunt::Stunt;

use crate::geom::clamp;
use crate::rng::Rng;
use crate::warmap::{self, Land, Map, Pane};
use std::sync::Arc;

/// Passo fixo da simulação (ms).
pub const STEP_MS: u64 = 16;
pub(crate) const DT: f32 = STEP_MS as f32 / 1000.0;
/// Clawds por time, no máximo.
pub const MAX_TEAM: usize = 4;
/// Quanto a faixa do começo do turno fica na tela.
pub const BANNER_MS: u64 = 1600;
/// Resultado na tela antes do replay e do resumo.
const END_MS: u64 = 2200;
/// Depois de tudo parar, quanto espera até o próximo turno.
const CALM_MS: u64 = 700;
/// E um pouco mais quando alguém tem algo a dizer.
const TALK_MS: u64 = 600;
/// Ninguém para quieto por esse tempo: segue o jogo assim mesmo.
const SETTLE_MAX_MS: u64 = 9000;

pub(crate) const GRAVITY: f32 = 320.0;
pub(crate) const JUMP_VX: f32 = 62.0;
pub(crate) const JUMP_VY: f32 = 138.0;
/// Degrau que dá para subir ou descer andando.
pub(crate) const STEP_UP: i32 = 4;
/// Meia largura e altura do corpo.
pub const HALF: i32 = 4;
pub const TALL: i32 = 9;
/// Cair mais rápido que isso machuca.
pub(crate) const SAFE_FALL: f32 = 250.0;
/// Força cheia de quem atira.
const SHOT: f32 = 500.0;
const CHARGE_MS: f32 = 1300.0;
const AIM_SPEED: f32 = 75.0;
pub const AIM_MIN: f32 = -75.0;
pub const AIM_MAX: f32 = 88.0;
/// Caixas: chance por turno, quantas ao mesmo tempo, descida e quanto cura.
const CRATE_CHANCE: f32 = 0.75;
const MAX_CRATES: usize = 3;
const PARACHUTE: f32 = 48.0;
pub const HEAL: i32 = 30;
/// Quanto o mar cobre embaixo, no começo.
const SEA: f32 = warmap::SEA as f32;
/// Mochila a jato: segundos de combustível.
pub const JET_FUEL: f32 = 3.2;
/// Minas e barris por mapa.
/// (num mapa de tamanho comum; nos maiores, mais)
const MINES: usize = 4;
const BARRELS: usize = 4;
/// A mina apita antes de explodir.
const MINE_MS: u64 = 1300;
/// Perto do topo do mapa ninguém nasce.
const HEADROOM: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Easy,
    Normal,
    Hard,
}

/// O que está apertado agora.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub jump: bool,
    /// Pulo reto, para cima.
    pub hop: bool,
    pub fire: bool,
    pub skip: bool,
    /// Mirar devagar.
    pub fine: bool,
    pub weapon: Option<Weapon>,
    /// Pavio da granada, em segundos (0: tanto faz).
    pub fuse: u8,
    /// Onde o mouse está no mapa.
    pub target: Option<(f32, f32)>,
}

/// Coisas do mapa que explodem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    /// Explode quando uma explosão pega nele.
    Barrel,
    /// Apita quando alguém chega perto e explode logo depois.
    Mine,
    /// Estalactite: pendurada até uma explosão balançar. O `y` é a ponta.
    Spike,
    /// Foguete pousado: atingido, decola e cai explodindo.
    Rocket,
}

impl Thing {
    /// Raio e dano de quem explode sozinho.
    fn blast(self) -> (f32, f32) {
        if self == Thing::Barrel { (22.0, 48.0) } else { (17.0, 42.0) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prop {
    pub thing: Thing,
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    /// Mina apitando: quanto falta (ms).
    pub fuse: Option<u64>,
}

/// O que vem na caixa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loot {
    Health,
    Weapon(Weapon),
    Boost(Boost),
}

/// Caixa que cai de paraquedas: quem encosta leva; se explodirem, ela explode junto.
#[derive(Clone, Copy, Debug)]
pub struct Crate {
    pub x: f32,
    /// Linha de baixo da caixa.
    pub y: f32,
    pub loot: Loot,
    pub grounded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fx {
    Boom { r: f32 },
    Splash,
    /// Número do dano subindo.
    Damage(i32),
    /// Pegou uma caixa.
    Got(Loot),
    Puff,
    /// Sumiu ou apareceu (teleporte).
    Warp,
    /// O avião do ataque aéreo passando.
    Plane,
    /// Poeira do pulo e da queda.
    Dust,
    /// Tiro de espingarda, que acabou ali.
    Trace,
    /// O respiro jogou alguém para o alto.
    Gush,
    /// O escudo segurou isto.
    Block(i32),
    /// Vida que voltou (o vampiro).
    Heal(i32),
}

#[derive(Clone, Copy, Debug)]
pub struct Effect {
    pub fx: Fx,
    pub x: f32,
    pub y: f32,
    pub at: u64,
}

pub const FX_MS: u64 = 1100;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Alguém jogando, até `until`.
    Turn { until: u64 },
    /// Tiro no ar.
    Flying,
    /// Todo mundo caindo, rolando e contando o estrago.
    Settle { since: u64, calm: u64 },
    /// Acabou: o time que ganhou (nenhum = todo mundo se foi).
    Over { winner: Option<usize>, at: u64 },
}

/// Pedaço de terra que mudou (x0, y0, x1, y1), para o desenho refazer só ele.
pub type Dirty = (i32, i32, i32, i32);

#[derive(Clone)]
pub struct War {
    pub map: Map,
    pub rules: Rules,
    /// Qual partida é esta (sai da semente): na rede, pacote de outra não vale.
    pub id: u32,
    pub world: World,
    /// A terra como era no começo.
    origin: Arc<Land>,
    pub fighters: Vec<Fighter>,
    pub shells: Vec<Shell>,
    pub crates: Vec<Crate>,
    pub props: Vec<Prop>,
    /// Combustível da mochila de quem joga, se ela está ligada (segundos).
    pub jet: Option<f32>,
    /// Furadeira ligada: quanto ainda anda (pixels).
    pub drill: Option<f32>,
    pub rope: Option<Rope>,
    /// Guarda-chuva aberto.
    pub glide: bool,
    /// Quantas vezes ainda dá para lançar a corda que já foi gasta nesta vez.
    pub throws: u8,
    /// O que aconteceu na última vez.
    pub news: Option<News>,
    tally: Tally,
    /// Por mais quantas vezes o vento do ventilador fica.
    gale: u8,
    pub effects: Vec<Effect>,
    pub dirty: Vec<Dirty>,
    /// Tudo o que mudou na terra até agora (x, y, raio do buraco; negativo: ver `dig`): é assim que ela
    /// viaja pela rede.
    pub holes: Vec<(f32, f32, f32)>,
    /// Velocidade do tiro mais forte.
    force: f32,
    pub phase: Phase,
    /// Depois do tiro: até quando dá para fugir.
    pub retreat: u64,
    gait: moves::Gait,
    /// Pavio da granada, em segundos.
    pub fuse: u8,
    /// Tiros de espingarda que ainda faltam nesta vez.
    pub barrels: u8,
    /// Até onde a água vai subir agora.
    pub sea_goal: f32,
    wild: wild::Wild,
    /// De quem é a vez.
    pub active: usize,
    pub turn: u32,
    pub turn_at: u64,
    pub weapon: Weapon,
    /// Força do tiro (0..1) enquanto segura.
    pub charge: Option<f32>,
    /// -1..1: para a esquerda ou para a direita.
    pub wind: f32,
    /// Munição de cada time, na ordem de `WEAPONS`.
    pub ammo: [[u8; WEAPONS.len()]; 2],
    /// Relógio do jogo (ms): para quando o jogo está em pausa.
    pub now: u64,
    /// Quem joga na próxima vez de cada time.
    next: [usize; 2],
    /// Este time joga outra vez depois desta.
    again: [bool; 2],
    /// O ataque desta vez vale o dobro.
    strong: bool,
    prev: Input,
    /// Só vale atirar depois de soltar a tecla do turno passado.
    armed: bool,
    rng: Rng,
}

pub const NAMES: [[&str; MAX_TEAM]; 2] = [["Paçoca", "Pipoca", "Tapioca", "Farofa"], ["Boleto", "Segunda", "Reunião", "Planilha"]];
/// Letras no nome de um Clawd.
pub const MAX_NAME: usize = 10;

impl War {
    /// Guerra com as regras normais.
    #[cfg(test)]
    pub fn new(map: Map, seed: u64) -> War {
        War::with_rules(map, seed, Rules::default())
    }

    /// Guerra nova no mapa. Mesma semente e regras, mesmo jogo (é assim que os dois PCs começam iguais).
    pub fn with_rules(map: Map, seed: u64, rules: Rules) -> War {
        War::on_land(map, warmap::generate(map, seed), seed, rules)
    }

    /// O mesmo, com as janelas `panes` se o mapa for a sua tela.
    pub fn on_desk(map: Map, panes: &[Pane], seed: u64, rules: Rules) -> War {
        if map != Map::Desktop {
            return War::with_rules(map, seed, rules);
        }
        War::on_land(map, warmap::desk_land(seed, panes), seed, rules)
    }

    fn on_land(map: Map, land: Land, seed: u64, rules: Rules) -> War {
        let h = land.h;
        let lift = if rules.twist() == Twist::Light { (map.gravity() * 0.55).max(0.35) } else { map.gravity() };
        let gust = if rules.twist() == Twist::Gale { map.wind().max(0.6) * 1.5 } else { map.wind() };
        let origin = Arc::new(land.clone());
        let world = World { land, sea: h as f32 - SEA, gravity: GRAVITY * lift, gust };
        let mut war = War {
            map,
            rules,
            id: (seed ^ seed >> 32) as u32,
            world,
            origin,
            fighters: Vec::new(),
            shells: Vec::new(),
            crates: Vec::new(),
            props: Vec::new(),
            jet: None,
            drill: None,
            rope: None,
            glide: false,
            throws: 0,
            news: None,
            tally: Tally::default(),
            gale: 0,
            effects: Vec::new(),
            dirty: Vec::new(),
            holes: Vec::new(),
            force: SHOT * lift.sqrt(),
            phase: Phase::Flying,
            retreat: 0,
            gait: moves::Gait::default(),
            fuse: guns::FUSE,
            barrels: 0,
            sea_goal: h as f32 - SEA,
            wild: wild::Wild::default(),
            active: 0,
            turn: 0,
            turn_at: 0,
            weapon: Weapon::Bazooka,
            charge: None,
            wind: 0.0,
            ammo: [rules.ammo(); 2],
            now: 0,
            next: [0; 2],
            again: [false; 2],
            strong: false,
            prev: Input::default(),
            armed: false,
            rng: Rng::new(seed),
        };
        war.place();
        war.scatter();
        war.prepare();
        let first = usize::from(war.rng.chance(0.5));
        war.active = rules.team() * first;
        war.next[first] = 1 % rules.team();
        war.begin_turn();
        war
    }

    /// Os nomes que o dono do time escolheu; o que faltar fica como está.
    pub fn rename(&mut self, team: usize, names: &[String]) {
        let mine = self.fighters.iter_mut().filter(|f| f.team == team);
        for (f, name) in mine.zip(names).filter(|(_, n)| !n.trim().is_empty()) {
            f.name = name.trim().chars().take(MAX_NAME).collect();
        }
    }

    /// Põe os times no campo.
    fn place(&mut self) {
        let size = self.rules.team();
        let n = size * 2;
        let w = self.world.land.w as f32;
        let swap = usize::from(self.rng.chance(0.5));
        // uma faixa do campo para cada um, alternando os times
        let (start, wide) = (w * 0.05, w * 0.9 / n as f32);
        let lanes: Vec<(f32, f32)> = (0..n)
            .map(|i| {
                let slot = (i % size * 2 + (i / size + swap) % 2) as f32;
                (start + wide * (slot + 0.1), start + wide * (slot + 0.9))
            })
            .collect();
        let spots = self.starts(&lanes);
        for (i, spot) in spots.into_iter().enumerate() {
            // (faixa sem lugar bom: cai de paraquedas na primeira terra que tiver)
            let (x, y) = spot.unwrap_or_else(|| {
                let (a, b) = lanes[i];
                (a as i32..b as i32).find_map(|x| self.standing(x as f32).last().map(|y| (x as f32, *y))).unwrap_or(((a + b) / 2.0, HEADROOM))
            });
            self.fighters.push(Fighter {
                team: i / size,
                name: NAMES[i / size][i % size].to_string(),
                x,
                y,
                vx: 0.0,
                vy: 0.0,
                grounded: false,
                dir: if x < w / 2.0 { 1.0 } else { -1.0 },
                hp: self.rules.hp(),
                alive: true,
                aim: 35.0,
                walking: false,
                mark: None,
                hurt_until: 0,
                flip_at: None,
                landed_at: 0,
                double: false,
                shield: 0,
            });
        }
    }

    /// Espalha as minas e os barris, longe de quem acabou de nascer.
    fn scatter(&mut self) {
        let w = self.world.land.w as f32;
        let more = (self.world.land.w / 480 - 2).max(0) as usize;
        let mines = MINES + more;
        for i in 0..mines + BARRELS + more {
            let thing = if i < mines { Thing::Mine } else { Thing::Barrel };
            for _ in 0..30 {
                let x = (w * (0.05 + 0.9 * self.rng.next())).round();
                let tops = self.standing(x);
                if tops.is_empty() {
                    continue;
                }
                let y = tops[((self.rng.next() * tops.len() as f32) as usize).min(tops.len() - 1)];
                let near = |ox: f32, oy: f32, d: f32| (ox - x).hypot(oy - y) < d;
                if !self.fighters.iter().any(|f| near(f.x, f.y, 44.0)) && !self.props.iter().any(|p| near(p.x, p.y, 40.0)) {
                    self.props.push(Prop { thing, x, y, vy: 0.0, fuse: None });
                    break;
                }
            }
        }
    }

    /// Alturas onde dá para ficar em pé na coluna `x`.
    fn standing(&self, x: f32) -> Vec<f32> {
        (HEADROOM as i32..self.world.sea as i32 - 3)
            .map(|y| y as f32)
            .filter(|&y| self.world.support(x, y) && !self.world.blocked(x, y))
            .collect()
    }

    /// O rei deste time, se a regra vale.
    pub fn king(&self, team: usize) -> Option<usize> {
        (self.rules.twist() == Twist::King).then(|| team * self.rules.team())
    }

    pub fn alive(&self, team: usize) -> usize {
        self.fighters.iter().filter(|f| f.team == team && f.alive).count()
    }

    pub fn team_hp(&self, team: usize) -> i32 {
        self.fighters.iter().filter(|f| f.team == team && f.alive).map(|f| f.hp).sum()
    }

    pub fn acting(&self) -> &Fighter {
        &self.fighters[self.active]
    }

    /// O resultado já ficou tempo bastante na tela?
    pub fn finished(&self) -> Option<Option<usize>> {
        match self.phase {
            Phase::Over { winner, at } if self.now >= at + END_MS => Some(winner),
            _ => None,
        }
    }

    pub fn tide(&self) -> bool {
        self.turn >= self.rules.tide_turn(self.map)
    }

    fn begin_turn(&mut self) {
        self.turn += 1;
        self.turn_at = self.now;
        let wind = (self.rng.next() * 2.0 - 1.0).clamp(-1.0, 1.0);
        if self.gale > 0 {
            self.gale -= 1;
        } else {
            self.wind = wind;
        }
        self.throws = 0;
        self.gait = moves::Gait::default();
        self.drop_tools();
        self.glide = false;
        self.tally = Tally::start(self);
        self.weapon = Weapon::Bazooka;
        self.charge = None;
        (self.fuse, self.barrels) = (guns::FUSE, 0);
        self.armed = false;
        self.strong = false;
        self.phase = Phase::Turn { until: self.now + self.rules.turn_ms() };
        self.raise_tide();
        if self.turn > 1 && self.crates.len() < MAX_CRATES && self.rng.chance(CRATE_CHANCE) {
            self.drop_crate();
        }
        if self.crates.len() < MAX_CRATES {
            self.bait();
        }
    }

    /// Uma caixa desce onde tem chão.
    fn drop_crate(&mut self) {
        let loot = self.loot();
        for _ in 0..20 {
            let x = (self.world.land.w as f32 * (0.06 + 0.88 * self.rng.next())).round();
            let tops = self.standing(x);
            if !tops.is_empty() {
                // na caverna ela sai do teto daquele andar
                let y = tops[((self.rng.next() * tops.len() as f32) as usize).min(tops.len() - 1)] as i32;
                let roof = (0..y - 2).rev().find(|&k| self.world.land.at(x as i32, k)).map_or(0, |k| k + 1);
                self.crates.push(Crate { x, y: roof as f32, loot, grounded: false });
                return;
            }
        }
    }

    /// O que vem numa caixa.
    fn loot(&mut self) -> Loot {
        let scarce: Vec<Weapon> = WEAPONS.into_iter().filter(|w| AMMO[w.slot()] != ENDLESS && self.rules.allows(*w) && self.works(*w)).collect();
        if self.rng.chance(0.5) || scarce.is_empty() {
            self.treat()
        } else {
            let total: f32 = scarce.iter().map(|w| f32::from(LOOT[w.slot()])).sum();
            let mut left = self.rng.next() * total;
            let pick = scarce.iter().find(|w| {
                left -= f32::from(LOOT[w.slot()]);
                left < 0.0
            });
            Loot::Weapon(*pick.unwrap_or(&scarce[0]))
        }
    }

    /// As caixas descem, afundam ou vão para quem encostar.
    fn move_crates(&mut self) {
        let mut i = 0;
        while i < self.crates.len() {
            let c = &mut self.crates[i];
            c.grounded = self.world.support(c.x, c.y);
            if c.grounded {
                c.y = c.y.round();
            } else {
                c.y = (c.y + PARACHUTE * DT).min(c.y.floor() + 1.0);
            }
            let c = *c;
            if c.y >= self.world.sea + 2.0 {
                self.crates.remove(i);
                self.effect(Fx::Splash, c.x, self.world.sea);
                continue;
            }
            let near = |f: &Fighter| f.alive && f.hp > 0 && (f.x - c.x).abs() <= 9.0 && (f.y - c.y).abs() <= 10.0;
            if let Some(who) = self.fighters.iter().position(near) {
                let f = &mut self.fighters[who];
                match c.loot {
                    Loot::Health => f.hp = (f.hp + HEAL).min(self.rules.hp()),
                    Loot::Weapon(w) => {
                        let n = &mut self.ammo[f.team][w.slot()];
                        *n = n.saturating_add(1).min(9);
                    }
                    Loot::Boost(b) => self.boost(who, b),
                }
                self.crates.remove(i);
                self.effect(Fx::Got(c.loot), c.x, c.y - 16.0);
                continue;
            }
            i += 1;
        }
    }

    pub fn has(&self, team: usize, w: Weapon) -> bool {
        let spare = w == Weapon::Rope && self.throws > 0 && team == self.acting().team;
        (self.ammo[team][w.slot()] > 0 || spare || (w == Weapon::Shotgun && self.half_done())) && self.works(w) && !self.locked(w)
    }

    /// Serve neste mapa? Na caverna nada cai do céu, e na lua não venta.
    fn works(&self, w: Weapon) -> bool {
        match w {
            Weapon::Strike => !self.map.roofed(),
            Weapon::Fan => self.world.windy(),
            _ => true,
        }
    }

    /// As minas e os barris caem junto com o chão; a mina apita quando alguém chega perto.
    fn move_props(&mut self) {
        let mut i = 0;
        while i < self.props.len() {
            let mut p = self.props[i];
            if p.thing == Thing::Spike {
                if self.drop_spike(&mut p) {
                    self.props[i] = p;
                    i += 1;
                } else {
                    self.props.remove(i);
                }
                continue;
            }
            if self.world.support(p.x, p.y) {
                p.vy = 0.0;
                p.y = p.y.round();
            } else {
                p.vy = (p.vy + self.world.gravity * DT).min(300.0);
                p.y = (p.y + p.vy * DT).min(p.y.floor() + 5.0);
                // passou do chão: volta para cima dele
                while p.vy > 0.0 && self.world.land.at(p.x as i32, p.y as i32 - 1) {
                    p.y = p.y.floor() - 1.0;
                }
            }
            if p.y >= self.world.sea + 2.0 {
                self.props.remove(i);
                self.effect(Fx::Splash, p.x, self.world.sea);
                continue;
            }
            if p.thing == Thing::Mine {
                p.fuse = match p.fuse {
                    Some(left) => Some(left.saturating_sub(STEP_MS)),
                    None => self.fighters.iter().any(|f| f.alive && (f.x - p.x).abs() < 13.0 && (f.y - p.y).abs() < 11.0).then_some(MINE_MS),
                };
            }
            if p.fuse == Some(0) {
                self.props.remove(i);
                self.explode(p.x, p.y - 2.0, 17.0, 42.0);
                continue;
            }
            self.props[i] = p;
            i += 1;
        }
    }

    /// Passa a vez para o próximo vivo do outro time, ou acaba.
    fn next_turn(&mut self) {
        let left = [0, 1].map(|t| if self.king(t).is_some_and(|k| !self.fighters[k].alive) { 0 } else { self.alive(t) });
        if left.contains(&0) {
            let winner = match left {
                [0, 0] => None,
                [0, _] => Some(1),
                _ => Some(0),
            };
            self.phase = Phase::Over { winner, at: self.now };
            return;
        }
        let team = self.next_team();
        let size = self.rules.team();
        let pick = (0..size).map(|i| (self.next[team] + i) % size).find(|&i| self.fighters[team * size + i].alive).unwrap_or(0);
        self.next[team] = (pick + 1) % size;
        self.active = team * size + pick;
        self.begin_turn();
    }

    fn settle(&mut self) {
        self.charge = None;
        self.barrels = 0;
        self.drop_tools();
        self.glide = false;
        self.fighters[self.active].walking = false;
        self.phase = Phase::Settle { since: self.now, calm: self.now };
    }

    fn effect(&mut self, fx: Fx, x: f32, y: f32) {
        self.effects.push(Effect { fx, x, y, at: self.now });
    }

    /// Um passo de `STEP_MS`.
    pub fn step(&mut self, input: Input) {
        self.now += STEP_MS;
        let now = self.now;
        self.move_tide();
        self.float_boat();
        self.effects.retain(|e| now < e.at + FX_MS);
        if let Phase::Turn { until } = self.phase {
            self.play(input, until);
        } else if self.phase == Phase::Flying {
            // já atirou: corre!
            self.flee(input);
        }
        self.prev = input;
        for i in 0..self.fighters.len() {
            self.move_fighter(i);
            self.prick(i);
        }
        self.move_shells(input);
        self.move_crates();
        self.move_props();
        match self.phase {
            // caiu na água ou se machucou na própria vez: acabou a vez
            Phase::Turn { .. } if !self.acting().alive || self.acting().hurt_until > now => self.settle(),
            Phase::Flying if self.shells.is_empty() && !self.fleeing() => self.settle(),
            Phase::Settle { since, calm } => self.count_damage(since, calm),
            _ => {}
        }
    }

    /// A vez de alguém: andar, mirar, carregar, atirar.
    fn play(&mut self, input: Input, until: u64) {
        if !input.fire {
            self.armed = true;
        }
        let pressed = input.fire && !self.prev.fire && self.armed;
        if let Some(w) = input.weapon.filter(|_| self.charge.is_none() && !self.half_done()) {
            let team = self.fighters[self.active].team;
            if self.has(team, w) {
                self.weapon = w;
                // granada e dinamite saem até pendurado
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
        if matches!(self.weapon, Weapon::Strike | Weapon::Statue) {
            self.wind_up();
        }
        match self.weapon {
            Weapon::Wall => self.build(x, y),
            Weapon::Undo => self.undo(x, y),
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
        (6.0..self.world.land.w as f32 - 6.0).contains(&x) && y > TALL as f32 && y < self.world.sea - 2.0 && !self.world.blocked(x, y)
    }

    /// Gasta a munição da arma de agora.
    fn spend(&mut self) {
        let left = &mut self.ammo[self.fighters[self.active].team][self.weapon.slot()];
        if *left != ENDLESS {
            *left = left.saturating_sub(1);
        }
    }

    /// Voando com a mochila: para cima sobe, para os lados empurra.
    fn fly_jet(&mut self, input: Input, fuel: f32) {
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
        if self.weapon == Weapon::Grenade {
            s.fuse = self.fuse as u64 * 1000;
        }
        if !f.grounded {
            // pendurado ou voando: sai com o embalo dele
            (s.vx, s.vy) = (s.vx + f.vx, s.vy + f.vy);
        }
        self.shells.push(s);
        self.start_retreat();
    }

    /// O time desistiu: o outro ganha na hora.
    pub fn forfeit(&mut self, team: usize) {
        if !matches!(self.phase, Phase::Over { .. }) {
            self.charge = None;
            self.drop_tools();
            self.shells.clear();
            self.phase = Phase::Over { winner: Some(1 - team), at: self.now };
        }
    }

    /// Espera todo mundo parar; quem zerou a vida explode, um de cada vez.
    fn count_damage(&mut self, since: u64, calm: u64) {
        let late = self.now > since + SETTLE_MAX_MS;
        let moving = self.fighters.iter().any(|f| f.alive && !f.grounded) || self.props.iter().any(|p| p.fuse.is_some() || p.vy > 0.0) || !self.shells.is_empty();
        if moving && !late {
            self.phase = Phase::Settle { since, calm: self.now };
            return;
        }
        if self.now < calm + CALM_MS && !late {
            return;
        }
        if let Some(i) = self.fighters.iter().position(|f| f.alive && f.hp <= 0) {
            let (x, y) = (self.fighters[i].x, self.fighters[i].y - 3.0);
            self.fighters[i].alive = false;
            self.explode(x, y, 10.0, 18.0);
            self.phase = Phase::Settle { since: self.now, calm: self.now };
            return;
        }
        if !std::mem::replace(&mut self.tally.told, true) {
            if let Some(news) = self.judge() {
                self.news = Some(news);
                self.phase = Phase::Settle { since: self.now, calm: self.now + TALK_MS };
                return;
            }
        }
        if !self.surprise() {
            self.next_turn();
        }
    }
}

/* ---------- Computador ---------- */

#[derive(Clone, Copy, Debug)]
struct Plan {
    weapon: Weapon,
    dir: f32,
    aim: f32,
    power: f32,
    score: f32,
    /// Passarinho: com que idade mergulha.
    dive: Option<u64>,
    /// Armas de clicar no mapa.
    target: Option<(f32, f32)>,
    /// Pavio da granada (segundos).
    fuse: u8,
}

impl Plan {
    /// Parado, com a mira de agora.
    fn idle(me: &Fighter) -> Plan {
        Plan { weapon: Weapon::Bazooka, dir: me.dir, aim: me.aim, power: 1.0, score: 1.0, dive: None, target: None, fuse: 0 }
    }
}

/// O computador: testa vários tiros na cabeça, escolhe o melhor e mira com a mão meio torta.
pub struct Bot {
    rng: Rng,
    level: Level,
    turn: u32,
    plan: Option<Plan>,
    /// Andando até quando, para achar uma posição melhor.
    walk_until: u64,
    walks: u8,
    /// Turno em que já pensou em se esconder atrás de uma parede.
    hid: u32,
    /// Manobras que faltam testar, a melhor até agora e a que está fazendo.
    ideas: Vec<Stunt>,
    best: Option<(f32, Stunt)>,
    stunt: Option<Stunt>,
    /// Já mirou de novo para o segundo tiro da espingarda.
    again: bool,
    /// Indo para algum lugar, e quantas vezes já tentou fugir da água nesta vez.
    route: Option<route::Route>,
    climbs: u8,
    /// Subindo um paredão com o mortal.
    scale: Option<moves::Scale>,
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
        if self.climbs < 3 && self.level != Level::Easy && war.on_the_line(me.x, me.y) {
            // o trem passa por aqui no fim desta vez
            self.climbs += 1;
            self.route = route::Route::new(war, 5_000, |x, y| (x - me.x).abs() < 160.0 && !war.on_the_line(x, y));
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
        let (Some(s), Some(plan)) = (war.shells.first(), self.plan) else { return input };
        match s.weapon {
            Weapon::Bird => input.fire = plan.dive.is_some_and(|at| s.age + STEP_MS >= at),
            Weapon::Dynamite | Weapon::Grenade => {
                let me = war.acting();
                let away = -plan.dir;
                if (me.x - s.x).abs() < 60.0 && safe_run(war, me, away, 8.0) {
                    input.right = away > 0.0;
                    input.left = !input.right;
                }
            }
            _ => {}
        }
        input
    }

    /// Vai na direção do inimigo mais perto, pulando o que atrapalha e parando na beirada.
    fn walk(&mut self, war: &War) -> Input {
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
            let mut v = (dmg * force).min(f.hp as f32 + 10.0);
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

    fn think(&mut self, war: &War) -> Option<Plan> {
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
fn land_at(war: &War, f: &Fighter, weapon: Weapon, power: f32) -> Option<(f32, f32)> {
    ends_at(war, shot(f, war.active, weapon, power, war.force))
}

fn ends_at(war: &War, mut s: Shell) -> Option<(f32, f32)> {
    for _ in 0..800 {
        match fly(&war.world, &war.fighters, &mut s, war.wind) {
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
