//! Guerra de Clawds: 3 contra 3, por turnos, em cima das janelas abertas e de uma ilha que quebra.
//!
//! Aqui fica só a regra do jogo, sem Windows nem desenho: o terreno, os pulos, o vento, as armas,
//! as explosões, os turnos, a maré e o computador. O desenho fica em `field`.
//!
//! Medidas em pixels do sprite e segundos (y cresce para baixo). A posição de cada Clawd é o meio
//! dos pés.

use crate::geom::{clamp, Rect};
use crate::rng::Rng;

/// Passo fixo da simulação (ms).
pub const STEP_MS: u64 = 16;
const DT: f32 = STEP_MS as f32 / 1000.0;
/// Clawds por time.
pub const TEAM: usize = 3;
pub const MAX_HP: i32 = 100;
pub const TURN_MS: u64 = 30_000;
/// Quanto a faixa do começo do turno fica na tela.
pub const BANNER_MS: u64 = 1600;
/// Resultado na tela antes de acabar.
const END_MS: u64 = 5000;
/// Depois de tudo parar, quanto espera até o próximo turno.
const CALM_MS: u64 = 700;
/// Ninguém para quieto por esse tempo: segue o jogo assim mesmo.
const SETTLE_MAX_MS: u64 = 9000;
/// A partir deste turno a maré sobe um pouco a cada vez (a guerra sempre acaba).
pub const TIDE_TURN: u32 = 16;
const TIDE_STEP: f32 = 9.0;

const GRAVITY: f32 = 320.0;
const WALK: f32 = 34.0;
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
const SHOT: f32 = 430.0;
const CHARGE_MS: f32 = 1300.0;
const AIM_SPEED: f32 = 75.0;
pub const AIM_MIN: f32 = -75.0;
pub const AIM_MAX: f32 = 88.0;
/// Pavio da granada e do gatinho.
const FUSE_MS: u64 = 3000;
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
/// Janela visível com menos que isso não vira chão.
const MIN_LEDGE: f32 = 16.0;
/// Perto do topo da tela não cabe ninguém em cima da janela.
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
    /// Pedaço da bomba tripla (não se escolhe).
    Shard,
}

/// As que dá para escolher, na ordem das teclas.
pub const WEAPONS: [Weapon; 7] = [Weapon::Bazooka, Weapon::Grenade, Weapon::Shove, Weapon::Cat, Weapon::Bird, Weapon::Triple, Weapon::Dynamite];
/// Munição que não acaba.
pub const ENDLESS: u8 = u8::MAX;
/// Com quanto de cada arma um time começa.
const AMMO: [u8; WEAPONS.len()] = [ENDLESS, ENDLESS, ENDLESS, 1, 2, 1, 1];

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
        }
    }

    /// (raio do buraco, dano no meio)
    fn blast(self) -> (f32, f32) {
        match self {
            Weapon::Bazooka => (15.0, 48.0),
            Weapon::Grenade => (17.0, 55.0),
            Weapon::Shove => (0.0, 12.0),
            Weapon::Cat => (23.0, 75.0),
            Weapon::Bird => (16.0, 50.0),
            Weapon::Triple => (12.0, 30.0),
            Weapon::Shard => (11.0, 26.0),
            Weapon::Dynamite => (26.0, 80.0),
        }
    }

    /// Segura para dar força.
    pub fn charges(self) -> bool {
        matches!(self, Weapon::Bazooka | Weapon::Grenade | Weapon::Bird | Weapon::Triple)
    }

    /// Número da arma na rede.
    pub fn code(self) -> u8 {
        if self == Weapon::Shard { WEAPONS.len() as u8 } else { self.slot() as u8 }
    }

    pub fn from_code(n: u64) -> Weapon {
        WEAPONS.get(n as usize).copied().unwrap_or(Weapon::Shard)
    }

    /// Explode no que encostar.
    fn on_contact(self) -> bool {
        matches!(self, Weapon::Bazooka | Weapon::Bird | Weapon::Triple | Weapon::Shard)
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
    pub fire: bool,
    pub skip: bool,
    pub weapon: Option<Weapon>,
}

/// Topo de uma janela aberta: dá para ficar em cima, não quebra, e por baixo passa.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge {
    pub x0: f32,
    pub x1: f32,
    pub y: f32,
}

/// Os pedaços visíveis do topo de cada janela (`wins` de cima para baixo na pilha), em medidas do
/// jogo. `arena` é o campo na tela e `scale` quantos pixels de tela tem cada pixel do sprite.
pub fn ledges(wins: &[Rect], arena: &Rect, scale: f32) -> Vec<Ledge> {
    let height = arena.height() / scale;
    let mut out = Vec::new();
    for (i, w) in wins.iter().enumerate() {
        let y = ((w.top - arena.top) / scale).round();
        if y < HEADROOM || y > height - SEA - 6.0 {
            continue;
        }
        let mut parts = vec![(w.left.max(arena.left), w.right.min(arena.right))];
        for over in wins[..i].iter().filter(|o| o.top <= w.top && o.bottom > w.top) {
            parts = parts
                .into_iter()
                .flat_map(|(a, b)| [(a, b.min(over.left)), (a.max(over.right), b)])
                .filter(|(a, b)| b > a)
                .collect();
        }
        for (a, b) in parts {
            let (x0, x1) = (((a - arena.left) / scale).round(), ((b - arena.left) / scale).round());
            if x1 - x0 >= MIN_LEDGE {
                out.push(Ledge { x0, x1, y });
            }
        }
    }
    out
}

/// O chão de terra, pixel por pixel do sprite.
#[derive(Clone, PartialEq)]
pub struct Land {
    pub w: i32,
    pub h: i32,
    cells: Vec<bool>,
}

impl Land {
    fn empty(w: i32, h: i32) -> Land {
        Land { w, h, cells: vec![false; (w * h) as usize] }
    }

    pub fn at(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h && self.cells[(y * self.w + x) as usize]
    }

    fn set(&mut self, x: i32, y: i32, on: bool) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.cells[(y * self.w + x) as usize] = on;
        }
    }

    /// Morros separados por água e umas ilhas voando.
    fn generate(w: i32, h: i32, rng: &mut Rng) -> Land {
        let mut land = Land::empty(w, h);
        let (wf, hf) = (w as f32, h as f32);
        let (a, b, c) = (rng.next() * 6.3, rng.next() * 6.3, rng.next() * 6.3);
        // dois canais de água, um de cada lado do meio
        let gaps = [wf * (0.26 + 0.1 * rng.next()), wf * (0.64 + 0.1 * rng.next())];
        let margin = wf * 0.04;
        for x in 0..w {
            let xf = x as f32;
            let wave = (xf / 47.0 + a).sin() * 0.45 + (xf / 21.0 + b).sin() * 0.2 + (xf / 90.0 + c).sin() * 0.35;
            let mut tall = hf * (0.27 + 0.12 * wave);
            let shore = gaps.iter().map(|g| (xf - g).abs() - 9.0).fold(f32::MAX, f32::min).min(xf - margin).min(wf - margin - xf);
            if shore <= 0.0 {
                continue;
            }
            // a beirada é arredondada
            tall *= clamp(shore / 14.0, 0.0, 1.0).sqrt();
            for y in (hf - tall) as i32..h {
                land.set(x, y, true);
            }
        }
        let isles = (w / 130).clamp(2, 5);
        for i in 0..isles {
            let cx = wf * (i as f32 + 0.5 + 0.4 * (rng.next() - 0.5)) / isles as f32;
            let cy = hf * (0.34 + 0.2 * rng.next());
            let (rx, ry) = (20.0 + 14.0 * rng.next(), 9.0 + 5.0 * rng.next());
            for y in 0..ry as i32 {
                let k = 1.0 - (y as f32 / ry).powi(2);
                let half = (rx * k.sqrt()) as i32;
                for x in -half..=half {
                    land.set(cx as i32 + x, cy as i32 + y, true);
                }
            }
        }
        land
    }

    /// Duas ilhas lado a lado, uma por monitor, com um canal no meio.
    fn beside(left: &Land, right: &Land) -> Land {
        let mut land = Land::empty(left.w + right.w, left.h);
        for y in 0..left.h {
            for x in 0..left.w {
                land.set(x, y, left.at(x, y));
            }
            for x in 0..right.w {
                land.set(left.w + x, y, right.at(x, y));
            }
        }
        land
    }

    fn carve(&mut self, cx: f32, cy: f32, r: f32) {
        for y in (cy - r) as i32..=(cy + r) as i32 {
            for x in (cx - r) as i32..=(cx + r) as i32 {
                if (x as f32 - cx).hypot(y as f32 - cy) <= r {
                    self.set(x, y, false);
                }
            }
        }
    }
}

/// O que segura e o que barra: a terra e o topo das janelas.
#[derive(Clone)]
pub struct World {
    pub land: Land,
    pub ledges: Vec<Ledge>,
    /// Linha da água.
    pub sea: f32,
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
        (xi - HALF..=xi + HALF).any(|cx| self.land.at(cx, yi)) || self.on_ledge(x, yi as f32, yi as f32)
    }

    /// Descendo de `y0` para `y1`, passa pelo topo de uma janela?
    fn on_ledge(&self, x: f32, y0: f32, y1: f32) -> bool {
        self.ledges.iter().any(|l| x >= l.x0 - 2.0 && x <= l.x1 + 2.0 && y0 <= l.y && y1 >= l.y)
    }

    /// Descendo de `y0` para `y1`, o topo da janela em que bate.
    fn ledge_between(&self, x: f32, y0: f32, y1: f32) -> Option<f32> {
        self.ledges
            .iter()
            .filter(|l| x >= l.x0 - 2.0 && x <= l.x1 + 2.0 && y0 <= l.y && y1 >= l.y)
            .map(|l| l.y)
            .min_by(f32::total_cmp)
    }

    fn outside(&self, x: f32, y: f32) -> bool {
        y >= self.sea || x < -40.0 || x > self.land.w as f32 + 40.0
    }
}

#[derive(Clone, Debug)]
pub struct Fighter {
    pub team: usize,
    pub name: &'static str,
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

/// Guerra pela rede: o campo tem a largura dos dois monitores, um do lado do outro.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setup {
    /// Largura de cada monitor, em pixels do sprite: o de quem convidou e o de quem aceitou.
    pub halves: [i32; 2],
    pub h: i32,
    /// O monitor de quem convidou é o da esquerda.
    pub host_left: bool,
    pub seed: u64,
}

impl Setup {
    /// Começo e largura do monitor do time (0: quem convidou).
    pub fn half(&self, team: usize) -> (i32, i32) {
        let left = (team == 0) == self.host_left;
        (if left { 0 } else { self.halves[1 - team] }, self.halves[team])
    }
}

pub struct War {
    pub world: World,
    pub fighters: Vec<Fighter>,
    pub shells: Vec<Shell>,
    pub crates: Vec<Crate>,
    pub effects: Vec<Effect>,
    pub noises: Vec<Noise>,
    pub dirty: Vec<Dirty>,
    /// Todos os buracos abertos até agora (x, y, raio): é assim que a terra viaja pela rede.
    pub holes: Vec<(f32, f32, f32)>,
    /// Velocidade do tiro mais forte: cresce com o campo.
    force: f32,
    pub phase: Phase,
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

const NAMES: [[&str; TEAM]; 2] = [["Paçoca", "Pipoca", "Tapioca"], ["Boleto", "Segunda", "Reunião"]];

impl War {
    /// Campo de `w` × `h` pixels do sprite, com as janelas que estão abertas.
    pub fn new(w: i32, h: i32, ledges: Vec<Ledge>, seed: u64) -> War {
        let mut rng = Rng::new(seed);
        let land = Land::generate(w, h, &mut rng);
        War::start(land, ledges, None, rng)
    }

    /// Campo de dois monitores: cada time nasce no seu.
    pub fn online(setup: &Setup) -> War {
        let mut rng = Rng::new(setup.seed);
        let (a, b) = if setup.host_left { (0, 1) } else { (1, 0) };
        let left = Land::generate(setup.halves[a], setup.h, &mut rng);
        let right = Land::generate(setup.halves[b], setup.h, &mut rng);
        War::start(Land::beside(&left, &right), Vec::new(), Some([setup.half(0), setup.half(1)]), rng)
    }

    fn start(land: Land, ledges: Vec<Ledge>, homes: Option<[(i32, i32); 2]>, rng: Rng) -> War {
        let (w, h) = (land.w, land.h);
        let world = World { land, ledges, sea: h as f32 - SEA };
        let mut war = War {
            world,
            fighters: Vec::new(),
            shells: Vec::new(),
            crates: Vec::new(),
            effects: Vec::new(),
            noises: Vec::new(),
            dirty: Vec::new(),
            holes: Vec::new(),
            force: SHOT,
            phase: Phase::Flying,
            active: 0,
            turn: 0,
            turn_at: 0,
            weapon: Weapon::Bazooka,
            charge: None,
            wind: 0.0,
            ammo: [AMMO; 2],
            now: 0,
            next: [0; 2],
            prev: Input::default(),
            armed: false,
            rng,
        };
        if homes.is_some() {
            // dá para acertar de uma ponta à outra
            war.force = (w as f32 * GRAVITY * 0.95).sqrt().max(SHOT);
        }
        war.place(homes);
        let first = usize::from(war.rng.chance(0.5));
        war.active = TEAM * first;
        war.next[first] = 1;
        war.begin_turn();
        war
    }

    /// Espalha os times pelo campo, misturados e longe um do outro.
    fn place(&mut self, homes: Option<[(i32, i32); 2]>) {
        let n = TEAM * 2;
        let w = self.world.land.w as f32;
        let swap = usize::from(self.rng.chance(0.5));
        for i in 0..n {
            // uma faixa do campo para cada um, alternando os times
            let slot = (i % TEAM * 2 + (i / TEAM + swap) % 2) as f32;
            let lane = w * 0.88 / n as f32;
            let (start, lane) = match homes {
                Some(h) => (h[i / TEAM].0 as f32 + h[i / TEAM].1 as f32 * 0.08, h[i / TEAM].1 as f32 * 0.84 / TEAM as f32),
                None => (w * 0.06, lane),
            };
            let slot = if homes.is_some() { (i % TEAM) as f32 } else { slot };
            let mut spot = None;
            for try_ in 0..40 {
                let x = (start + lane * (slot + 0.1 + 0.8 * self.rng.next())).round();
                let tops = self.standing(x);
                if !tops.is_empty() {
                    let pick = ((self.rng.next() * tops.len() as f32) as usize).min(tops.len() - 1);
                    spot = Some((x, tops[pick]));
                    // evita nascer na beirinha da água
                    if try_ > 25 || (self.world.support(x - 7.0, tops[pick]) && self.world.support(x + 7.0, tops[pick])) {
                        break;
                    }
                }
            }
            let (x, y) = spot.unwrap_or((start + lane * (slot + 0.5), 20.0));
            self.fighters.push(Fighter {
                team: i / TEAM,
                name: NAMES[i / TEAM][i % TEAM],
                x,
                y,
                vx: 0.0,
                vy: 0.0,
                grounded: false,
                dir: if x < w / 2.0 { 1.0 } else { -1.0 },
                hp: MAX_HP,
                alive: true,
                aim: 35.0,
                walking: false,
                hurt_until: 0,
            });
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
        self.turn >= TIDE_TURN
    }

    fn begin_turn(&mut self) {
        self.turn += 1;
        self.turn_at = self.now;
        self.wind = (self.rng.next() * 2.0 - 1.0).clamp(-1.0, 1.0);
        self.weapon = Weapon::Bazooka;
        self.charge = None;
        self.armed = false;
        self.phase = Phase::Turn { until: self.now + TURN_MS };
        if self.tide() {
            self.world.sea -= TIDE_STEP;
        }
        if self.turn > 1 && self.crates.len() < MAX_CRATES && self.rng.chance(CRATE_CHANCE) {
            self.drop_crate();
        }
    }

    /// Uma caixa desce onde tem chão.
    fn drop_crate(&mut self) {
        let loot = if self.rng.chance(0.4) {
            Loot::Health
        } else {
            let scarce: Vec<Weapon> = WEAPONS.into_iter().filter(|w| AMMO[w.slot()] != ENDLESS).collect();
            Loot::Weapon(scarce[((self.rng.next() * scarce.len() as f32) as usize).min(scarce.len() - 1)])
        };
        for _ in 0..20 {
            let x = (self.world.land.w as f32 * (0.06 + 0.88 * self.rng.next())).round();
            if !self.standing(x).is_empty() {
                self.crates.push(Crate { x, y: 0.0, loot, grounded: false });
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
                    Loot::Health => f.hp = (f.hp + HEAL).min(MAX_HP),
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
        self.ammo[team][w.slot()] > 0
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
        let pick = (0..TEAM).map(|i| (self.next[team] + i) % TEAM).find(|&i| self.fighters[team * TEAM + i].alive).unwrap_or(0);
        self.next[team] = (pick + 1) % TEAM;
        self.active = team * TEAM + pick;
        self.begin_turn();
    }

    fn settle(&mut self) {
        self.charge = None;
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
        self.effects.retain(|e| now < e.at + FX_MS);
        if let Phase::Turn { until } = self.phase {
            self.play(input, until);
        }
        // largou a dinamite: corre!
        if self.phase == Phase::Flying && self.shells.iter().any(|s| s.weapon == Weapon::Dynamite) {
            self.steer(input);
        }
        self.prev = input;
        for i in 0..self.fighters.len() {
            self.move_fighter(i);
        }
        self.move_shells(input);
        self.move_crates();
        match self.phase {
            // caiu na água ou se machucou na própria vez: acabou a vez
            Phase::Turn { .. } if !self.acting().alive || self.acting().hurt_until > now => self.settle(),
            Phase::Flying if self.shells.is_empty() => self.settle(),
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
        if let Some(w) = input.weapon.filter(|_| self.charge.is_none()) {
            let team = self.fighters[self.active].team;
            if self.has(team, w) {
                self.weapon = w;
            }
        }
        if input.skip && !self.prev.skip {
            self.settle();
            return;
        }
        let f = &mut self.fighters[self.active];
        f.walking = false;
        if input.up != input.down {
            let d = if input.up { 1.0 } else { -1.0 };
            f.aim = clamp(f.aim + d * AIM_SPEED * DT, AIM_MIN, AIM_MAX);
        }
        if self.charge.is_none() {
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
        } else if pressed && self.fighters[self.active].grounded {
            if self.weapon.charges() {
                self.charge = Some(0.0);
            } else {
                self.fire(1.0);
            }
        }
    }

    /// Andar e pular de quem está jogando.
    fn steer(&mut self, input: Input) {
        let f = &mut self.fighters[self.active];
        f.walking = false;
        if f.grounded {
            if input.jump && !self.prev.jump {
                f.vx = JUMP_VX * f.dir;
                f.vy = -JUMP_VY;
                f.grounded = false;
            } else if input.left != input.right {
                f.dir = if input.right { 1.0 } else { -1.0 };
                f.walking = true;
                self.walk(self.active);
            }
        }
    }

    fn walk(&mut self, i: usize) {
        let f = &self.fighters[i];
        if let Some((x, y)) = step_along(&self.world, f.x, f.y, f.dir * WALK * DT) {
            let f = &mut self.fighters[i];
            f.x = x;
            f.y = y;
        }
    }

    fn fire(&mut self, power: f32) {
        self.charge = None;
        self.noises.push(Noise::Shot);
        let i = self.active;
        let f = self.fighters[i].clone();
        if self.weapon == Weapon::Shove {
            self.shove(i);
            self.settle();
            return;
        }
        let left = &mut self.ammo[f.team][self.weapon.slot()];
        if *left != ENDLESS {
            *left = left.saturating_sub(1);
        }
        self.shells.push(shot(&f, i, self.weapon, power, self.force));
        self.phase = Phase::Flying;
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

    /// Abre um buraco na terra.
    pub fn dig(&mut self, x: f32, y: f32, r: f32) {
        self.world.land.carve(x, y, r);
        let e = r as i32 + 5;
        self.dirty.push((x as i32 - e, y as i32 - e, x as i32 + e, y as i32 + e));
        self.holes.push((x, y, r));
    }

    /// O time desistiu: o outro ganha na hora.
    pub fn forfeit(&mut self, team: usize) {
        if !matches!(self.phase, Phase::Over { .. }) {
            self.charge = None;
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
        // caixa atingida explode também
        while let Some(i) = self.crates.iter().position(|c| (c.x - x).hypot(c.y - 4.0 - y) < r + 4.0) {
            let c = self.crates.remove(i);
            self.explode(c.x, c.y - 4.0, 12.0, 25.0);
        }
    }

    fn drown(&mut self, i: usize) {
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
        f.vy = (f.vy + GRAVITY * DT).min(520.0);
        let steps = ((f.vx.abs().max(f.vy.abs()) * DT).ceil() as i32).max(1);
        let (sx, sy) = (f.vx * DT / steps as f32, f.vy * DT / steps as f32);
        let mut crash = 0.0;
        for _ in 0..steps {
            if f.vx != 0.0 {
                if self.world.blocked(f.x + sx, f.y) && !self.world.blocked(f.x, f.y) {
                    f.vx = 0.0;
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
            let ledge = self.world.ledge_between(f.x, f.y, y);
            if ledge.is_some() || self.world.blocked(f.x, y) || self.world.support(f.x, y) {
                f.y = ledge.unwrap_or(y).round();
                // ficou um pouco dentro da terra: sobe até a superfície
                for _ in 0..TALL {
                    if !self.world.blocked(f.x, f.y) {
                        break;
                    }
                    f.y -= 1.0;
                }
                crash = f.vy;
                if f.vx.abs() > 70.0 {
                    // vem rolando: quica
                    f.vx *= 0.45;
                    f.vy *= -0.25;
                } else {
                    f.vx = 0.0;
                    f.vy = 0.0;
                    f.grounded = true;
                }
                break;
            }
            f.y = y;
        }
        let (x, y) = (f.x, f.y);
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
                    if s.weapon == Weapon::Triple {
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
        let moving = self.fighters.iter().any(|f| f.alive && !f.grounded);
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
    if weapon == Weapon::Cat {
        return Shell { weapon, x: f.x + f.dir * 3.0, y: f.y, vx: f.dir * 58.0, vy: -40.0, age: 0, owner, dive: false, grounded: false };
    }
    if weapon == Weapon::Dynamite {
        return Shell { weapon, x: f.x + f.dir * 2.0, y: f.y - 2.0, vx: 0.0, vy: 0.0, age: 0, owner, dive: false, grounded: false };
    }
    Shell { weapon, x, y, vx: dx * v, vy: dy * v, age: 0, owner, dive: false, grounded: false }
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
            s.vy += GRAVITY * DT;
            if !world.blocked(s.x + s.vx * DT, s.y) {
                s.x += s.vx * DT;
            } else if s.vy > 0.0 && world.support(s.x, s.y) {
                // não passa nem pulando: vira para o outro lado
                s.vx = -s.vx;
            }
            let n = (s.vy.abs() * DT).ceil().max(1.0);
            for _ in 0..n as i32 {
                let y = s.y + s.vy * DT / n;
                if s.vy >= 0.0 && (world.ledge_between(s.x, s.y, y).is_some() || world.support(s.x, y)) {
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

    let fuse = if s.weapon == Weapon::Dynamite { DYNAMITE_MS } else { FUSE_MS };
    // batendo asas, o passarinho cai devagar
    s.vy += GRAVITY * DT * if s.weapon == Weapon::Bird && !s.dive { 0.5 } else { 1.0 };
    if matches!(s.weapon, Weapon::Bazooka | Weapon::Triple) {
        s.vx += wind * 95.0 * DT;
    } else if !s.weapon.on_contact() && s.age >= fuse {
        return Flight::Boom;
    }
    let n = (s.vx.abs().max(s.vy.abs()) * DT).ceil().max(1.0);
    for _ in 0..n as i32 {
        let (x, y) = (s.x + s.vx * DT / n, s.y + s.vy * DT / n);
        let ledge = s.vy > 0.0 && world.ledge_between(x, s.y, y).is_some();
        if s.weapon.on_contact() {
            s.x = x;
            s.y = y;
            if ledge || hit(x, y) || touches(s) {
                return Flight::Boom;
            }
            continue;
        }
        // granada: quica no que encontrar
        let (side, floor) = (hit(x, s.y), ledge || hit(s.x, y));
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
    ready_at: u64,
    stuck: (f32, u64),
}

impl Bot {
    pub fn new(level: Level, seed: u64) -> Bot {
        Bot { rng: Rng::new(seed ^ 0x5eed), level, turn: 0, plan: None, walk_until: 0, walks: 0, ready_at: 0, stuck: (0.0, 0) }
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
            // pensa um pouco, para dar para ver de quem é a vez
            self.ready_at = war.now + 900 + (self.rng.next() * 700.0) as u64;
            if near_crate(war).is_some() {
                self.walk_until = self.ready_at + 2200;
                self.stuck = (war.acting().x, war.now);
            }
        }
        let me = war.acting();
        if war.now < self.ready_at || !me.grounded {
            return input;
        }
        if war.now < self.walk_until {
            return self.walk(war);
        }
        let Some(plan) = self.plan else {
            let best = self.think(war);
            let good = best.is_some_and(|p| p.score >= 18.0);
            if !good && self.walks < 3 {
                self.walks += 1;
                self.walk_until = war.now + 1300;
                self.stuck = (me.x, war.now);
                return input;
            }
            match best.filter(|p| p.score > 0.0) {
                Some(p) => self.plan = Some(self.sloppy(p)),
                None => input.skip = true,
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
        input.fire = war.charge.is_none_or(|c| c < plan.power);
        input
    }

    /// Depois do tiro: mergulha o passarinho na hora certa e foge da dinamite.
    fn follow(&self, war: &War) -> Input {
        let mut input = Input::default();
        let (Some(s), Some(plan)) = (war.shells.first(), self.plan) else { return input };
        match s.weapon {
            Weapon::Bird => input.fire = plan.dive.is_some_and(|at| s.age + STEP_MS >= at),
            Weapon::Dynamite => {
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
        input.right = dir > 0.0;
        input.left = !input.right;
        if war.now > self.stuck.1 + 300 {
            if (me.x - self.stuck.0).abs() < 2.0 && ground(20.0) {
                input.jump = true;
            }
            self.stuck = (me.x, war.now);
        }
        input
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
            for weapon in [Some(Weapon::Bazooka), Some(Weapon::Grenade), triple].into_iter().flatten() {
                for a in 0..18 {
                    f.aim = -25.0 + a as f32 * 6.5;
                    for p in 1..=11 {
                        let power = p as f32 / 11.0;
                        if let Some((x, y)) = land_at(war, &f, weapon, power) {
                            // os pedaços da tripla espalham: vale mais, mas longe de mim
                            let score = Self::worth(war, x, y, weapon);
                            let score = match weapon {
                                Weapon::Triple if (x - me.x).hypot(y - me.y) < 60.0 => 0.0,
                                Weapon::Triple => score * 1.7,
                                _ => score,
                            };
                            keep(Plan { weapon, dir, aim: f.aim, power, score, dive: None });
                        }
                    }
                }
            }
            // empurrão: vale muito se tem água ou buraco do outro lado
            f.aim = 25.0;
            for foe in war.fighters.iter().filter(|o| o.team != me.team && in_reach(&f, o)) {
                let far = foe.x + dir * 55.0;
                let wet = !(0..90).any(|d| war.world.support(far, foe.y - 10.0 + d as f32) && foe.y - 10.0 + (d as f32) < war.world.sea);
                keep(Plan { weapon: Weapon::Shove, dir, aim: 25.0, power: 1.0, score: if wet { 120.0 } else { 16.0 }, dive: None });
            }
            if self.level != Level::Easy && war.has(me.team, Weapon::Bird) {
                for a in 0..9 {
                    f.aim = 5.0 + a as f32 * 8.0;
                    for p in 2..=8 {
                        let power = p as f32 / 8.0;
                        if let Some((at, x, y)) = dive_at(war, &f, power) {
                            // empatou com arma que não acaba: guarda o passarinho
                            keep(Plan { weapon: Weapon::Bird, dir, aim: f.aim, power, score: Self::worth(war, x, y, Weapon::Bird) - 8.0, dive: Some(at) });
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
                keep(Plan { weapon: Weapon::Dynamite, dir, aim: me.aim, power: 1.0, score: gain, dive: None });
            }
            if war.has(me.team, Weapon::Cat) && self.level != Level::Easy {
                f.aim = me.aim;
                if let Some((x, y)) = land_at(war, &f, Weapon::Cat, 1.0) {
                    keep(Plan { weapon: Weapon::Cat, dir, aim: me.aim, power: 1.0, score: Self::worth(war, x, y, Weapon::Cat), dive: None });
                }
            }
        }
        best
    }

    /// Erra um pouco, conforme o nível.
    fn sloppy(&mut self, mut p: Plan) -> Plan {
        if !p.weapon.charges() {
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
    let mut s = shot(f, war.active, weapon, power, war.force);
    for _ in 0..800 {
        match fly(&war.world, &war.fighters, &mut s, war.wind) {
            Flight::On => {}
            Flight::Boom => return Some((s.x, s.y)),
            Flight::Gone => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: i32 = 640;
    const H: i32 = 340;

    fn none() -> Input {
        Input::default()
    }

    /// Campo liso (chão em y = 200), só com quem o teste puser.
    fn flat() -> War {
        let mut war = War::new(W, H, Vec::new(), 7);
        war.world.land = Land::empty(W, H);
        for x in 0..W {
            for y in 200..H {
                war.world.land.set(x, y, true);
            }
        }
        for (i, f) in war.fighters.iter_mut().enumerate() {
            f.x = 60.0 + i as f32 * 90.0;
            f.y = 200.0;
            f.grounded = true;
            f.dir = 1.0;
        }
        war.active = 0;
        war.wind = 0.0;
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
    fn everyone_starts_on_solid_ground() {
        for seed in 0..60 {
            let mut war = War::new(W, H, Vec::new(), seed);
            run(&mut war, 60, none());
            for f in &war.fighters {
                assert!(f.alive && f.grounded && f.hp == MAX_HP, "semente {seed}: {f:?}");
            }
        }
    }

    #[test]
    fn small_and_large_fields_work() {
        for (w, h) in [(200, 120), (400, 200), (1300, 400)] {
            let war = War::new(w, h, Vec::new(), 3);
            assert_eq!(war.fighters.len(), 2 * TEAM);
        }
    }

    #[test]
    fn walks_jumps_and_climbs_small_steps() {
        let mut war = flat();
        for x in 80..W {
            for y in 197..200 {
                war.world.land.set(x, y, true);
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

    #[test]
    fn a_wall_stops_the_walk() {
        let mut war = flat();
        for y in 170..200 {
            war.world.land.set(80, y, true);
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
        run(&mut war, (TURN_MS / STEP_MS) as usize + 2, none());
        assert!(!matches!(war.phase, Phase::Turn { .. }));
    }

    #[test]
    fn shove_throws_the_neighbour_into_the_sea() {
        let mut war = flat();
        for x in 85..W {
            for y in 0..H {
                war.world.land.set(x, y, false);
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
        war.phase = Phase::Turn { until: war.now + TURN_MS };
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
    fn online_teams_start_on_their_own_monitor_and_shots_cross() {
        for seed in 0..30 {
            for host_left in [true, false] {
                let setup = Setup { halves: [480, 400], h: 240, host_left, seed };
                let mut war = War::online(&setup);
                assert_eq!((war.world.land.w, war.world.land.h), (880, 240));
                run(&mut war, 60, none());
                for f in &war.fighters {
                    let (x0, w) = setup.half(f.team);
                    assert!(f.alive && f.grounded && f.x > x0 as f32 && f.x < (x0 + w) as f32, "{seed} {f:?}");
                }
            }
        }
        // de uma ponta à outra
        let mut war = War::online(&Setup { halves: [480, 480], h: 240, host_left: true, seed: 1 });
        war.wind = 0.0;
        war.world.land = Land::empty(960, 240);
        for x in 0..960 {
            war.world.land.set(x, 200, true);
        }
        let mut f = war.fighters[0].clone();
        (f.x, f.y, f.aim, f.dir) = (40.0, 200.0, 45.0, 1.0);
        war.fighters.clear();
        war.fighters.push(f.clone());
        war.active = 0;
        assert!(land_at(&war, &f, Weapon::Bazooka, 0.96).unwrap().0 > 850.0);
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
    fn windows_hold_and_closing_one_drops_whoever_is_on_it() {
        let mut war = flat();
        war.world.ledges = vec![Ledge { x0: 100.0, x1: 300.0, y: 150.0 }];
        war.fighters[1].y = 120.0;
        war.fighters[1].grounded = false;
        run(&mut war, 60, none());
        assert_eq!((war.fighters[1].y, war.fighters[1].grounded), (150.0, true));
        war.world.ledges.clear();
        run(&mut war, 60, none());
        assert_eq!(war.fighters[1].y, 200.0);
    }

    #[test]
    fn only_the_visible_part_of_a_window_top_counts() {
        let arena = Rect::new(100.0, 0.0, 2020.0, 1020.0);
        let win = |l, t, r, b| Rect::new(l, t, r, b);
        // a da frente tampa o meio do topo da de trás
        let got = ledges(&[win(700.0, 200.0, 1000.0, 900.0), win(400.0, 300.0, 1600.0, 800.0)], &arena, 3.0);
        assert_eq!(
            got,
            vec![
                Ledge { x0: 200.0, x1: 300.0, y: 67.0 },
                Ledge { x0: 100.0, x1: 200.0, y: 100.0 },
                Ledge { x0: 300.0, x1: 500.0, y: 100.0 },
            ]
        );
        // maximizada na frente: tampa tudo e não tem espaço em cima
        assert!(ledges(&[win(100.0, 0.0, 2020.0, 1020.0), win(400.0, 300.0, 1600.0, 800.0)], &arena, 3.0).is_empty());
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
        for seed in 0..6 {
            let ledges = if seed % 2 == 0 { Vec::new() } else { vec![Ledge { x0: 150.0, x1: 420.0, y: 120.0 }] };
            let mut war = War::new(480, 260, ledges, seed);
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

    /// O difícil ganha do fácil na maioria das vezes, e pensar não trava a tela.
    #[test]
    #[ignore = "estatística: cargo test --release bot_levels -- --ignored --nocapture"]
    fn bot_levels() {
        let (mut hard, mut slowest, mut turns) = (0, 0, 0);
        let mut used = [0; WEAPONS.len()];
        for seed in 0..30u64 {
            let mut war = War::new(W, H, Vec::new(), seed);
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
