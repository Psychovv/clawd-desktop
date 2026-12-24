//! Guerra de Clawds: dois times, por turnos, num mapa que quebra.
//!
//! Aqui fica só a regra do jogo, sem Windows nem desenho: o estado da partida (`War`), como ela
//! começa e o passo que chama o resto. Cada assunto tem o seu arquivo em `war/`: as armas (`arms`), o
//! corpo (`body`), os tiros (`shell`), o estrago (`blast`), as coisas do mapa (`things`), a hora de
//! atirar (`trigger`), a passagem da vez (`turns`), o computador (`bot`)… Os terrenos ficam em
//! `warmap` e o desenho em `field`.
//!
//! Medidas em pixels do sprite e segundos (y cresce para baixo). A posição de cada Clawd é o meio
//! dos pés.

mod arms;
mod blast;
mod body;
mod boost;
pub mod boss;
mod bot;
mod breath;
pub mod daily;
mod gadgets;
#[cfg(test)]
mod golden;
mod guns;
mod idol;
mod moves;
mod mull;
mod news;
pub mod reel;
mod rope;
mod route;
mod rules;
mod shell;
mod snake;
mod stunt;
#[cfg(test)]
mod tests;
mod things;
mod tools;
mod train;
mod trigger;
mod turns;
mod visit;
mod wild;

pub use arms::{Weapon, ENDLESS, WEAPONS};
pub use body::{Fighter, World};
pub use boost::{Boost, BOOSTS, SHIELD};
pub use boss::{Boss, Kind, BOSSES};
pub use bot::{Bot, Level};
pub(crate) use breath::toil;
use breath::Breath;
pub use gadgets::{MAX_PROPS, WHISTLE_MS};
pub use guns::{Mark, FUSES};
pub(crate) use moves::{CLING, FLIP_VX, FLIP_VY, REST_MS};
pub use news::{News, Talk};
pub use rope::{Bend, Rope, BENDS};
pub use rules::{Rules, Twist, RULES};
pub use shell::Shell;
pub use idol::{ROUND, TREMBLE};
pub use snake::{Gulp, LONG};
pub use things::{Crate, Loot, Prop, Thing, HEAL};
pub use tools::{BUILD_REACH, UNDO_R, UNDO_REACH};
pub use trigger::JET_FUEL;
pub use wild::{CLOSE, UNDO};

use news::Tally;

use crate::rng::Rng;
use crate::warmap::{self, Land, Map, Pane};
use std::sync::Arc;

/// Passo fixo da simulação (ms).
pub const STEP_MS: u64 = 16;
pub(crate) const DT: f32 = STEP_MS as f32 / 1000.0;
/// Clawds por time, no máximo.
pub const MAX_TEAM: usize = 5;
/// Quanto a faixa do começo do turno fica na tela.
pub const BANNER_MS: u64 = 1600;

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
const AIM_SPEED: f32 = 75.0;
pub const AIM_MIN: f32 = -75.0;
pub const AIM_MAX: f32 = 88.0;
/// Quanto o mar cobre embaixo, no começo.
const SEA: f32 = warmap::SEA as f32;
/// Perto do topo do mapa ninguém nasce.
const HEADROOM: f32 = 24.0;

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
    /// A nuvem da bomba de fedor.
    Gas { r: f32 },
    /// O respiro jogou alguém para o alto.
    Gush,
    /// O escudo segurou isto.
    Block(i32),
    /// Vida que voltou (o vampiro).
    Heal(i32),
    /// Pegou o ídolo de ouro.
    Idol,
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
    /// O chefe, no Chefão em Dupla, e os pedaços dele como alvos para o robô.
    pub boss: Option<Boss>,
    dummies: Vec<Fighter>,
    pub shells: Vec<Shell>,
    pub crates: Vec<Crate>,
    pub props: Vec<Prop>,
    /// Combustível da mochila de quem joga, se ela está ligada (segundos).
    pub jet: Option<f32>,
    /// Furadeira ligada: quanto ainda anda (pixels).
    pub drill: Option<f32>,
    pub rope: Option<Rope>,
    /// As quinas onde a corda dobrou, do gancho para cá.
    pub bends: Vec<Bend>,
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
    /// Onde ele começou a vez.
    from: (f32, f32),
    /// Já gastou o Escolher o Clawd: dá para continuar trocando.
    pub picking: bool,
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

pub const NAMES: [[&str; MAX_TEAM]; 2] = [["Paçoca", "Pipoca", "Tapioca", "Farofa", "Cuscuz"], ["Boleto", "Segunda", "Reunião", "Planilha", "Imposto"]];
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
        War::against(map, land, seed, rules, None)
    }

    /// A guerra pronta; com `boss`, os dois times contra ele.
    fn against(map: Map, land: Land, seed: u64, rules: Rules, boss: Option<(Kind, Level)>) -> War {
        let h = land.h;
        let lift = if rules.twist() == Twist::Light { (map.gravity() * 0.55).max(0.35) } else { map.gravity() };
        let gust = if rules.twist() == Twist::Gale { map.wind().max(0.6) * 1.5 } else { map.wind() };
        let origin = Arc::new(land.clone());
        let world = World { land, sea: h as f32 - SEA, gravity: GRAVITY * lift, gust, bulk: Vec::new() };
        let mut war = War {
            map,
            rules,
            id: (seed ^ seed >> 32) as u32,
            world,
            origin,
            fighters: Vec::new(),
            boss: None,
            dummies: Vec::new(),
            shells: Vec::new(),
            crates: Vec::new(),
            props: Vec::new(),
            jet: None,
            drill: None,
            rope: None,
            bends: Vec::new(),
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
            from: (0.0, 0.0),
            picking: false,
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
        if let Some((kind, level)) = boss {
            war.wake_boss(kind, level);
        }
        war.place();
        war.scatter();
        war.prepare();
        let first = usize::from(war.rng.chance(0.5));
        war.active = rules.team() * first;
        war.next[first] = 1 % rules.team();
        war.begin_turn();
        war.scheme();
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
        let (start, end) = self.arena();
        let wide = if self.boss.is_some() { (end - start) / n as f32 } else { w * 0.9 / n as f32 };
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
                poison: 0,
                gulp: None,
            });
        }
    }

    /// Alturas onde dá para ficar em pé na coluna `x`.
    fn standing(&self, x: f32) -> Vec<f32> {
        toil(2 * self.world.sea.max(0.0) as u32);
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
        self.move_boss();
        match self.phase {
            // caiu na água ou se machucou na própria vez: acabou a vez
            Phase::Turn { .. } if !self.acting().alive || self.acting().hurt_until > now => self.settle(),
            Phase::Flying if self.shells.is_empty() && !self.fleeing() && !self.boss_busy() => self.settle(),
            Phase::Settle { since, calm } => self.count_damage(since, calm),
            _ => {}
        }
    }
}
