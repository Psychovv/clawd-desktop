//! Guerra de Clawds: dois times, por turnos, num mapa que quebra.
//!
//! Aqui fica só a regra do jogo, sem Windows nem desenho: os pulos, o vento, as armas, as
//! explosões, as minas, os turnos, a maré e o computador. Os terrenos ficam em `warmap` e o
//! desenho em `field`. As regras da partida, as notícias e as ferramentas (corda, furadeira…) ficam
//! em `war/`.
//!
//! Medidas em pixels do sprite e segundos (y cresce para baixo). A posição de cada Clawd é o meio
//! dos pés.

pub mod daily;
mod guns;
mod moves;
mod news;
mod rules;
mod stunt;
mod tools;

pub use guns::{Mark, FUSES};
pub use news::{News, Talk};
pub use rules::{Rules, RULES};
pub use tools::Rope;

use news::Tally;
use stunt::Stunt;

use crate::geom::clamp;
use crate::rng::Rng;
use crate::warmap::{self, Land, Map};

/// Passo fixo da simulação (ms).
pub const STEP_MS: u64 = 16;
const DT: f32 = STEP_MS as f32 / 1000.0;
/// Clawds por time, no máximo.
pub const MAX_TEAM: usize = 4;
/// Quanto a faixa do começo do turno fica na tela.
pub const BANNER_MS: u64 = 1600;
/// Resultado na tela antes de acabar.
const END_MS: u64 = 5000;
/// Depois de tudo parar, quanto espera até o próximo turno.
const CALM_MS: u64 = 700;
/// E um pouco mais quando alguém tem algo a dizer.
const TALK_MS: u64 = 600;
/// Ninguém para quieto por esse tempo: segue o jogo assim mesmo.
const SETTLE_MAX_MS: u64 = 9000;

const GRAVITY: f32 = 320.0;
const JUMP_VX: f32 = 62.0;
const JUMP_VY: f32 = 138.0;
/// Degrau que dá para subir ou descer andando.
const STEP_UP: i32 = 4;
/// Meia largura e altura do corpo.
pub const HALF: i32 = 4;
pub const TALL: i32 = 9;
/// Cair mais rápido que isso machuca.
const SAFE_FALL: f32 = 250.0;
/// Força cheia de quem atira.
const SHOT: f32 = 500.0;
const CHARGE_MS: f32 = 1300.0;
const AIM_SPEED: f32 = 75.0;
pub const AIM_MIN: f32 = -75.0;
pub const AIM_MAX: f32 = 88.0;
/// Pavio do gatinho e da dinamite.
const CAT_MS: u64 = 6000;
const DYNAMITE_MS: u64 = 4000;
/// Mergulho do passarinho.
const DIVE: f32 = 330.0;
/// Caixas: chance por turno, quantas ao mesmo tempo, descida e quanto cura.
const CRATE_CHANCE: f32 = 0.45;
const MAX_CRATES: usize = 3;
const PARACHUTE: f32 = 48.0;
pub const HEAL: i32 = 30;
/// Alcance do empurrão.
const REACH: f32 = 17.0;
/// Quanto o mar cobre embaixo, no começo.
const SEA: f32 = 12.0;
/// Mochila a jato: segundos de combustível.
pub const JET_FUEL: f32 = 3.2;
/// Quantas batidas a estátua dá antes de sumir.
const STATUE_HITS: u8 = 9;
/// Minas e barris por mapa.
const MINES: usize = 4;
const BARRELS: usize = 4;
/// A mina apita antes de explodir.
const MINE_MS: u64 = 1300;
/// Perto do topo do mapa ninguém nasce.
const HEADROOM: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weapon {
    Bazooka,
    Grenade,
    Shove,
    /// Gatinho-bomba: sai andando, pula e explode. Um por time.
    Cat,
    /// Passarinho: voa mais longe e mergulha reto quando você aperta de novo.
    Bird,
    /// Bomba tripla: explode e solta três pedaços.
    Triple,
    /// Dinamite: cai no pé; dá tempo de sair correndo.
    Dynamite,
    /// Ataque aéreo: clique onde e caem cinco bombas.
    Strike,
    /// Teleporte: clique para onde ir.
    Teleport,
    /// Mochila a jato: voa enquanto tiver combustível, e a vez continua.
    Jet,
    /// Estátua de concreto: cai do céu e vai quebrando tudo até o mar. Só em caixa.
    Statue,
    /// Parede de pedra, para se esconder ou fazer ponte. A vez continua.
    Wall,
    /// Furadeira: abre um túnel na direção da mira. A vez continua.
    Drill,
    /// Ventilador: escolhe o vento desta vez e das próximas. A vez continua.
    Fan,
    /// Corda: prende onde a mira aponta e balança. A vez continua.
    Rope,
    /// Espingarda: tiro reto, sem vento nem curva. Dois por vez.
    Shotgun,
    /// Pedaço da bomba tripla (não se escolhe).
    Shard,
    /// Bomba do ataque aéreo (não se escolhe).
    Bomb,
}

/// As que dá para escolher, na ordem das teclas.
pub const WEAPONS: [Weapon; 16] = [
    Weapon::Bazooka,
    Weapon::Grenade,
    Weapon::Shove,
    Weapon::Cat,
    Weapon::Bird,
    Weapon::Triple,
    Weapon::Dynamite,
    Weapon::Strike,
    Weapon::Teleport,
    Weapon::Jet,
    Weapon::Statue,
    Weapon::Wall,
    Weapon::Drill,
    Weapon::Fan,
    Weapon::Rope,
    Weapon::Shotgun,
];
/// Números na rede das que não se escolhem.
const SHARD: u8 = WEAPONS.len() as u8;
const BOMB: u8 = SHARD + 1;
/// Munição que não acaba.
pub const ENDLESS: u8 = u8::MAX;
/// Com quanto de cada arma um time começa.
const AMMO: [u8; WEAPONS.len()] = [ENDLESS, ENDLESS, ENDLESS, 1, 2, 1, 1, 1, 2, 2, 0, 2, 2, 1, 3, 2];

impl Weapon {
    pub fn name(self) -> &'static str {
        match self {
            Weapon::Bazooka => "Bazuca",
            Weapon::Grenade => "Granada",
            Weapon::Shove => "Empurrão",
            Weapon::Cat => "Gatinho-bomba",
            Weapon::Bird => "Passarinho",
            Weapon::Triple | Weapon::Shard => "Bomba tripla",
            Weapon::Dynamite => "Dinamite",
            Weapon::Strike | Weapon::Bomb => "Ataque aéreo",
            Weapon::Teleport => "Teleporte",
            Weapon::Jet => "Mochila a jato",
            Weapon::Statue => "Estátua de concreto",
            Weapon::Wall => "Parede",
            Weapon::Drill => "Furadeira",
            Weapon::Fan => "Ventilador",
            Weapon::Rope => "Corda",
            Weapon::Shotgun => "Espingarda",
        }
    }

    /// Como usar, em poucas palavras (no menu de armas).
    pub fn about(self) -> &'static str {
        match self {
            Weapon::Bazooka => "segure para dar força; o vento empurra",
            Weapon::Grenade => "quica; a roda do mouse (ou 2) muda o pavio",
            Weapon::Shove => "joga longe quem está colado",
            Weapon::Cat => "corre até o inimigo; Espaço explode",
            Weapon::Bird => "Espaço no ar faz ele mergulhar",
            Weapon::Triple | Weapon::Shard => "explode e solta mais três",
            Weapon::Dynamite => "solta no pé: corra!",
            Weapon::Strike | Weapon::Bomb => "clique onde caem as bombas",
            Weapon::Teleport => "clique para onde ir",
            Weapon::Jet => "W sobe, A/D para os lados",
            Weapon::Statue => "clique: cai do céu quebrando tudo",
            Weapon::Wall => "clique perto de você; a vez continua",
            Weapon::Drill => "abre um túnel para onde você mira",
            Weapon::Fan => "segure: escolhe o vento de 3 vezes",
            Weapon::Rope => "prende e balança; Espaço ou Enter solta",
            Weapon::Shotgun => "tiro reto, sem vento; são dois por vez",
        }
    }

    /// (raio do buraco, dano no meio)
    fn blast(self) -> (f32, f32) {
        match self {
            Weapon::Bazooka => (15.0, 50.0),
            Weapon::Grenade => (17.0, 50.0),
            Weapon::Shove => (0.0, 20.0),
            Weapon::Cat => (18.0, 55.0),
            Weapon::Bird => (16.0, 50.0),
            Weapon::Triple => (12.0, 30.0),
            Weapon::Shard => (11.0, 22.0),
            Weapon::Dynamite => (26.0, 75.0),
            Weapon::Strike | Weapon::Bomb => (14.0, 28.0),
            Weapon::Statue => (24.0, 60.0),
            Weapon::Teleport | Weapon::Jet | Weapon::Wall | Weapon::Drill | Weapon::Fan | Weapon::Rope | Weapon::Shotgun => (0.0, 0.0),
        }
    }

    /// Segura para dar força.
    pub fn charges(self) -> bool {
        matches!(self, Weapon::Bazooka | Weapon::Grenade | Weapon::Bird | Weapon::Triple | Weapon::Fan)
    }

    /// Número da arma na rede.
    pub fn code(self) -> u8 {
        match self {
            Weapon::Shard => SHARD,
            Weapon::Bomb => BOMB,
            w => w.slot() as u8,
        }
    }

    pub fn from_code(n: u64) -> Weapon {
        WEAPONS.get(n as usize).copied().unwrap_or(if n == BOMB as u64 { Weapon::Bomb } else { Weapon::Shard })
    }

    /// Precisa de um lugar no mapa (o do mouse).
    pub fn targets(self) -> bool {
        matches!(self, Weapon::Strike | Weapon::Teleport | Weapon::Statue | Weapon::Wall)
    }

    /// Explode no que encostar.
    fn on_contact(self) -> bool {
        matches!(self, Weapon::Bazooka | Weapon::Bird | Weapon::Triple | Weapon::Shard | Weapon::Bomb | Weapon::Statue)
    }

    fn slot(self) -> usize {
        WEAPONS.iter().position(|&w| w == self).unwrap_or(0)
    }
}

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

/// A terra, a água e a gravidade.
#[derive(Clone)]
pub struct World {
    pub land: Land,
    /// Linha da água.
    pub sea: f32,
    gravity: f32,
    /// Quanto o vento empurra neste mapa.
    gust: f32,
}

impl World {
    /// Tem terra dentro do corpo com os pés em (x, y)?
    fn blocked(&self, x: f32, y: f32) -> bool {
        let (x, y) = (x.round() as i32, y.round() as i32);
        (y - TALL..y).any(|cy| (x - HALF..=x + HALF).any(|cx| self.land.at(cx, cy)))
    }

    /// Tem chão logo embaixo dos pés?
    fn support(&self, x: f32, y: f32) -> bool {
        let (xi, yi) = (x.round() as i32, y.round() as i32);
        (xi - HALF..=xi + HALF).any(|cx| self.land.at(cx, yi))
    }

    fn outside(&self, x: f32, y: f32) -> bool {
        y >= self.sea || x < -40.0 || x > self.land.w as f32 + 40.0
    }
}

#[derive(Clone, Debug)]
pub struct Fighter {
    pub team: usize,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub grounded: bool,
    /// 1 = olhando para a direita, -1 = para a esquerda.
    pub dir: f32,
    pub hp: i32,
    pub alive: bool,
    /// Ângulo da mira em graus (para cima é positivo).
    pub aim: f32,
    pub walking: bool,
    /// Levou pancada até quando (ms do jogo).
    pub hurt_until: u64,
    /// Dando um mortal desde quando, e quando tocou o chão (para o desenho).
    pub flip_at: Option<u64>,
    pub landed_at: u64,
    /// O último tiro dele, para acertar o próximo.
    pub mark: Option<Mark>,
}

impl Fighter {
    /// Meio do corpo.
    pub fn center(&self) -> (f32, f32) {
        (self.x, self.y - TALL as f32 / 2.0)
    }

    pub fn aim_dir(&self) -> (f32, f32) {
        let a = self.aim.to_radians();
        (a.cos() * self.dir, -a.sin())
    }

    /// De onde sai o tiro.
    pub fn muzzle(&self) -> (f32, f32) {
        let (cx, cy) = self.center();
        let (dx, dy) = self.aim_dir();
        (cx + dx * 7.0, cy + dy * 7.0)
    }
}

#[derive(Clone, Debug)]
pub struct Shell {
    pub weapon: Weapon,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// Há quanto tempo saiu (ms).
    pub age: u64,
    pub owner: usize,
    /// Passarinho mergulhando.
    pub dive: bool,
    pub grounded: bool,
    /// Quantas vezes já bateu (estátua).
    pub hits: u8,
    /// Com que idade explode, se for de pavio (ms).
    pub fuse: u64,
}

/// Coisas do mapa que explodem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    /// Explode quando uma explosão pega nele.
    Barrel,
    /// Apita quando alguém chega perto e explode logo depois.
    Mine,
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

impl Shell {
    fn new(weapon: Weapon, x: f32, owner: usize) -> Shell {
        Shell { weapon, x, y: 0.0, vx: 0.0, vy: 0.0, age: 0, owner, dive: false, grounded: false, hits: 0, fuse: if weapon == Weapon::Dynamite { DYNAMITE_MS } else { guns::FUSE as u64 * 1000 } }
    }

    fn dive(&mut self) {
        if !self.dive {
            self.dive = true;
            self.vx = 0.0;
            self.vy = DIVE;
        }
    }
}

/// Como acabou o passo de um tiro.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Flight {
    On,
    Boom,
    Gone,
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
}

#[derive(Clone, Copy, Debug)]
pub struct Effect {
    pub fx: Fx,
    pub x: f32,
    pub y: f32,
    pub at: u64,
}

pub const FX_MS: u64 = 1100;

/// Coisas que fazem barulho.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Noise {
    Shot,
    Boom,
    Splash,
    Pick,
    Over,
}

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
    pub world: World,
    pub fighters: Vec<Fighter>,
    pub shells: Vec<Shell>,
    pub crates: Vec<Crate>,
    pub props: Vec<Prop>,
    /// Combustível da mochila de quem joga, se ela está ligada (segundos).
    pub jet: Option<f32>,
    /// Furadeira ligada: quanto ainda anda (pixels).
    pub drill: Option<f32>,
    pub rope: Option<Rope>,
    /// Quantas vezes ainda dá para lançar a corda que já foi gasta nesta vez.
    pub throws: u8,
    /// O que aconteceu na última vez.
    pub news: Option<News>,
    tally: Tally,
    /// Por mais quantas vezes o vento do ventilador fica.
    gale: u8,
    pub effects: Vec<Effect>,
    pub noises: Vec<Noise>,
    pub dirty: Vec<Dirty>,
    /// Tudo o que mudou na terra até agora (x, y, raio do buraco; negativo: parede): é assim que ela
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
        let land = warmap::generate(map, seed);
        let h = land.h;
        let world = World { land, sea: h as f32 - SEA, gravity: GRAVITY * map.gravity(), gust: map.wind() };
        let mut war = War {
            map,
            rules,
            world,
            fighters: Vec::new(),
            shells: Vec::new(),
            crates: Vec::new(),
            props: Vec::new(),
            jet: None,
            drill: None,
            rope: None,
            throws: 0,
            news: None,
            tally: Tally::default(),
            gale: 0,
            effects: Vec::new(),
            noises: Vec::new(),
            dirty: Vec::new(),
            holes: Vec::new(),
            force: SHOT * map.gravity().sqrt(),
            phase: Phase::Flying,
            retreat: 0,
            gait: moves::Gait::default(),
            fuse: guns::FUSE,
            barrels: 0,
            sea_goal: h as f32 - SEA,
            active: 0,
            turn: 0,
            turn_at: 0,
            weapon: Weapon::Bazooka,
            charge: None,
            wind: 0.0,
            ammo: [rules.ammo(); 2],
            now: 0,
            next: [0; 2],
            prev: Input::default(),
            armed: false,
            rng: Rng::new(seed),
        };
        war.place();
        war.scatter();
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

    /// Espalha os times pelo campo, misturados e longe um do outro.
    fn place(&mut self) {
        let size = self.rules.team();
        let n = size * 2;
        let w = self.world.land.w as f32;
        let swap = usize::from(self.rng.chance(0.5));
        for i in 0..n {
            // uma faixa do campo para cada um, alternando os times
            let slot = (i % size * 2 + (i / size + swap) % 2) as f32;
            let (start, lane) = (w * 0.06, w * 0.88 / n as f32);
            let mut spot = None;
            for try_ in 0..60 {
                let x = (start + lane * (slot + 0.1 + 0.8 * self.rng.next())).round();
                let tops = self.standing(x);
                if !tops.is_empty() {
                    let pick = ((self.rng.next() * tops.len() as f32) as usize).min(tops.len() - 1);
                    spot = Some((x, tops[pick]));
                    // evita nascer na beirinha da água
                    if try_ > 45 || (self.world.support(x - 7.0, tops[pick]) && self.world.support(x + 7.0, tops[pick])) {
                        break;
                    }
                }
            }
            let (x, y) = spot.unwrap_or((start + lane * (slot + 0.5), 20.0));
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
            });
        }
    }

    /// Espalha as minas e os barris, longe de quem acabou de nascer.
    fn scatter(&mut self) {
        let w = self.world.land.w as f32;
        for i in 0..MINES + BARRELS {
            let thing = if i < MINES { Thing::Mine } else { Thing::Barrel };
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
        self.drop_tools();
        self.tally = Tally::start(self);
        self.weapon = Weapon::Bazooka;
        self.charge = None;
        (self.fuse, self.barrels) = (guns::FUSE, 0);
        self.armed = false;
        self.phase = Phase::Turn { until: self.now + self.rules.turn_ms() };
        self.raise_tide();
        if self.turn > 1 && self.crates.len() < MAX_CRATES && self.rng.chance(CRATE_CHANCE) {
            self.drop_crate();
        }
    }

    /// Uma caixa desce onde tem chão.
    fn drop_crate(&mut self) {
        let scarce: Vec<Weapon> = WEAPONS.into_iter().filter(|w| AMMO[w.slot()] != ENDLESS && self.rules.allows(*w) && self.works(*w)).collect();
        let loot = if self.rng.chance(0.4) || scarce.is_empty() {
            Loot::Health
        } else {
            let mut pick = || scarce[((self.rng.next() * scarce.len() as f32) as usize).min(scarce.len() - 1)];
            // a estátua é rara: só se sair duas vezes seguidas
            Loot::Weapon(if pick() == Weapon::Statue { pick() } else { pick() })
        };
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
                self.noises.push(Noise::Splash);
                continue;
            }
            let near = |f: &Fighter| f.alive && f.hp > 0 && (f.x - c.x).abs() <= 9.0 && (f.y - c.y).abs() <= 10.0;
            if let Some(f) = self.fighters.iter_mut().find(|f| near(f)) {
                match c.loot {
                    Loot::Health => f.hp = (f.hp + HEAL).min(self.rules.hp()),
                    Loot::Weapon(w) => {
                        let n = &mut self.ammo[f.team][w.slot()];
                        *n = n.saturating_add(1).min(9);
                    }
                }
                self.crates.remove(i);
                self.effect(Fx::Got(c.loot), c.x, c.y - 16.0);
                self.noises.push(Noise::Pick);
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
            Weapon::Fan => self.map.wind() > 0.0,
            _ => true,
        }
    }

    /// As minas e os barris caem junto com o chão; a mina apita quando alguém chega perto.
    fn move_props(&mut self) {
        let mut i = 0;
        while i < self.props.len() {
            let mut p = self.props[i];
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
                self.noises.push(Noise::Splash);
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
        let left = [self.alive(0), self.alive(1)];
        if left.contains(&0) {
            let winner = match left {
                [0, 0] => None,
                [0, _] => Some(1),
                _ => Some(0),
            };
            self.phase = Phase::Over { winner, at: self.now };
            self.noises.push(Noise::Over);
            return;
        }
        let team = 1 - self.fighters[self.active].team;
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
        } else if pressed && (self.fighters[self.active].grounded || self.can_drop()) && self.has(self.fighters[self.active].team, self.weapon) {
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
        self.noises.push(Noise::Shot);
        self.tally.fired |= matches!(self.weapon, Weapon::Strike | Weapon::Statue);
        match self.weapon {
            Weapon::Wall => self.build(x, y),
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
        self.noises.push(Noise::Shot);
        let i = self.active;
        let f = self.fighters[i].clone();
        if self.weapon == Weapon::Rope {
            self.throw_rope();
            return;
        }
        if self.weapon == Weapon::Shotgun {
            self.blast_gun();
            return;
        }
        if self.weapon == Weapon::Shove {
            self.tally.fired = true;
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
            _ => self.tally.fired = true,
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

    /// Empurra quem estiver colado na frente (amigo também!).
    fn shove(&mut self, i: usize) {
        let me = self.fighters[i].clone();
        let (dx, dy) = me.aim_dir();
        self.effect(Fx::Puff, me.x + me.dir * 9.0, me.y - 5.0);
        let hits: Vec<usize> = (0..self.fighters.len()).filter(|&j| j != i && in_reach(&me, &self.fighters[j])).collect();
        for j in hits {
            let f = &mut self.fighters[j];
            f.vx = dx * 90.0 + me.dir * 90.0;
            f.vy = (dy * 130.0 - 60.0).min(-70.0);
            f.grounded = false;
            self.hurt(j, Weapon::Shove.blast().1 as i32);
        }
    }

    fn hurt(&mut self, i: usize, dmg: i32) {
        if dmg <= 0 || !self.fighters[i].alive {
            return;
        }
        let f = &mut self.fighters[i];
        f.hp = (f.hp - dmg).max(0);
        f.hurt_until = self.now + 700;
        let (x, y) = (f.x, f.y - 16.0);
        self.effect(Fx::Damage(dmg), x, y);
    }

    /// Abre um buraco na terra (raio negativo: põe uma parede).
    pub fn dig(&mut self, x: f32, y: f32, r: f32) {
        let e = if r < 0.0 {
            self.world.land.wall(x, y);
            warmap::WALL_H
        } else {
            self.world.land.carve(x, y, r);
            r as i32 + 5
        };
        self.dirty.push((x as i32 - e, y as i32 - e, x as i32 + e, y as i32 + e));
        self.holes.push((x, y, r));
    }

    /// O time desistiu: o outro ganha na hora.
    pub fn forfeit(&mut self, team: usize) {
        if !matches!(self.phase, Phase::Over { .. }) {
            self.charge = None;
            self.drop_tools();
            self.shells.clear();
            self.phase = Phase::Over { winner: Some(1 - team), at: self.now };
            self.noises.push(Noise::Over);
        }
    }

    fn explode(&mut self, x: f32, y: f32, r: f32, dmg: f32) {
        // arredonda como na rede, para o buraco sair igual nos dois PCs
        let q = |v: f32| (v * 10.0).round() / 10.0;
        self.dig(q(x), q(y), q(r));
        self.effect(Fx::Boom { r }, x, y);
        self.noises.push(Noise::Boom);
        for i in 0..self.fighters.len() {
            let f = &mut self.fighters[i];
            let Some((force, dx, dy)) = blast_on(f, x, y, r).filter(|_| f.alive) else { continue };
            f.vx += dx * 230.0 * force;
            f.vy += dy * 200.0 * force - 90.0 * force;
            f.grounded = false;
            f.walking = false;
            self.hurt(i, (dmg * force).round() as i32);
        }
        self.chain(x, y, r);
    }

    /// Minas, barris e caixas atingidos vão junto.
    fn chain(&mut self, x: f32, y: f32, r: f32) {
        while let Some(i) = self.props.iter().position(|p| (p.x - x).hypot(p.y - 4.0 - y) < r + 5.0) {
            let p = self.props.remove(i);
            let (r, dmg) = if p.thing == Thing::Barrel { (22.0, 48.0) } else { (17.0, 42.0) };
            self.explode(p.x, p.y - 3.0, r, dmg);
        }
        while let Some(i) = self.crates.iter().position(|c| (c.x - x).hypot(c.y - 4.0 - y) < r + 4.0) {
            let c = self.crates.remove(i);
            self.explode(c.x, c.y - 4.0, 12.0, 25.0);
        }
    }

    fn drown(&mut self, i: usize) {
        if self.fighters[i].grounded {
            // foi a maré: não é obra de quem está jogando
            self.tally.spare(i);
        }
        self.tally.wet.push(i);
        let sea = self.world.sea;
        let f = &mut self.fighters[i];
        f.alive = false;
        f.hp = 0;
        f.walking = false;
        let x = clamp(f.x, 0.0, self.world.land.w as f32);
        self.effect(Fx::Splash, x, sea);
        self.noises.push(Noise::Splash);
    }

    fn move_fighter(&mut self, i: usize) {
        if !self.fighters[i].alive {
            return;
        }
        let f = &mut self.fighters[i];
        if f.grounded {
            if self.world.support(f.x, f.y) {
                if f.y >= self.world.sea + 2.0 {
                    self.drown(i);
                }
                return;
            }
            f.grounded = false;
            f.vx = 0.0;
            f.vy = 0.0;
        }
        f.vy = (f.vy + self.world.gravity * DT).min(520.0);
        let steps = ((f.vx.abs().max(f.vy.abs()) * DT).ceil() as i32).max(1);
        let (sx, sy) = (f.vx * DT / steps as f32, f.vy * DT / steps as f32);
        let mut crash = 0.0;
        for _ in 0..steps {
            if f.vx != 0.0 {
                if self.world.blocked(f.x + sx, f.y) && !self.world.blocked(f.x, f.y) {
                    // quem está pulando guarda o embalo: passou da quina, sobe
                    if i != self.active || f.vy > moves::CLING {
                        f.vx = 0.0;
                    }
                } else {
                    f.x += sx;
                }
            }
            let y = f.y + sy;
            if f.vy < 0.0 {
                if self.world.blocked(f.x, y) && !self.world.blocked(f.x, f.y) {
                    f.vy = 0.0;
                    break;
                }
                f.y = y;
                continue;
            }
            if self.world.blocked(f.x, y) || self.world.support(f.x, y) {
                f.y = y.round();
                // ficou um pouco dentro da terra: sobe até a superfície
                for _ in 0..TALL {
                    if !self.world.blocked(f.x, f.y) {
                        break;
                    }
                    f.y -= 1.0;
                }
                crash = f.vy;
                let ice = self.map.ice();
                if f.vx.abs() > if ice { 34.0 } else { 70.0 } {
                    // vem rolando: quica (no gelo, escorrega longe)
                    f.vx *= if ice { 0.8 } else { 0.45 };
                    f.vy *= -0.25;
                } else {
                    f.vx = 0.0;
                    f.vy = 0.0;
                    f.grounded = true;
                    f.landed_at = self.now;
                }
                f.flip_at = None;
                break;
            }
            f.y = y;
        }
        let (x, y) = (f.x, f.y);
        if crash > 100.0 {
            self.effect(Fx::Dust, x, y);
        }
        if crash > SAFE_FALL {
            self.hurt(i, ((crash - SAFE_FALL) / 6.0).ceil() as i32);
        }
        if self.world.outside(x, y - 5.0) {
            self.drown(i);
        }
    }

    fn move_shells(&mut self, input: Input) {
        let mut i = 0;
        while i < self.shells.len() {
            let mut s = self.shells[i].clone();
            let mut end = fly(&self.world, &self.fighters, &mut s, self.wind);
            // apertar de novo: o gatinho explode na hora, o passarinho mergulha
            if s.age > 200 && input.fire && self.armed && end == Flight::On {
                match s.weapon {
                    Weapon::Cat => end = Flight::Boom,
                    Weapon::Bird => s.dive(),
                    _ => {}
                }
            }
            if !input.fire {
                self.armed = true;
            } else if s.age <= STEP_MS {
                self.armed = false;
            }
            match end {
                Flight::On => {
                    self.shells[i] = s;
                    i += 1;
                }
                Flight::Boom => {
                    self.shells.remove(i);
                    let (r, dmg) = s.weapon.blast();
                    self.explode(s.x, s.y, r, dmg);
                    if s.weapon == Weapon::Statue && s.hits < STATUE_HITS {
                        // pula e cai de novo, cada vez mais fundo
                        s.hits += 1;
                        s.vy = -95.0;
                        self.shells.insert(i, s);
                        i += 1;
                    } else if s.weapon == Weapon::Triple {
                        for (vx, vy) in [(-52.0, -130.0), (0.0, -165.0), (52.0, -130.0)] {
                            self.shells.push(Shell { weapon: Weapon::Shard, y: s.y - 2.0, vx, vy, age: 0, ..s.clone() });
                        }
                    }
                }
                Flight::Gone => {
                    self.shells.remove(i);
                    if s.y >= self.world.sea {
                        self.effect(Fx::Splash, s.x, self.world.sea);
                        self.noises.push(Noise::Splash);
                    }
                }
            }
        }
    }

    /// Espera todo mundo parar; quem zerou a vida explode, um de cada vez.
    fn count_damage(&mut self, since: u64, calm: u64) {
        let late = self.now > since + SETTLE_MAX_MS;
        let moving = self.fighters.iter().any(|f| f.alive && !f.grounded) || self.props.iter().any(|p| p.fuse.is_some() || p.vy > 0.0);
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
        self.next_turn();
    }
}

/// Anda `dx` pelo chão, subindo e descendo degraus. `None`: parede.
fn step_along(world: &World, x: f32, y: f32, dx: f32) -> Option<(f32, f32)> {
    let nx = x + dx;
    let ny = (0..=STEP_UP).map(|up| y - up as f32).find(|&ny| !world.blocked(nx, ny))?;
    // desce a ladeira junto com o chão (buraco maior: cai)
    let down = (0..=STEP_UP).map(|d| ny + d as f32).find(|&dy| world.support(nx, dy) && !world.blocked(nx, dy));
    Some((nx, down.unwrap_or(ny)))
}

fn shot(f: &Fighter, owner: usize, weapon: Weapon, power: f32, force: f32) -> Shell {
    let (dx, dy) = f.aim_dir();
    let (x, y) = f.muzzle();
    let v = force * (0.12 + 0.88 * power);
    match weapon {
        Weapon::Cat => Shell { y: f.y, vx: f.dir * 58.0, vy: -40.0, ..Shell::new(weapon, f.x + f.dir * 3.0, owner) },
        Weapon::Dynamite => Shell { y: f.y - 2.0, ..Shell::new(weapon, f.x + f.dir * 2.0, owner) },
        _ => Shell { y, vx: dx * v, vy: dy * v, ..Shell::new(weapon, x, owner) },
    }
}

fn in_reach(me: &Fighter, f: &Fighter) -> bool {
    let dx = (f.x - me.x) * me.dir;
    f.alive && (-3.0..=REACH).contains(&dx) && (f.y - me.y).abs() <= 11.0
}

/// Força (0..1) e direção de uma explosão em alguém. `None`: longe demais.
fn blast_on(f: &Fighter, x: f32, y: f32, r: f32) -> Option<(f32, f32, f32)> {
    let (cx, cy) = f.center();
    let d = (cx - x).hypot(cy - y);
    let reach = r * 1.7;
    if d >= reach {
        return None;
    }
    // colado leva tudo; vai caindo até a borda
    let force = clamp(1.25 * (1.0 - d / reach), 0.0, 1.0);
    let (dx, dy) = if d < 0.5 { (0.0, -1.0) } else { ((cx - x) / d, (cy - y) / d) };
    Some((force, dx, dy))
}

/// Um passo de um tiro no ar (ou do gatinho andando).
fn fly(world: &World, fighters: &[Fighter], s: &mut Shell, wind: f32) -> Flight {
    s.age += STEP_MS;
    let touches = |s: &Shell| {
        fighters.iter().enumerate().any(|(i, f)| {
            let own = i == s.owner && s.age < 400;
            // o gatinho só para nos inimigos
            let friend = s.weapon == Weapon::Cat && fighters[s.owner].team == f.team;
            let (cx, cy) = f.center();
            f.alive && !own && !friend && (s.x - cx).abs() <= HALF as f32 + 2.0 && (s.y - cy).abs() <= TALL as f32 / 2.0 + 2.0
        })
    };
    let hit = |x: f32, y: f32| world.land.at(x.round() as i32, y.round() as i32);
    if s.weapon == Weapon::Cat {
        if s.age >= CAT_MS {
            return Flight::Boom;
        }
        let dir = s.vx.signum();
        if s.grounded {
            match step_along(world, s.x, s.y, dir * 58.0 * DT) {
                Some((x, y)) if world.support(x, y) => {
                    s.x = x;
                    s.y = y;
                }
                // parede ou buraco: pula
                _ => {
                    s.vy = -JUMP_VY;
                    s.grounded = false;
                }
            }
        }
        if !s.grounded {
            s.vy += world.gravity * DT;
            if !world.blocked(s.x + s.vx * DT, s.y) {
                s.x += s.vx * DT;
            } else if s.vy > 0.0 && world.support(s.x, s.y) {
                // não passa nem pulando: vira para o outro lado
                s.vx = -s.vx;
            }
            let n = (s.vy.abs() * DT).ceil().max(1.0);
            for _ in 0..n as i32 {
                let y = s.y + s.vy * DT / n;
                if s.vy >= 0.0 && world.support(s.x, y) {
                    s.y = y.round();
                    while world.blocked(s.x, s.y) && s.y > 0.0 {
                        s.y -= 1.0;
                    }
                    s.vy = 0.0;
                    s.grounded = true;
                    break;
                }
                if s.vy < 0.0 && world.blocked(s.x, y) {
                    s.vy = 0.0;
                    break;
                }
                s.y = y;
            }
        }
        if touches(s) {
            return Flight::Boom;
        }
        return if world.outside(s.x, s.y) { Flight::Gone } else { Flight::On };
    }

    // batendo asas, o passarinho cai devagar
    s.vy += world.gravity * DT * if s.weapon == Weapon::Bird && !s.dive { 0.5 } else { 1.0 };
    if matches!(s.weapon, Weapon::Bazooka | Weapon::Triple) {
        s.vx += wind * world.gust * 95.0 * DT;
    } else if s.weapon == Weapon::Bomb {
        s.vx += wind * world.gust * 45.0 * DT;
    } else if !s.weapon.on_contact() && s.age >= s.fuse {
        return Flight::Boom;
    }
    let n = (s.vx.abs().max(s.vy.abs()) * DT).ceil().max(1.0);
    for _ in 0..n as i32 {
        let (x, y) = (s.x + s.vx * DT / n, s.y + s.vy * DT / n);
        if s.weapon.on_contact() {
            s.x = x;
            s.y = y;
            if hit(x, y) || touches(s) {
                return Flight::Boom;
            }
            continue;
        }
        // granada: quica no que encontrar
        let (side, floor) = (hit(x, s.y), hit(s.x, y));
        if side || floor || hit(x, y) {
            if side || !floor {
                s.vx *= -0.45;
            } else {
                s.vx *= 0.7;
            }
            if floor || !side {
                s.vy *= -0.45;
            }
            if s.vy.abs() < 14.0 {
                s.vy = 0.0;
            }
            break;
        }
        s.x = x;
        s.y = y;
    }
    if world.outside(s.x, s.y) {
        Flight::Gone
    } else {
        Flight::On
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
    /// Fugindo da água: para onde.
    dry: Option<f32>,
    /// Subindo um paredão com o mortal.
    scale: Option<moves::Scale>,
    /// Já pensou nas manobras nesta vez.
    mused: bool,
    ready_at: u64,
    stuck: (f32, u64),
}

impl Bot {
    pub fn new(level: Level, seed: u64) -> Bot {
        Bot { rng: Rng::new(seed ^ 0x5eed), level, turn: 0, plan: None, walk_until: 0, walks: 0, hid: 0, ideas: Vec::new(), best: None, stunt: None, again: false, dry: None, scale: None, mused: false, ready_at: 0, stuck: (0.0, 0) }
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
            (self.again, self.dry) = (false, self.refuge(war));
            // pensa um pouco, para dar para ver de quem é a vez
            self.ready_at = war.now + 900 + (self.rng.next() * 700.0) as u64;
            if self.dry.is_some() || near_crate(war).is_some() {
                self.walk_until = self.ready_at + if self.dry.is_some() { 4000 } else { 2200 };
                self.stuck = (war.acting().x, war.now);
            }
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
            if !good && self.walks < 3 {
                self.walks += 1;
                self.walk_until = war.now + 1300;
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
        let goal = self.dry.or(near_crate(war)).unwrap_or(foe.x);
        if self.dry.is_some_and(|x| (x - me.x).abs() < 3.0) {
            (self.dry, self.walk_until) = (None, 0);
            return input;
        }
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
        // mina no caminho: melhor não
        if war.props.iter().any(|p| p.thing == Thing::Mine && (0.0..22.0).contains(&((p.x - me.x) * dir)) && (p.y - me.y).abs() < 16.0) {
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

/// As cinco bombas do ataque aéreo em cima de `x`.
fn bombs(x: f32, dir: f32, owner: usize) -> [Shell; 5] {
    std::array::from_fn(|k| {
        let k = k as f32;
        Shell { y: -8.0 - 13.0 * k, vy: 130.0, ..Shell::new(Weapon::Bomb, x + dir * (k - 2.0) * 17.0, owner) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::warmap::MAPS;

    const MAX_HP: i32 = 100;
    const W: i32 = 640;
    const H: i32 = 340;

    fn none() -> Input {
        Input::default()
    }

    /// Campo liso (chão em y = 200), só com quem o teste puser.
    fn flat() -> War {
        let mut war = War::new(Map::Isles, 7);
        war.world.land = Land::empty(W, H);
        war.world.land.rect(0, 200, W, H - 200, 1);
        war.world.sea = H as f32 - SEA;
        war.props.clear();
        for (i, f) in war.fighters.iter_mut().enumerate() {
            f.x = 60.0 + i as f32 * 90.0;
            f.y = 200.0;
            f.grounded = true;
            f.dir = 1.0;
        }
        war.active = 0;
        war.wind = 0.0;
        // depois da primeira rodada: todas as armas valem
        war.turn = 3;
        war
    }

    fn run(war: &mut War, n: usize, input: Input) {
        for _ in 0..n {
            war.step(input);
        }
    }

    fn until_next_turn(war: &mut War) {
        let turn = war.turn;
        for _ in 0..2000 {
            if war.turn != turn || matches!(war.phase, Phase::Over { .. }) {
                return;
            }
            war.step(none());
        }
        panic!("o turno não acabou: {:?}", war.phase);
    }

    #[test]
    fn everyone_starts_on_solid_ground_in_every_map() {
        for map in MAPS {
            for seed in 0..40 {
                let mut war = War::new(map, seed);
                run(&mut war, 60, none());
                for f in &war.fighters {
                    assert!(f.alive && f.grounded && f.hp == MAX_HP, "{map:?} semente {seed}: {f:?}");
                }
                assert!(war.props.len() >= 5, "{map:?} semente {seed}: {}", war.props.len());
                assert!(war.props.iter().all(|p| p.fuse.is_none()), "ninguém nasce em cima de mina");
            }
        }
    }

    #[test]
    fn the_same_seed_makes_the_same_map() {
        for map in MAPS {
            assert!(War::new(map, 5).world.land == War::new(map, 5).world.land);
            assert!(War::new(map, 5).world.land != War::new(map, 6).world.land);
            assert_eq!(Map::from_code(map.code() as u64), Some(map));
        }
    }

    #[test]
    fn a_mine_beeps_and_blows_and_a_barrel_goes_with_the_blast() {
        let mut war = flat();
        war.props = vec![
            Prop { thing: Thing::Mine, x: 90.0, y: 200.0, vy: 0.0, fuse: None },
            Prop { thing: Thing::Barrel, x: 108.0, y: 200.0, vy: 0.0, fuse: None },
        ];
        war.fighters[1].x = 400.0;
        run(&mut war, 60, none());
        assert_eq!(war.props.len(), 2);
        run(&mut war, 50, Input { right: true, ..none() });
        assert!(war.props[0].fuse.is_some());
        run(&mut war, 100, none());
        assert!(war.props.is_empty(), "o barril foi junto");
        assert!(war.fighters[0].hp < MAX_HP);
    }

    #[test]
    fn the_air_strike_rains_where_the_mouse_is() {
        let mut war = flat();
        war.fighters[3].x = 500.0;
        run(&mut war, 2, Input { weapon: Some(Weapon::Strike), ..none() });
        war.step(Input { fire: true, ..none() });
        assert!(war.shells.is_empty(), "sem lugar não atira");
        war.step(none());
        war.step(Input { fire: true, target: Some((500.0, 190.0)), ..none() });
        assert_eq!(war.shells.len(), 5);
        until_next_turn(&mut war);
        assert!(war.fighters[3].hp < 80 && war.fighters[0].hp == MAX_HP);
        assert!(!war.has(0, Weapon::Strike));
        war.map = Map::Cave;
        assert!(!war.has(1, Weapon::Strike), "na caverna tem teto");
    }

    #[test]
    fn teleport_goes_only_where_it_fits() {
        let mut war = flat();
        let click = |x, y| Input { fire: true, target: Some((x, y)), ..none() };
        run(&mut war, 2, Input { weapon: Some(Weapon::Teleport), ..none() });
        war.step(click(500.0, 250.0));
        assert_eq!(war.fighters[0].x, 60.0, "dentro da terra não");
        war.step(none());
        war.step(click(500.0, 190.0));
        assert_eq!(war.fighters[0].x, 500.0);
        until_next_turn(&mut war);
        assert!(war.fighters[0].grounded && war.fighters[0].hp == MAX_HP);
    }

    #[test]
    fn the_jet_flies_and_the_turn_goes_on() {
        let mut war = flat();
        run(&mut war, 2, Input { weapon: Some(Weapon::Jet), ..none() });
        war.step(Input { fire: true, ..none() });
        war.step(none());
        assert!(war.jet.is_some());
        run(&mut war, 60, Input { up: true, right: true, ..none() });
        let f = war.acting();
        assert!(f.y < 160.0 && f.x > 75.0, "{f:?}");
        let mut steps = 0;
        while war.jet.is_some() {
            war.step(Input { up: true, ..none() });
            steps += 1;
        }
        assert!((60..300).contains(&steps), "o combustível acaba: {steps}");
        assert!(matches!(war.phase, Phase::Turn { .. }) && war.active == 0);
    }

    #[test]
    fn the_statue_breaks_everything_down_to_the_sea() {
        let mut war = flat();
        war.ammo[0][Weapon::Statue.slot()] = 1;
        war.fighters.iter_mut().skip(1).for_each(|f| f.x = 60.0);
        run(&mut war, 2, Input { weapon: Some(Weapon::Statue), ..none() });
        war.step(Input { fire: true, target: Some((400.0, 100.0)), ..none() });
        until_next_turn(&mut war);
        assert!((200..H).all(|y| !war.world.land.at(400, y)));
    }

    #[test]
    fn the_moon_is_light() {
        let hop = |map: Map| {
            let mut war = flat();
            war.world.gravity = GRAVITY * map.gravity();
            war.step(Input { jump: true, ..none() });
            let mut top = 200.0f32;
            for _ in 0..80 {
                war.step(none());
                top = top.min(war.acting().y);
            }
            200.0 - top
        };
        assert!(hop(Map::Moon) > 1.7 * hop(Map::Snow));
    }

    #[test]
    fn walks_jumps_and_climbs_small_steps() {
        let mut war = flat();
        for x in 80..W {
            for y in 197..200 {
                war.world.land.set(x, y, 1);
            }
        }
        run(&mut war, 60, Input { right: true, ..none() });
        let f = war.acting();
        assert!(f.x > 85.0 && f.y == 197.0, "{f:?}");
        war.step(Input { jump: true, ..none() });
        run(&mut war, 10, none());
        assert!(!war.acting().grounded && war.acting().y < 190.0);
        run(&mut war, 80, none());
        assert!(war.acting().grounded && war.acting().hp == MAX_HP, "pular não machuca");
    }

    /// Um pulo num degrau de altura `h`, a `gap` pixels dele. Subiu?
    fn climbs(h: i32, gap: i32) -> bool {
        let mut war = flat();
        war.world.land.rect(300, 200 - h, 200, h, 1);
        war.fighters[0].x = (300 - HALF - 1 - gap) as f32;
        war.step(Input { jump: true, ..none() });
        run(&mut war, 80, none());
        assert!(war.acting().grounded);
        war.acting().y == (200 - h) as f32
    }

    #[test]
    fn a_jump_next_to_a_step_climbs_it() {
        for h in [5, 10, 15, 20, 25] {
            for gap in [0, 2, 8, 16, 24] {
                assert!(climbs(h, gap), "degrau de {h} a {gap}");
            }
        }
        assert!(!climbs(35, 4));
    }

    /// Aperta Enter, espera `wait` passos e aperta de novo; devolve (altura, quanto andou).
    fn double(war: &mut War, wait: usize) -> (f32, f32) {
        let (x, y) = (war.acting().x, war.acting().y);
        let jump = Input { jump: true, ..none() };
        war.step(jump);
        run(war, wait, none());
        war.step(jump);
        let mut top = y;
        for _ in 0..200 {
            war.step(none());
            top = top.min(war.acting().y);
        }
        assert!(war.acting().grounded && war.acting().hp == MAX_HP && war.acting().flip_at.is_none());
        (y - top, war.acting().x - x)
    }

    #[test]
    fn two_enters_make_a_backflip_as_high_no_matter_how_fast() {
        for map in [Map::Isles, Map::Moon] {
            let results: Vec<(f32, f32)> = [1, 5, 9, 13]
                .map(|wait| {
                    let mut war = flat();
                    war.world.gravity = GRAVITY * map.gravity();
                    war.fighters[0].x = 200.0;
                    double(&mut war, wait)
                })
                .to_vec();
            for (up, along) in &results {
                let want = 190.0 * 190.0 / (2.0 * GRAVITY * map.gravity());
                assert!((up - want).abs() < 4.0, "{map:?} {results:?}");
                assert!((*along + 28.0 / map.gravity()).abs() < 8.0, "{map:?} {results:?}");
            }
        }
        // devagar demais: é só outro pedido de pulo, e não vira mortal
        let mut war = flat();
        assert!(double(&mut war, 25).1 > 40.0);
    }

    #[test]
    fn the_straight_jump_goes_up_and_lands_in_place() {
        let mut war = flat();
        war.step(Input { hop: true, ..none() });
        let mut top = 200.0f32;
        for _ in 0..90 {
            war.step(none());
            top = top.min(war.acting().y);
        }
        assert!((36.0..44.0).contains(&(200.0 - top)), "{top}");
        assert!(war.acting().grounded && war.acting().x == 60.0);
    }

    #[test]
    fn a_tap_only_turns_and_the_walk_speeds_up_and_brakes() {
        let mut war = flat();
        let left = Input { left: true, ..none() };
        run(&mut war, 4, left);
        assert!(war.acting().dir == -1.0 && war.acting().x == 60.0);
        run(&mut war, 4, none());
        war.fighters[0].x = 300.0;
        run(&mut war, 63, left);
        let far = 300.0 - war.acting().x;
        assert!((36.0..43.0).contains(&far), "{far}");
        let x = war.acting().x;
        run(&mut war, 10, none());
        assert!((0.1..3.0).contains(&(x - war.acting().x)), "freia logo");
    }

    #[test]
    fn braking_never_slides_off_the_edge() {
        for x in 0..12 {
            let mut war = flat();
            war.world.land = Land::empty(W, H);
            war.world.land.rect(0, 200, 120, 20, 1);
            war.fighters[0].x = 100.0;
            run(&mut war, 18 + x, Input { right: true, ..none() });
            if war.acting().grounded {
                run(&mut war, 20, none());
                assert!(war.acting().grounded, "{x}: {:?}", war.acting());
            }
        }
    }

    #[test]
    fn slopes_are_slower() {
        let up = |slope: i32| {
            let mut war = flat();
            for x in 70..200 {
                let t = ((x - 70) * slope).min(150);
                war.world.land.rect(x, 200 - t, 1, t, 1);
            }
            run(&mut war, 90, Input { right: true, ..none() });
            war.acting().x - 60.0
        };
        assert!(up(0) > up(1) * 1.2 && up(1) > up(3) * 1.2, "{} {} {}", up(0), up(1), up(3));
        assert!(up(3) > 10.0);
    }

    #[test]
    fn jumps_asked_a_little_late_or_early_still_work() {
        // já saiu da beirada
        let mut war = flat();
        war.world.land = Land::empty(W, H);
        war.world.land.rect(0, 200, 90, 20, 1);
        war.world.land.rect(100, 260, 300, 20, 1);
        while war.acting().grounded {
            war.step(Input { right: true, ..none() });
        }
        run(&mut war, 2, none());
        war.step(Input { jump: true, ..none() });
        assert!(war.acting().vy < -100.0);
        // ainda não tocou o chão
        let mut war = flat();
        war.step(Input { hop: true, ..none() });
        while war.acting().vy < 130.0 {
            war.step(none());
        }
        war.step(Input { hop: true, ..none() });
        assert!(war.acting().vy > 0.0);
        run(&mut war, 9, none());
        assert!(war.acting().vy < 0.0, "pulou de novo ao tocar o chão");
        // longe do chão e muito tempo depois da beirada: nada
        let mut war = flat();
        war.fighters[0].y = 60.0;
        war.fighters[0].grounded = false;
        run(&mut war, 20, none());
        war.step(Input { jump: true, ..none() });
        assert!(war.acting().vy > 0.0);
    }

    #[test]
    fn after_the_shot_there_is_time_to_run_but_not_forever() {
        let shot = |after: Input| {
            let mut war = flat();
            war.fighters[0].aim = 60.0;
            throw(&mut war, Weapon::Bazooka, 30);
            let turn = war.turn;
            let mut n = 0;
            while war.phase == Phase::Flying {
                war.step(after);
                n += 1;
            }
            assert_eq!(war.turn, turn);
            (n as u64 * STEP_MS, war.fighters[0].x)
        };
        let (still, x) = shot(none());
        let (ran, far) = shot(Input { right: true, ..none() });
        assert_eq!(x, 60.0);
        assert!(far > 150.0 && ran <= moves::RETREAT_MS + 100, "{far} {ran}");
        assert!(still + 300 < ran, "parado, a vez acaba com o tiro: {still} {ran}");
        // quem se machucou não foge
        let mut war = flat();
        throw(&mut war, Weapon::Bazooka, 30);
        war.hurt(0, 5);
        let x = war.fighters[0].x;
        run(&mut war, 30, Input { right: true, ..none() });
        assert_eq!(war.fighters[0].x, x);
    }

    #[test]
    fn the_robot_climbs_a_tall_wall_with_a_backflip() {
        let mut war = flat();
        war.world.land.rect(100, 155, 400, 45, 1);
        for f in war.fighters.iter_mut().skip(1) {
            (f.x, f.y) = (400.0 + f.x / 10.0, 155.0);
        }
        war.fighters[0].x = 85.0;
        let mut bot = Bot::new(Level::Normal, 1);
        bot.turn = war.turn;
        bot.walk_until = war.now + 6000;
        for _ in 0..370 {
            let input = if bot.scale.is_some() { bot.input(&war) } else { bot.walk(&war) };
            war.step(input);
        }
        assert!(war.acting().y <= 155.0, "{:?}", war.acting());
    }

    #[test]
    fn a_wall_stops_the_walk() {
        let mut war = flat();
        for y in 170..200 {
            war.world.land.set(80, y, 1);
        }
        run(&mut war, 100, Input { right: true, ..none() });
        assert!(war.acting().x < 80.0);
    }

    #[test]
    fn holding_fires_harder_and_the_blast_digs() {
        let mut far = Vec::new();
        for hold in [20, 45] {
            let mut war = flat();
            war.fighters.truncate(6);
            war.fighters[0].aim = 45.0;
            for f in war.fighters.iter_mut().skip(1) {
                f.x = 620.0;
            }
            run(&mut war, 2, none());
            run(&mut war, hold, Input { fire: true, ..none() });
            war.step(none());
            assert_eq!(war.phase, Phase::Flying);
            while !war.shells.is_empty() {
                war.step(none());
            }
            let boom = war.effects.iter().find(|e| matches!(e.fx, Fx::Boom { .. })).expect("explodiu");
            assert!(!war.world.land.at(boom.x as i32, 203), "abriu buraco");
            assert!(!war.dirty.is_empty());
            far.push(boom.x);
        }
        assert!(far[1] > far[0] + 40.0, "{far:?}");
    }

    #[test]
    fn holding_too_long_fires_by_itself_and_only_once() {
        let mut war = flat();
        run(&mut war, 2, none());
        run(&mut war, 100, Input { fire: true, ..none() });
        assert!(war.charge.is_none());
        assert!(war.shells.len() <= 1 && !matches!(war.phase, Phase::Turn { .. }));
    }

    #[test]
    fn wind_pushes_the_bazooka_but_not_the_grenade() {
        let mut war = flat();
        war.fighters.iter_mut().skip(1).for_each(|f| f.x = 635.0);
        war.fighters[0].x = 250.0;
        war.fighters[0].aim = 70.0;
        let f = war.fighters[0].clone();
        let mut at = |weapon, wind| {
            war.wind = wind;
            land_at(&war, &f, weapon, 0.5).unwrap().0
        };
        assert!(at(Weapon::Bazooka, 1.0) > at(Weapon::Bazooka, -1.0) + 30.0);
        assert_eq!(at(Weapon::Grenade, 1.0), at(Weapon::Grenade, -1.0));
    }

    #[test]
    fn turns_alternate_between_teams_and_members() {
        let mut war = flat();
        war.next = [1, 0];
        let mut order = vec![war.active];
        for _ in 0..6 {
            war.step(Input { skip: true, ..none() });
            until_next_turn(&mut war);
            order.push(war.active);
        }
        assert_eq!(order, [0, 3, 1, 4, 2, 5, 0]);
    }

    #[test]
    fn time_runs_out() {
        let mut war = flat();
        let steps = (war.rules.turn_ms() / STEP_MS) as usize + 2;
        run(&mut war, steps, none());
        assert!(!matches!(war.phase, Phase::Turn { .. }));
    }

    #[test]
    fn shove_throws_the_neighbour_into_the_sea() {
        let mut war = flat();
        for x in 85..W {
            for y in 0..H {
                war.world.land.set(x, y, 0);
            }
        }
        war.fighters[3].x = 72.0;
        war.fighters.iter_mut().enumerate().filter(|(i, _)| ![0, 3].contains(i)).for_each(|(_, f)| f.x = 20.0);
        run(&mut war, 2, Input { weapon: Some(Weapon::Shove), ..none() });
        war.step(Input { fire: true, ..none() });
        until_next_turn(&mut war);
        assert!(!war.fighters[3].alive);
        assert!(war.fighters[0].alive);
    }

    #[test]
    fn the_cat_bomb_walks_to_the_enemy_and_is_only_one() {
        let mut war = flat();
        war.fighters[3].x = 140.0;
        run(&mut war, 2, Input { weapon: Some(Weapon::Cat), ..none() });
        war.step(Input { fire: true, ..none() });
        until_next_turn(&mut war);
        assert!(war.fighters[3].hp < 50, "{}", war.fighters[3].hp);
        assert_eq!(war.fighters[0].hp, MAX_HP);
        war.active = 1;
        war.phase = Phase::Turn { until: war.now + war.rules.turn_ms() };
        war.step(Input { weapon: Some(Weapon::Cat), ..none() });
        assert_ne!(war.weapon, Weapon::Cat, "só um por time");
    }

    fn throw(war: &mut War, weapon: Weapon, hold: usize) {
        run(war, 2, Input { weapon: Some(weapon), ..none() });
        run(war, hold, Input { fire: true, ..none() });
        war.step(none());
    }

    #[test]
    fn the_bird_dives_when_told() {
        let mut war = flat();
        war.fighters[0].aim = 50.0;
        war.fighters[3].x = 620.0;
        throw(&mut war, Weapon::Bird, 40);
        assert_eq!(war.shells.len(), 1);
        run(&mut war, 25, none());
        let x = war.shells[0].x;
        war.step(Input { fire: true, ..none() });
        assert!(war.shells[0].dive);
        while !war.shells.is_empty() {
            war.step(none());
        }
        let boom = war.effects.iter().find(|e| matches!(e.fx, Fx::Boom { .. })).unwrap();
        assert!((boom.x - x).abs() < 8.0, "caiu reto: {} {x}", boom.x);
        assert_eq!(war.ammo[0][Weapon::Bird.slot()], AMMO[Weapon::Bird.slot()] - 1);
    }

    #[test]
    fn the_triple_bomb_blows_up_four_times() {
        let mut war = flat();
        war.fighters.iter_mut().skip(1).for_each(|f| f.x = 620.0);
        throw(&mut war, Weapon::Triple, 40);
        let mut booms = 0;
        while war.phase == Phase::Flying {
            war.noises.clear();
            war.step(none());
            booms += war.noises.iter().filter(|n| **n == Noise::Boom).count();
        }
        assert_eq!(booms, 4);
    }

    #[test]
    fn dynamite_gives_time_to_run() {
        let mut war = flat();
        war.fighters[3].x = 66.0;
        war.fighters[1].x = 400.0;
        throw(&mut war, Weapon::Dynamite, 1);
        run(&mut war, 200, Input { right: true, ..none() });
        while !war.shells.is_empty() {
            war.step(none());
        }
        assert_eq!(war.fighters[0].hp, MAX_HP);
        assert!(war.fighters[3].hp < 60);
    }

    #[test]
    fn crates_land_heal_arm_and_explode() {
        let mut war = flat();
        war.fighters[0].hp = 90;
        war.fighters[1].hp = 20;
        for (i, loot) in [(0, Loot::Health), (1, Loot::Health), (2, Loot::Weapon(Weapon::Cat))] {
            war.crates.push(Crate { x: war.fighters[i].x, y: 150.0, loot, grounded: false });
        }
        war.crates.push(Crate { x: 500.0, y: 150.0, loot: Loot::Health, grounded: false });
        run(&mut war, 100, none());
        assert_eq!((war.fighters[0].hp, war.fighters[1].hp), (MAX_HP, 50));
        assert_eq!(war.ammo[0][Weapon::Cat.slot()], 2);
        assert_eq!(war.crates.len(), 1);
        assert!(war.crates[0].grounded && war.crates[0].y == 200.0);
        // terra some embaixo: a caixa desce; explosão perto: vai junto
        war.explode(520.0, 200.0, 18.0, 10.0);
        assert!(war.crates.is_empty());
        assert_eq!(war.effects.iter().filter(|e| matches!(e.fx, Fx::Boom { .. })).count(), 2);
        war.world.land = Land::empty(W, H);
        war.crates.push(Crate { x: 300.0, y: 300.0, loot: Loot::Health, grounded: false });
        run(&mut war, 100, none());
        assert!(war.crates.is_empty(), "afundou");
    }

    #[test]
    fn crates_do_show_up() {
        let mut war = flat();
        let mut seen = 0;
        for _ in 0..14 {
            war.step(Input { skip: true, ..none() });
            until_next_turn(&mut war);
            seen = seen.max(war.crates.len());
        }
        assert!((1..=MAX_CRATES).contains(&seen));
    }

    #[test]
    fn giving_up_loses() {
        let mut war = flat();
        war.forfeit(1);
        assert!(matches!(war.phase, Phase::Over { winner: Some(0), .. }));
    }

    #[test]
    fn falling_far_hurts_and_leaving_the_map_kills() {
        let mut war = flat();
        war.fighters[1].y = 40.0;
        war.fighters[1].grounded = false;
        war.fighters[2].x = W as f32 + 30.0;
        war.fighters[2].grounded = false;
        run(&mut war, 120, none());
        assert!(war.fighters[1].grounded && war.fighters[1].hp < MAX_HP);
        assert!(!war.fighters[2].alive);
    }

    #[test]
    fn killing_a_team_ends_the_war() {
        let mut war = flat();
        for i in 3..6 {
            war.fighters[i].hp = 0;
        }
        war.step(Input { skip: true, ..none() });
        for _ in 0..1000 {
            war.step(none());
        }
        assert!(matches!(war.phase, Phase::Over { winner: Some(0), .. }));
        assert_eq!(war.finished(), Some(Some(0)));
    }

    /// Computador contra computador: sempre acaba, com os dois lados ganhando às vezes.
    #[test]
    fn bots_always_finish_the_war() {
        let mut wins = [0; 3];
        for seed in 0..MAPS.len() as u64 {
            let mut war = War::new(MAPS[seed as usize], seed);
            let mut bot = Bot::new(Level::Normal, seed);
            let mut steps = 0;
            while !matches!(war.phase, Phase::Over { .. }) {
                let input = bot.input(&war);
                war.step(input);
                steps += 1;
                assert!(steps < 200_000, "semente {seed} não acaba");
            }
            assert!(war.turn < 60, "{} turnos", war.turn);
            let Phase::Over { winner, .. } = war.phase else { unreachable!() };
            wins[winner.unwrap_or(2)] += 1;
        }
        eprintln!("vitórias: {wins:?}");
    }

    #[test]
    fn every_set_of_rules_makes_a_whole_war() {
        for (seed, picks) in [[0, 2, 0, 2, 2], [3, 0, 1, 0, 1], [1, 1, 3, 1, 0], [3, 2, 0, 2, 2]].into_iter().enumerate() {
            let rules = Rules::from_picks(picks);
            let mut war = War::with_rules(MAPS[seed * 2], seed as u64, rules);
            assert_eq!(war.fighters.len(), rules.team() * 2);
            assert!(war.fighters.iter().all(|f| f.hp == rules.hp()));
            let mut bot = Bot::new(Level::Normal, seed as u64);
            for _ in 0..250_000 {
                let input = bot.input(&war);
                war.step(input);
                let known = |w: Weapon| w.slot() >= WEAPONS.len() || rules.allows(w);
                assert!(war.shells.iter().all(|s| known(s.weapon)));
                assert!(war.crates.iter().all(|c| !matches!(c.loot, Loot::Weapon(w) if !known(w))));
            }
            assert!(matches!(war.phase, Phase::Over { .. }), "{picks:?} não acaba");
            assert!(war.score(0) <= 500 + 3 * 4 * 150 + 400);
        }
    }

    /// Usa uma ferramenta (as que não acabam com a vez).
    fn tool(war: &mut War, weapon: Weapon, aim: f32) {
        war.fighters[war.active].aim = aim;
        run(war, 2, Input { weapon: Some(weapon), ..none() });
        assert_eq!(war.weapon, weapon);
        war.step(Input { fire: true, ..none() });
        war.step(none());
        assert!(matches!(war.phase, Phase::Turn { .. }), "a vez continua");
    }

    #[test]
    fn a_wall_stands_stops_shots_and_keeps_the_turn() {
        let mut war = flat();
        run(&mut war, 2, Input { weapon: Some(Weapon::Wall), ..none() });
        // longe demais, dentro da terra e em cima de alguém não dá
        assert!(!war.can_build(400.0, 180.0) && !war.can_build(90.0, 230.0) && !war.can_build(60.0, 192.0));
        war.step(Input { fire: true, target: Some((80.0, 186.0)), ..none() });
        war.step(none());
        assert!(matches!(war.phase, Phase::Turn { .. }) && war.ammo[0][Weapon::Wall.slot()] == 1);
        assert!(war.world.land.at(80, 180) && war.world.land.at(80, 199) && !war.world.land.at(90, 190));
        run(&mut war, 200, Input { right: true, ..none() });
        assert!(war.fighters[0].x < 80.0, "não atravessa");
        // a explosão derruba
        war.explode(80.0, 186.0, 24.0, 10.0);
        assert!(!war.world.land.at(80, 186));
    }

    #[test]
    fn the_drill_digs_a_tunnel_wide_enough_to_walk_back() {
        let mut war = flat();
        tool(&mut war, Weapon::Drill, -30.0);
        run(&mut war, 100, none());
        assert!(war.drill.is_none());
        let deep = war.fighters[0].y;
        assert!(deep > 215.0 && war.fighters[0].x > 90.0, "{deep}");
        // Espaço para no meio
        let mut war = flat();
        tool(&mut war, Weapon::Drill, -30.0);
        run(&mut war, 20, none());
        war.step(Input { fire: true, ..none() });
        assert!(war.drill.is_none() && war.fighters[0].x < 90.0);
    }

    #[test]
    fn the_fan_sets_the_wind_for_three_turns() {
        let mut war = flat();
        war.fighters[0].dir = -1.0;
        run(&mut war, 2, Input { weapon: Some(Weapon::Fan), ..none() });
        run(&mut war, 200, Input { fire: true, ..none() });
        assert!(matches!(war.phase, Phase::Turn { .. }) && war.wind == -1.0, "{}", war.wind);
        for _ in 0..2 {
            war.step(Input { skip: true, ..none() });
            until_next_turn(&mut war);
            assert_eq!(war.wind, -1.0);
        }
        war.step(Input { skip: true, ..none() });
        until_next_turn(&mut war);
        assert_ne!(war.wind, -1.0);
        assert!(!War::new(Map::Moon, 1).has(0, Weapon::Fan), "na lua não venta");
    }

    #[test]
    fn the_rope_holds_swings_and_lets_go() {
        let mut war = flat();
        // um teto, e um buraco no chão para atravessar
        war.world.land.rect(0, 100, W, 10, 1);
        for x in 75..190 {
            for y in 150..H {
                war.world.land.set(x, y, 0);
            }
        }
        for f in &mut war.fighters[1..] {
            f.x = 600.0;
        }
        let left = war.ammo[0][Weapon::Rope.slot()];
        tool(&mut war, Weapon::Rope, 60.0);
        let rope = war.rope.expect("prendeu");
        assert!((100.0..112.0).contains(&rope.y));
        assert_eq!(war.ammo[0][Weapon::Rope.slot()], left - 1);
        run(&mut war, 40, Input { up: true, right: true, ..none() });
        for _ in 0..400 {
            let (x, y) = war.acting().center();
            let r = war.rope.unwrap();
            assert!((x - r.x).hypot(y - r.y) < r.len + 4.0, "a corda não estica");
            assert!(war.acting().alive && war.acting().vx.is_finite());
            war.step(Input { right: war.acting().vx >= 0.0, left: war.acting().vx < 0.0, ..none() });
        }
        assert!(!war.acting().grounded);
        // solta e prende de novo no ar, sem gastar outra
        war.step(Input { fire: true, ..none() });
        assert!(war.rope.is_none());
        war.step(none());
        war.step(Input { fire: true, ..none() });
        assert!(war.rope.is_some());
        assert_eq!(war.ammo[0][Weapon::Rope.slot()], left - 1);
        // o teto some: cai
        war.world.land.rect(0, 100, W, 10, 0);
        for y in 100..110 {
            for x in 0..W {
                war.world.land.set(x, y, 0);
            }
        }
        war.step(none());
        assert!(war.rope.is_none());
    }

    /// Cada situação vira a notícia certa.
    #[test]
    fn the_news_tell_what_happened() {
        let told = |go: &dyn Fn(&mut War)| {
            let mut war = flat();
            war.rename(0, &["Ana".into(), " ".into()]);
            go(&mut war);
            until_next_turn(&mut war);
            (war.news.map(|n| (n.talk, n.foe)), war)
        };
        let blast = |x: f32, dmg: f32| move |war: &mut War| {
            war.tally.fired = true;
            war.explode(x, 195.0, 20.0, dmg);
            war.phase = Phase::Flying;
        };
        let (own, war) = told(&blast(60.0, 30.0));
        assert_eq!(own, Some((Talk::OwnFoot, 0)));
        let news = war.news.unwrap();
        assert!(news.feed(&war).contains("Ana") && !news.feed(&war).contains('{'));
        assert_eq!(news.speech(&war).map(|s| s.0), Some(0));
        assert_eq!(war.fighters[1].name, "Pipoca", "nome vazio não vale");
        assert_eq!(told(&blast(150.0, 30.0)).0, Some((Talk::Friend, 1)));
        assert_eq!(told(&blast(330.0, 80.0)).0, Some((Talk::Ouch, 3)));
        assert_eq!(told(&blast(330.0, 300.0)).0, Some((Talk::Kill, 3)));
        assert_eq!(told(&blast(60.0, 300.0)).0, Some((Talk::OwnGoal, 0)));
        assert_eq!(told(&blast(20.0, 1.0)).0.map(|n| n.0), Some(Talk::Miss));
        assert_eq!(told(&|w| w.step(Input { skip: true, ..none() })).0, None, "passou a vez: sem notícia");
        let swim = told(&|w| {
            (w.fighters[3].x, w.fighters[3].grounded) = (-60.0, false);
            run(w, 2, none());
            w.step(Input { skip: true, ..none() });
        });
        assert_eq!(swim.0, Some((Talk::Swim, 3)));
        // quem a maré levou não entra na conta de ninguém
        let tide = told(&|w| {
            w.world.sea = 190.0;
            w.fighters[0].y = 180.0;
            w.world.land.rect(50, 180, 20, 20, 1);
            run(w, 3, none());
            w.step(Input { skip: true, ..none() });
        });
        assert_eq!(tide.0, None);
    }

    /// A granada explode no tempo escolhido, e a escolha volta ao normal na outra vez.
    #[test]
    fn the_grenade_fuse_is_chosen() {
        for fuse in FUSES {
            let mut war = flat();
            war.step(Input { weapon: Some(Weapon::Grenade), fuse, ..none() });
            assert_eq!(war.fuse, fuse);
            run(&mut war, 20, Input { fire: true, ..none() });
            war.step(none());
            let (at, mut steps) = (fuse as u64 * 1000, 0);
            assert_eq!(war.shells[0].fuse, at);
            while !war.shells.is_empty() {
                war.step(none());
                steps += 1;
            }
            assert!((steps * STEP_MS).abs_diff(at) <= 2 * STEP_MS, "{fuse}: {steps}");
            until_next_turn(&mut war);
            assert_eq!(war.fuse, 3);
        }
        let mut war = flat();
        war.step(Input { fuse: 9, ..none() });
        assert_eq!(war.fuse, 3);
    }

    /// Dois tiros retos, sem vento; entre um e outro não dá para trocar de arma.
    #[test]
    fn the_shotgun_shoots_twice() {
        let mut war = flat();
        war.wind = 1.0;
        war.fighters[0].aim = 0.0;
        let foe = (1..war.fighters.len()).min_by(|a, b| war.fighters[*a].x.total_cmp(&war.fighters[*b].x)).unwrap();
        let had = war.ammo[0][Weapon::Shotgun.slot()];
        let shoot = |war: &mut War| {
            war.step(Input { weapon: Some(Weapon::Shotgun), ..none() });
            war.step(Input { fire: true, ..none() });
            war.step(none());
        };
        shoot(&mut war);
        assert_eq!(war.fighters[foe].hp, MAX_HP - 25);
        assert!(war.half_done() && matches!(war.phase, Phase::Turn { .. }));
        assert_eq!(war.ammo[0][Weapon::Shotgun.slot()], had - 1);
        war.step(Input { weapon: Some(Weapon::Bazooka), ..none() });
        assert_eq!(war.weapon, Weapon::Shotgun);
        run(&mut war, 120, none());
        shoot(&mut war);
        assert_eq!(war.fighters[foe].hp, MAX_HP - 50);
        assert!(!war.half_done() && !matches!(war.phase, Phase::Turn { .. }));
        assert_eq!(war.ammo[0][Weapon::Shotgun.slot()], had - 1);

        // a terra protege
        let mut war = flat();
        war.fighters[0].aim = 0.0;
        war.world.land.rect(100, 150, 8, 50, 1);
        shoot(&mut war);
        assert!(war.fighters.iter().all(|f| f.hp == MAX_HP));
        assert!(!war.world.land.at(101, 192));
    }

    /// Gatinho e ataque aéreo só na segunda rodada.
    #[test]
    fn the_sure_shots_wait_for_the_second_round() {
        let mut war = flat();
        for turn in 1..=3 {
            war.turn = turn;
            for w in [Weapon::Cat, Weapon::Strike] {
                assert_eq!(war.has(0, w), turn > 2, "{turn} {w:?}");
            }
            assert!(war.has(0, Weapon::Bazooka) && war.has(0, Weapon::Triple));
        }
    }

    /// Pendurado na corda dá para largar a dinamite, e a corda continua presa.
    #[test]
    fn grenades_drop_from_the_rope() {
        let mut war = flat();
        war.world.land.rect(0, 100, W, 10, 1);
        war.fighters[0].aim = 80.0;
        war.step(Input { weapon: Some(Weapon::Rope), ..none() });
        war.step(Input { fire: true, ..none() });
        run(&mut war, 40, Input { up: true, ..none() });
        assert!(war.rope.is_some() && !war.fighters[0].grounded);
        war.step(Input { weapon: Some(Weapon::Dynamite), ..none() });
        assert!(war.rope.is_some());
        war.step(Input { fire: true, ..none() });
        assert_eq!(war.shells.len(), 1);
        assert!(war.rope.is_some());
        // Espaço de novo solta a corda
        run(&mut war, 5, none());
        war.step(Input { fire: true, ..none() });
        assert!(war.rope.is_none());
        // e outra arma não: trocar solta
        let mut war = flat();
        war.world.land.rect(0, 100, W, 10, 1);
        war.fighters[0].aim = 80.0;
        war.step(Input { weapon: Some(Weapon::Rope), ..none() });
        war.step(Input { fire: true, ..none() });
        run(&mut war, 40, Input { up: true, ..none() });
        war.step(Input { weapon: Some(Weapon::Bazooka), ..none() });
        assert!(war.rope.is_none());
    }

    /// O aviso diz exatamente até onde a água chega, e ela sobe cada vez mais.
    #[test]
    fn the_tide_warns_first_and_speeds_up() {
        let mut war = flat();
        war.rules.set(0, 3);
        let start = war.rules.tide_turn(war.map);
        war.turn = 1;
        assert_eq!(war.tide_mark(), None);
        let round = 2 * war.alive(war.acting().team) as u32;
        war.turn = start - 1;
        let line = war.tide_mark().unwrap();
        let (mut last, mut sea) = (0.0, war.sea_goal);
        for n in 0..round {
            war.turn += 1;
            war.raise_tide();
            let up = sea - war.sea_goal;
            assert!(up > last || up == 14.0, "{n}: {up}");
            assert!(n > 0 || up == 5.0);
            (last, sea) = (up, war.sea_goal);
        }
        assert_eq!(war.sea_goal, line);
        // sobe aos poucos, sem pular
        let before = war.world.sea;
        war.move_tide();
        assert!(before - war.world.sea < 0.5);
        for _ in 0..1000 {
            war.move_tide();
        }
        assert_eq!(war.world.sea, line);
    }

    /// Shift mira devagar, e o jogo lembra o último tiro.
    #[test]
    fn fine_aim_and_the_last_shot_mark() {
        let tilt = |fine| {
            let mut war = flat();
            war.fighters[0].aim = 0.0;
            run(&mut war, 20, Input { up: true, fine, ..none() });
            war.fighters[0].aim
        };
        assert!(tilt(true) > 0.5 && tilt(true) < tilt(false) / 5.0);
        let mut war = flat();
        war.fighters[0].aim = 33.0;
        war.step(none());
        run(&mut war, 30, Input { fire: true, ..none() });
        war.step(none());
        let mark = war.fighters[0].mark.unwrap();
        assert_eq!((mark.aim, mark.dir), (33.0, 1.0));
        assert!(mark.power > 0.1 && mark.power < 1.0);
        until_next_turn(&mut war);
        assert_eq!(war.fighters[0].mark, Some(mark));
        assert!(war.fighters[1..].iter().all(|f| f.mark.is_none()));
    }

    /// O robô atravessa um buraco de corda quando não tem tiro bom.
    #[test]
    fn stunts_are_only_done_when_they_pay_off() {
        let play = |seed: u64| {
            let (mut war, mut bot, mut done) = (War::new(MAPS[seed as usize % MAPS.len()], seed), Bot::new(Level::Hard, seed), 0);
            while !matches!(war.phase, Phase::Over { .. }) {
                let had = bot.stunt.is_some();
                let input = bot.input(&war);
                let (i, hp) = (war.active, war.acting().hp);
                war.step(input);
                if had {
                    // a manobra foi ensaiada: não machuca
                    assert!(war.fighters[i].hp >= hp);
                } else if bot.stunt.is_some() {
                    done += 1;
                }
            }
            done
        };
        let done: i32 = std::thread::scope(|s| {
            let games: Vec<_> = (0..16).map(|seed| s.spawn(move || play(seed))).collect();
            games.into_iter().map(|g| g.join().unwrap()).sum()
        });
        assert!(done > 0, "nunca usou uma ferramenta");
    }

    /// O difícil ganha do fácil na maioria das vezes, e pensar não trava a tela.
    #[test]
    #[ignore = "estatística: cargo test --release bot_levels -- --ignored --nocapture"]
    fn bot_levels() {
        let (mut hard, mut slowest, mut turns) = (0, 0, 0);
        let mut used = [0; WEAPONS.len()];
        for seed in 0..30u64 {
            let mut war = War::new(MAPS[seed as usize % MAPS.len()], seed);
            let mut bots = [Bot::new(Level::Hard, seed), Bot::new(Level::Easy, seed + 99)];
            while !matches!(war.phase, Phase::Over { .. }) {
                let t = std::time::Instant::now();
                let input = bots[war.acting().team].input(&war);
                slowest = slowest.max(t.elapsed().as_micros());
                let before = war.phase;
                war.step(input);
                if before != war.phase && war.noises.drain(..).any(|n| n == Noise::Shot) {
                    used[war.weapon.slot()] += 1;
                }
            }
            turns += war.turn;
            hard += u32::from(matches!(war.phase, Phase::Over { winner: Some(0), .. }));
        }
        eprintln!("difícil {hard}/30, média de {} turnos, pensar no máximo {slowest} µs", turns / 30);
        eprintln!("tiros por arma: {used:?}");
        assert!(hard > 20);
    }
}
