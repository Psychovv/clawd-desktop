//! O Clawd em pixel art e todas as animações (as mesmas do Orbit, portadas do CSS para código).
//! Coordenadas em "pixels do sprite": o corpo ocupa 20 × 16; objetos passam desse quadro para o lado.
//! O gatinho (`cat`) usa as mesmas poses e objetos, com o corpo dele.

mod cat;
mod gear;
pub use gear::beam;

use crate::life::Face;
use crate::season::Season;
use crate::behavior::{self, Action::{self, *}};
use crate::canvas::Canvas;

pub const W: f32 = 20.0;
pub const H: f32 = 16.0;

pub const ORANGE: u32 = 0xffd97757;
/// Cores dos Clawds dos colegas no modo online (o seu continua laranja).
/// Cores que dá para escolher no menu (a primeira é a original).
#[cfg_attr(not(windows), allow(dead_code))]
pub const COLORS: [(&str, u32); 7] = [
    ("Laranja (original)", ORANGE),
    ("Azul", PALETTE[0]),
    ("Verde", PALETTE[1]),
    ("Roxo", PALETTE[2]),
    ("Rosa", PALETTE[3]),
    ("Amarelo", PALETTE[4]),
    ("Ciano", PALETTE[5]),
];
pub const PALETTE: [u32; 6] = [0xff5b8def, 0xff4cc38a, 0xffa77bf3, 0xffef6fa8, 0xffe6c14a, 0xff3fc1c9];
const EYE: u32 = 0xff1b1411;

/// Qual bichinho: o Clawd (original) ou o gatinho. Os dois fazem todas as animações.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Clawd,
    Cat,
}

/// Bichinhos que dá para escolher no menu (o primeiro é o original).
#[cfg_attr(not(windows), allow(dead_code))]
pub const KINDS: [(&str, Kind); 2] = [("Clawd (original)", Kind::Clawd), ("Gatinho", Kind::Cat)];

impl Kind {
    /// Nome na rede e no config.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Clawd => "clawd",
            Kind::Cat => "gato",
        }
    }

    pub fn from_id(s: &str) -> Kind {
        match s {
            "gato" => Kind::Cat,
            _ => Kind::Clawd,
        }
    }

    /// Topo da cabeça (pixels do sprite): onde o balão aponta e a barra de vida fica.
    pub fn head_top(self) -> f32 {
        match self {
            Kind::Clawd => 6.0,
            // as orelhas do gatinho vão até o y 0
            Kind::Cat => 2.0,
        }
    }
}

/// Visual que dá para usar depois de vencer duelos (aparece em todo lugar, inclusive na tela
/// dos colegas). Quando cada um libera fica em `skins`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Skin {
    #[default]
    None,
    /// Faixa vermelha na testa.
    Bandana,
    /// Óculos escuros.
    Shades,
    /// Capa de herói.
    Cape,
    /// Aura de fogo em volta.
    Fire,
    /// Moicano loiro em pé (sai com 15 embaixadinhas seguidas).
    Mohawk,
    /// Coroa dourada.
    Crown,
    /// O corpo inteiro dourado e brilhando.
    Gold,
    /// Louros e medalha: só para quem ganhou um torneio.
    Champion,
    /// Capacete de soldado (as seis últimas saem da Guerra de Clawds).
    Helmet,
    /// Chapéu de pirata e tapa-olho.
    Pirate,
    /// Fantasia de minhoca.
    Worm,
    /// Capacete viking, com chifres.
    Viking,
    /// Capacete de astronauta.
    Astronaut,
    /// Quepe e ombreiras de general.
    General,
}

/// Todas, na ordem em que vão sendo liberadas.
pub const SKINS: [Skin; 14] = [
    Skin::Bandana,
    Skin::Shades,
    Skin::Cape,
    Skin::Fire,
    Skin::Mohawk,
    Skin::Crown,
    Skin::Gold,
    Skin::Champion,
    Skin::Helmet,
    Skin::Pirate,
    Skin::Worm,
    Skin::Viking,
    Skin::Astronaut,
    Skin::General,
];

/// Dourado das skins.
const GOLD: u32 = 0xffe8b923;
/// Rosa da minhoca.
const WORM: u32 = 0xfff29a9a;

impl Skin {
    /// Nome na rede e no config.
    pub fn id(self) -> &'static str {
        match self {
            Skin::None => "",
            Skin::Bandana => "faixa",
            Skin::Shades => "oculos",
            Skin::Cape => "capa",
            Skin::Fire => "fogo",
            Skin::Mohawk => "moicano",
            Skin::Crown => "coroa",
            Skin::Gold => "dourado",
            Skin::Champion => "campeao",
            Skin::Helmet => "soldado",
            Skin::Pirate => "pirata",
            Skin::Worm => "minhoca",
            Skin::Viking => "viking",
            Skin::Astronaut => "astronauta",
            Skin::General => "general",
        }
    }

    pub fn from_id(s: &str) -> Skin {
        SKINS.into_iter().find(|k| k.id() == s).unwrap_or(Skin::None)
    }

    pub fn name(self) -> &'static str {
        match self {
            Skin::None => "Nenhuma",
            Skin::Bandana => "Faixa de lutador",
            Skin::Shades => "Óculos escuros",
            Skin::Cape => "Capa de herói",
            Skin::Fire => "Aura de fogo",
            Skin::Mohawk => "Moicano",
            Skin::Crown => "Coroa",
            Skin::Gold => "Dourado",
            Skin::Champion => "Campeão",
            Skin::Helmet => "Soldado",
            Skin::Pirate => "Pirata",
            Skin::Worm => "Minhoca",
            Skin::Viking => "Viking",
            Skin::Astronaut => "Astronauta",
            Skin::General => "General",
        }
    }

    /// Quanto sobe acima da cabeça (o balão e a barra de vida sobem junto).
    pub fn above_head(self) -> f32 {
        if matches!(self, Skin::Crown | Skin::Mohawk | Skin::Helmet | Skin::Pirate | Skin::Viking | Skin::Astronaut | Skin::General) {
            3.0
        } else {
            0.0
        }
    }
}

#[derive(Clone, Copy)]
struct Tf {
    dx: f32,
    dy: f32,
    sx: f32,
    sy: f32,
    cx: f32,
    cy: f32,
}

/// Desenha retângulos do sprite na tela, com escala, espelhamento e uma pilha de deslocamentos
/// (o corpo inteiro, o tronco, um braço…), como os grupos aninhados do SVG original.
pub struct Painter<'a> {
    pub canvas: &'a mut Canvas,
    /// Pixel da tela onde fica o canto de cima/esquerdo do quadro 20 × 16.
    pub ox: f32,
    pub oy: f32,
    /// Pixels de tela por pixel do sprite.
    pub scale: f32,
    pub flip: bool,
    /// Cor do corpo.
    pub body: u32,
    pub kind: Kind,
    /// Visual liberado vencendo duelos.
    pub skin: Skin,
    /// Enfeite da época (gorro de Natal…). Some quando a skin já usa a cabeça.
    pub season: Season,
    /// Cara de agora (cansado, triste, emburrado), quando está parado ou andando.
    pub face: Face,
    /// Noite: touca de dormir (quando não tem outro chapéu).
    pub night: bool,
    /// Em reunião: gravata.
    pub tie: bool,
    /// Sonho dormindo (0 = nenhum).
    pub dream: u8,
    /// Está lutando: o pirata, o viking e o astronauta aparecem com o que usam na briga.
    pub armed: bool,
    stack: Vec<Tf>,
}

impl<'a> Painter<'a> {
    pub fn new(canvas: &'a mut Canvas, ox: f32, oy: f32, scale: f32, flip: bool) -> Self {
        Painter { canvas, ox, oy, scale, flip, body: ORANGE, kind: Kind::Clawd, skin: Skin::None, season: Season::None, face: Face::Normal, night: false, tie: false, dream: 0, armed: false, stack: Vec::with_capacity(4) }
    }

    fn push(&mut self, dx: f32, dy: f32) {
        self.push_scale(dx, dy, 1.0, 1.0, 0.0, 0.0);
    }

    fn push_scale(&mut self, dx: f32, dy: f32, sx: f32, sy: f32, cx: f32, cy: f32) {
        self.stack.push(Tf { dx, dy, sx, sy, cx, cy });
    }

    fn pop(&mut self) {
        self.stack.pop();
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        self.rect_alpha(x, y, w, h, color, 1.0);
    }

    fn rect_alpha(&mut self, x: f32, y: f32, w: f32, h: f32, color: u32, alpha: f32) {
        if alpha <= 0.01 {
            return;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (x, y, x + w, y + h);
        for tf in self.stack.iter().rev() {
            x0 = tf.cx + (x0 - tf.cx) * tf.sx + tf.dx;
            x1 = tf.cx + (x1 - tf.cx) * tf.sx + tf.dx;
            y0 = tf.cy + (y0 - tf.cy) * tf.sy + tf.dy;
            y1 = tf.cy + (y1 - tf.cy) * tf.sy + tf.dy;
        }
        if x1 < x0 {
            std::mem::swap(&mut x0, &mut x1);
        }
        if self.flip {
            let (a, b) = (W - x1, W - x0);
            x0 = a;
            x1 = b;
        }
        let s = self.scale;
        let color = if alpha >= 1.0 { color } else { (((color >> 24) as f32 * alpha) as u32) << 24 | (color & 0xffffff) };
        self.canvas.fill(
            (self.ox + x0 * s).round() as i32,
            (self.oy + y0 * s).round() as i32,
            (self.ox + x1 * s).round() as i32,
            (self.oy + y1 * s).round() as i32,
            color,
        );
    }
}

/* ---------- Tempo ---------- */

/// Fase (0..1) de um ciclo de `period` ms, com deslocamento (atraso negativo do CSS).
fn ph(t: u64, period: u64, offset: i64) -> f32 {
    ((t as i64 + offset).rem_euclid(period as i64)) as f32 / period as f32
}

/// `steps(1, end)`: segura cada quadro-chave até o próximo.
fn st<T: Copy>(p: f32, keys: &[(f32, T)]) -> T {
    let mut v = keys[0].1;
    for &(k, val) in keys {
        if p >= k {
            v = val;
        }
    }
    v
}

/// Interpolação suave entre quadros-chave.
fn lin(p: f32, keys: &[(f32, f32)]) -> f32 {
    if p <= keys[0].0 {
        return keys[0].1;
    }
    for w in keys.windows(2) {
        let ((k0, v0), (k1, v1)) = (w[0], w[1]);
        if p <= k1 {
            let u = if k1 > k0 { (p - k0) / (k1 - k0) } else { 1.0 };
            let u = u * u * (3.0 - 2.0 * u);
            return v0 + (v1 - v0) * u;
        }
    }
    keys[keys.len() - 1].1
}

/* ---------- Pose ---------- */

struct Pose {
    whole: (f32, f32, f32, f32),
    torso: (f32, f32),
    leg_a: f32,
    leg_b: f32,
    arm_l: (f32, f32),
    arm_r: (f32, f32),
    long_arm: bool,
    tool: (f32, f32),
    eyes: (f32, f32),
    eye_sy: f32,
    mouth: Option<f32>,
    /// Sobrancelha brava (batalha).
    brows: bool,
    /// Braço direito esticado (soco), em pixels a mais.
    reach: f32,
    /// Perna esticada para a frente (voadora), em pixels.
    kick: f32,
    eye_color: u32,
    /// Olhos de X (nocaute).
    ko: bool,
}

fn hop(p: f32) -> (f32, f32, f32, f32) {
    (
        0.0,
        lin(p, &[(0.0, 0.0), (0.15, -6.0), (0.45, -12.0), (0.75, -4.0), (0.9, 0.0), (1.0, 0.0)]),
        lin(p, &[(0.0, 1.15), (0.15, 0.9), (0.45, 1.0), (0.75, 1.0), (0.9, 1.15), (1.0, 1.0)]),
        lin(p, &[(0.0, 0.8), (0.15, 1.1), (0.45, 1.0), (0.75, 1.05), (0.9, 0.85), (1.0, 1.0)]),
    )
}

fn pose(action: Action, t: u64, track: (f32, f32)) -> Pose {
    let blink = if (0.93..0.96).contains(&ph(t, 4200, 0)) { 0.5 } else { 1.0 };
    let mut p = Pose {
        whole: (0.0, 0.0, 1.0, 1.0),
        torso: (0.0, 0.0),
        leg_a: 0.0,
        leg_b: 0.0,
        arm_l: (0.0, 0.0),
        arm_r: (0.0, 0.0),
        long_arm: false,
        tool: (0.0, 0.0),
        eyes: if crate::behavior::tracks_cursor(action) { track } else { (0.0, 0.0) },
        eye_sy: blink,
        mouth: None,
        brows: false,
        reach: 0.0,
        kick: 0.0,
        eye_color: EYE,
        ko: false,
    };
    let step = |period: u64, offset: i64| st(ph(t, period, offset), &[(0.0, 0.0), (0.5, -1.0)]);
    let sink = |period: u64, depth: f32| st(ph(t, period, 0), &[(0.0, 0.0), (0.5, depth)]);
    let happy = 0.5;
    match action {
        Idle => p.torso.1 = sink(1600, 1.0),
        Walk => {
            p.leg_a = step(360, 0);
            p.leg_b = step(360, -180);
            p.torso.1 = sink(360, 1.0);
        }
        Look => {
            p.eyes = st(ph(t, 3200, 0), &[(0.0, (0.0, 0.0)), (0.2, (-1.0, 0.0)), (0.45, (1.0, 0.0)), (0.7, (0.0, -1.0)), (0.9, (0.0, 0.0))]);
        }
        Inspect => {
            let q = ph(t, 2600, 0);
            p.arm_r = st(q, &[(0.0, (0.0, -2.0)), (0.25, (-1.0, -3.0)), (0.5, (1.0, -4.0)), (0.75, (0.0, -1.0))]);
            p.tool = p.arm_r;
            p.eyes = st(q, &[(0.0, (1.0, 0.0)), (0.25, (0.0, -1.0)), (0.5, (1.0, -1.0)), (0.75, (1.0, 0.0))]);
        }
        Jump => {
            p.whole = hop(ph(t, 600, 0));
            let a = st(ph(t, 600, 0), &[(0.0, 0.0), (0.15, -2.0), (0.8, 0.0)]);
            p.arm_l.1 = a;
            p.arm_r.1 = a;
        }
        Celebrate => {
            p.whole = hop(ph(t, 600, 0));
            p.arm_l.1 = st(ph(t, 300, 0), &[(0.0, -3.0), (0.5, -4.0)]);
            p.arm_r.1 = st(ph(t, 300, -150), &[(0.0, -3.0), (0.5, -4.0)]);
            p.eye_sy = happy;
        }
        Pet => {
            if t < 600 {
                p.whole = hop(t as f32 / 600.0);
            }
            p.eye_sy = happy;
        }
        Computer => {
            p.long_arm = true;
            p.arm_r.1 = step(200, 0);
            p.arm_l.1 = step(200, -100);
            p.eyes = (1.0, -1.0);
        }
        Telescope => {
            p.arm_r.1 = -2.0;
            p.eyes = (1.0, -1.0);
        }
        Coffee => {
            let q = ph(t, 3600, 0);
            let k = lin(q, &[(0.0, 0.0), (0.55, 0.0), (0.65, 1.0), (0.85, 1.0), (0.95, 0.0), (1.0, 0.0)]);
            p.arm_r = (-2.0 * k, -3.0 * k);
            p.tool = p.arm_r;
            if (0.65..0.85).contains(&q) {
                p.eye_sy = 0.5;
            }
        }
        Read => {
            p.torso.1 = 2.0;
            p.arm_l = (1.0, 1.0);
            p.arm_r = (-1.0, 1.0);
            p.eyes = st(ph(t, 2400, 0), &[(0.0, (-1.0, 0.0)), (0.5, (1.0, 0.0))]);
        }
        Dance => {
            let q = ph(t, 800, 0);
            let (dx, dy) = st(q, &[(0.0, (-1.0, 0.0)), (0.25, (0.0, -1.0)), (0.5, (1.0, 0.0)), (0.75, (0.0, -1.0))]);
            p.whole = (dx, dy, 1.0, 1.0);
            p.arm_l.1 = st(q, &[(0.0, -3.0), (0.5, 0.0)]);
            p.arm_r.1 = st(ph(t, 800, -400), &[(0.0, -3.0), (0.5, 0.0)]);
        }
        Sleep => {
            p.torso.1 = st(ph(t, 3000, 0), &[(0.0, 3.0), (0.5, 2.0)]);
            p.eye_sy = 0.5;
        }
        Wave => {
            p.arm_r.1 = st(ph(t, 500, 0), &[(0.0, -3.0), (0.5, -5.0)]);
            p.eye_sy = happy;
        }
        Leap => {
            if t < crate::behavior::CROUCH_MS {
                let q = t as f32 / crate::behavior::CROUCH_MS as f32;
                p.whole = (0.0, 0.0, lin(q, &[(0.0, 1.0), (0.7, 1.2), (1.0, 0.9)]), lin(q, &[(0.0, 1.0), (0.7, 0.75), (1.0, 1.1)]));
            }
            p.arm_l.1 = -3.0;
            p.arm_r.1 = -3.0;
            p.leg_a = -1.0;
            p.leg_b = -1.0;
        }
        Dangle => {
            p.whole.0 = (t as f32 / 1800.0 * std::f32::consts::TAU).sin() * 1.5;
            p.leg_a = step(200, 0);
            p.leg_b = step(200, -100);
            p.arm_l.1 = -3.0;
            p.arm_r.1 = -3.0;
        }
        Fall => {
            p.arm_l.1 = -3.0;
            p.arm_r.1 = -3.0;
        }
        Land => {
            let q = (t as f32 / 350.0).min(1.0);
            let e = 1.0 - (1.0 - q) * (1.0 - q);
            p.whole = (0.0, 0.0, 1.25 - 0.25 * e, 0.7 + 0.3 * e);
        }
        Workout => {
            p.torso.1 = sink(1200, 2.0);
            let a = st(ph(t, 1200, 0), &[(0.0, 0.0), (0.5, -2.0)]);
            p.arm_l.1 = a;
            p.arm_r.1 = a;
        }
        Juggle => {
            p.arm_l.1 = step(750, 0);
            p.arm_r.1 = step(750, -375);
            p.eyes = (0.0, -1.0);
        }
        Balloon => {
            p.arm_r.1 = -2.0;
            p.leg_a = step(300, 0);
            p.leg_b = step(300, -150);
            p.eyes = (0.0, -1.0);
        }
        Meditate => {
            p.torso.1 = 2.0;
            let q = ph(t, 4800, 0);
            let tri = if q < 0.5 { q * 2.0 } else { 2.0 - q * 2.0 };
            let e = tri * tri * (3.0 - 2.0 * tri);
            p.whole.1 = -2.0 - 3.0 * e;
            p.eye_sy = 0.5;
            p.arm_l.1 = -1.0;
            p.arm_r.1 = -1.0;
        }
        Yawn => {
            let q = (t as f32 / 2400.0).min(1.0);
            let a = lin(q, &[(0.0, 0.0), (0.2, -5.0), (0.7, -5.0), (1.0, 0.0)]);
            p.arm_l.1 = a;
            p.arm_r.1 = a;
            p.whole.3 = lin(q, &[(0.0, 1.0), (0.2, 1.08), (0.7, 1.08), (1.0, 1.0)]);
            if (0.2..0.8).contains(&q) {
                p.eye_sy = 0.5;
            }
            p.mouth = match q {
                q if (0.25..0.35).contains(&q) || (0.65..0.75).contains(&q) => Some(1.0),
                q if (0.35..0.65).contains(&q) => Some(2.0),
                _ => None,
            };
        }
        Checklist => p.eyes = (1.0, 1.0),
        Coin => {
            p.arm_r.1 = st(ph(t, 1200, 0), &[(0.0, 0.0), (0.05, -1.0), (0.15, 0.0)]);
            p.eyes = st(ph(t, 1200, 0), &[(0.0, (1.0, 0.0)), (0.2, (1.0, -1.0)), (0.8, (1.0, 0.0))]);
        }
        Ouch => {
            // susto: pulinho, olhos apertados, boca aberta e bracinhos para cima
            if t >= 120 && t < 720 {
                p.whole = hop((t - 120) as f32 / 600.0);
            }
            p.eye_sy = 0.5;
            p.mouth = Some(1.0);
            p.arm_l.1 = -3.0;
            p.arm_r.1 = -3.0;
            p.leg_a = step(120, 0);
            p.leg_b = step(120, -60);
        }
        Water => {
            p.arm_r.1 = -2.0;
            p.tool = (0.0, -2.0);
            p.eyes = (1.0, 1.0);
        }
        Guard => {
            // pulinho no lugar, punhos erguidos, olhando para o outro
            p.whole.1 = st(ph(t, 500, 0), &[(0.0, 0.0), (0.5, -1.0)]);
            p.leg_a = st(ph(t, 500, 0), &[(0.0, -1.0), (0.5, 0.0)]);
            // os dois punhos na frente: um alto, um baixo
            p.arm_l = (16.0, -3.0);
            p.arm_r = (0.0, -1.0);
            p.eyes = (1.0, 0.0);
            p.brows = true;
        }
        Punch => {
            let q = (t as f32 / behavior::PUNCH_MS as f32).min(1.0);
            p.whole.0 = lin(q, &[(0.0, 0.0), (0.25, -1.0), (0.4, 3.0), (0.65, 3.0), (1.0, 0.0)]);
            p.reach = lin(q, &[(0.0, 0.0), (0.3, 0.0), (0.4, 4.0), (0.65, 4.0), (0.8, 0.0)]);
            p.arm_r.1 = -1.0;
            p.arm_l = (16.0, -3.0);
            p.eyes = (1.0, 0.0);
            p.brows = true;
        }
        Kick => {
            let q = (t as f32 / behavior::KICK_MS as f32).min(1.0);
            let crouch = lin(q, &[(0.0, 1.0), (0.15, 0.8), (0.25, 1.05), (0.8, 1.0), (0.9, 0.85), (1.0, 1.0)]);
            p.whole = (
                lin(q, &[(0.0, 0.0), (0.2, 0.0), (0.55, 6.0), (0.85, 0.0)]),
                lin(q, &[(0.0, 0.0), (0.2, 0.0), (0.45, -6.0), (0.85, 0.0)]),
                2.0 - crouch,
                crouch,
            );
            p.kick = if (0.3..0.75).contains(&q) { 5.0 } else { 0.0 };
            p.arm_l.1 = -3.0;
            p.arm_r.1 = -2.0;
            p.brows = true;
            p.eyes = (1.0, 0.0);
        }
        Laser => {
            let q = (t as f32 / behavior::LASER_MS as f32).min(1.0);
            p.eye_color = if q < 0.3 { st(ph(t, 120, 0), &[(0.0, 0xffef4444), (0.5, 0xfffde68a)]) } else { 0xffef4444 };
            p.eyes = (1.0, 0.0);
            p.brows = true;
            p.whole.0 = if (0.3..0.8).contains(&q) { -1.0 } else { 0.0 };
            p.arm_l.1 = -1.0;
            p.arm_r.1 = -1.0;
        }
        Spin => {
            let q = (t as f32 / behavior::SPIN_MS as f32).min(1.0);
            // girar = espelhar de um lado para o outro, rápido
            let c = (t as f32 / 90.0 * std::f32::consts::PI).cos();
            let turn = c.signum() * c.abs().max(0.3);
            p.whole = (lin(q, &[(0.0, 0.0), (0.5, 5.0), (1.0, 0.0)]), lin(q, &[(0.0, 0.0), (0.2, -3.0), (0.8, -3.0), (1.0, 0.0)]), turn, 1.0);
            p.arm_l = (-1.0, -1.0);
            p.arm_r = (1.0, -1.0);
            p.brows = true;
        }
        Block => {
            p.arm_l = (15.0, -2.0);
            p.arm_r = (-1.0, -3.0);
            p.eye_sy = 0.5;
            p.brows = true;
            p.whole.0 = -0.5;
        }
        Hurt => {
            let q = (t as f32 / 450.0).min(1.0);
            p.whole.0 = lin(q, &[(0.0, 0.0), (0.15, -3.0), (0.6, -2.0), (1.0, 0.0)]);
            p.eye_sy = 0.5;
            p.mouth = Some(1.0);
            p.arm_l.1 = -2.0;
            p.arm_r.1 = -2.0;
        }
        Ko => {
            // achatado no chão
            p.whole = (0.0, 0.0, 1.2, 0.55);
            p.ko = true;
            p.mouth = Some(1.0);
            p.arm_l = (-1.0, 2.0);
            p.arm_r = (1.0, 2.0);
        }
        Run => {
            p.leg_a = step(180, 0);
            p.leg_b = step(180, -90);
            p.torso.1 = sink(180, 1.0);
            p.whole.0 = 1.0;
            p.arm_l = (1.0, st(ph(t, 180, 0), &[(0.0, -1.0), (0.5, 1.0)]));
            p.arm_r = (-1.0, st(ph(t, 180, -90), &[(0.0, -1.0), (0.5, 1.0)]));
            p.eyes = (1.0, 0.0);
        }
        Flee => {
            p.leg_a = step(150, 0);
            p.leg_b = step(150, -75);
            p.torso.1 = sink(150, 1.0);
            p.whole.0 = 1.0;
            // braços para cima, olhando para trás, boca aberta
            p.arm_l.1 = st(ph(t, 150, 0), &[(0.0, -4.0), (0.5, -3.0)]);
            p.arm_r.1 = st(ph(t, 150, -75), &[(0.0, -4.0), (0.5, -3.0)]);
            p.eyes = (-1.0, -1.0);
            p.mouth = Some(1.0);
        }
        Dash => {
            p.leg_a = step(120, 0);
            p.leg_b = step(120, -60);
            p.whole = (2.0, 0.0, 1.1, 0.92);
            p.arm_l = (15.0, -1.0);
            p.reach = 1.0;
            p.brows = true;
            p.eyes = (1.0, 0.0);
        }
        Duck => {
            let q = (t as f32 / 550.0).min(1.0);
            let d = lin(q, &[(0.0, 1.0), (0.15, 0.55), (0.8, 0.55), (1.0, 1.0)]);
            p.whole = (0.0, 0.0, 2.0 - d * 0.85 - 0.15, d);
            // mãos na cabeça
            p.arm_l = (3.0, -4.0);
            p.arm_r = (-3.0, -4.0);
            p.eye_sy = 0.5;
        }
        Grab => {
            let q = (t as f32 / 380.0).min(1.0);
            p.whole.0 = lin(q, &[(0.0, 0.0), (0.5, 2.0), (1.0, 1.0)]);
            p.arm_l = (15.0, -1.0);
            p.arm_r.1 = -1.0;
            p.reach = lin(q, &[(0.0, 0.0), (0.5, 2.0), (1.0, 1.0)]);
            p.brows = true;
            p.eyes = (1.0, 0.0);
        }
        Throw => {
            let q = (t as f32 / 500.0).min(1.0);
            // segura embaixo, levanta por cima da cabeça e solta para a frente
            let arm = lin(q, &[(0.0, 0.0), (0.4, -6.0), (0.7, -4.0), (1.0, -1.0)]);
            p.arm_l = (lin(q, &[(0.0, 14.0), (0.4, 8.0), (1.0, 15.0)]), arm);
            p.arm_r = (lin(q, &[(0.0, 0.0), (0.4, -6.0), (1.0, 0.0)]), arm);
            p.whole = (lin(q, &[(0.0, 0.0), (0.4, -1.5), (0.7, 2.0), (1.0, 0.0)]), 0.0, 1.0, lin(q, &[(0.0, 0.9), (0.4, 1.05), (1.0, 1.0)]));
            p.brows = true;
            p.mouth = Some(0.6);
        }
        Carry => {
            // segurando no alto: bracinhos em cima, perninhas tremendo
            p.arm_l = (3.0, -5.0);
            p.arm_r = (-3.0, -5.0);
            p.leg_a = st(ph(t, 240, 0), &[(0.0, 0.0), (0.5, -0.5)]);
            p.whole.0 = st(ph(t, 480, 0), &[(0.0, 0.0), (0.5, 0.5)]);
            p.eye_sy = 0.5;
        }
        Ride => {
            // perninhas balançando, de olhinho feliz
            p.leg_a = st(ph(t, 500, 0), &[(0.0, -1.0), (0.5, 0.0)]);
            p.leg_b = st(ph(t, 500, -250), &[(0.0, -1.0), (0.5, 0.0)]);
            let wee = ph(t, 2400, 0) < 0.35;
            p.arm_l.1 = if wee { -3.0 } else { 0.0 };
            p.arm_r.1 = if wee { -3.0 } else { 0.0 };
            p.eye_sy = happy;
        }
        Taunt => {
            // chama com a mão: "vem!"
            p.arm_r.1 = st(ph(t, 360, 0), &[(0.0, -3.0), (0.5, -1.0)]);
            p.arm_l = (15.0, -2.0);
            p.whole.1 = st(ph(t, 720, 0), &[(0.0, 0.0), (0.5, -1.0)]);
            p.brows = true;
            p.eyes = (1.0, 0.0);
            p.mouth = Some(0.5);
        }
        Vault => {
            // pernas abertas, mãos para baixo (apoiando no outro)
            p.leg_a = -1.0;
            p.leg_b = -1.0;
            p.arm_l = (1.0, 2.0);
            p.arm_r = (-1.0, 2.0);
            p.whole = (0.0, 0.0, 1.1, 0.95);
            p.eye_sy = happy;
        }
        Rock | Paper | Scissors => {
            // balança o punho três vezes e mostra a mão
            if t < behavior::RPS_SHAKE_MS {
                p.arm_r.1 = st(ph(t, 300, 0), &[(0.0, -3.0), (0.5, 0.0)]);
            } else {
                p.arm_r.1 = -1.0;
                p.reach = 1.0;
            }
            p.eyes = (1.0, 0.0);
            p.brows = t < behavior::RPS_SHAKE_MS;
        }
        Dizzy => {
            let c = (t as f32 / 400.0 * std::f32::consts::PI).sin();
            p.whole.0 = c;
            p.torso.0 = c * 0.5;
            p.eye_sy = 0.5;
            p.eyes = (c.round(), 0.0);
            p.mouth = Some(0.6);
            p.arm_l.1 = 1.0;
            p.arm_r.1 = 1.0;
        }
        Crouch => {
            // agachado de guarda: achatado, punhos na frente, balançando de leve
            p.whole = (0.0, 0.0, 1.15, CROUCH_SY + st(ph(t, 600, 0), &[(0.0, 0.0), (0.5, 0.03)]));
            p.arm_l = (16.0, -2.0);
            p.arm_r = (0.0, -1.0);
            p.eyes = (1.0, 0.0);
            p.brows = true;
        }
        LowBlock => {
            p.whole = (-0.5, 0.0, 1.15, CROUCH_SY);
            p.arm_l = (15.0, -1.0);
            p.arm_r = (-1.0, -2.0);
            p.eye_sy = 0.5;
            p.brows = true;
        }
        LowPunch => {
            let q = (t as f32 / behavior::LOW_PUNCH_MS as f32).min(1.0);
            p.whole = (lin(q, &[(0.0, 0.0), (0.4, 2.0), (0.7, 2.0), (1.0, 0.0)]), 0.0, 1.15, CROUCH_SY);
            p.reach = lin(q, &[(0.0, 0.0), (0.3, 0.0), (0.4, 4.0), (0.7, 4.0), (0.85, 0.0)]);
            p.arm_r.1 = 1.0;
            p.arm_l = (16.0, -2.0);
            p.eyes = (1.0, 0.0);
            p.brows = true;
        }
        LowKick => {
            let q = (t as f32 / behavior::LOW_KICK_MS as f32).min(1.0);
            p.whole = (lin(q, &[(0.0, 0.0), (0.4, 2.0), (0.8, 2.0), (1.0, 0.0)]), 0.0, 1.2, CROUCH_SY);
            // perna da frente varrendo rente ao chão
            p.kick = if (0.3..0.8).contains(&q) { 6.0 } else { 0.0 };
            p.arm_l = (16.0, -3.0);
            p.arm_r.1 = -2.0;
            p.eyes = (1.0, 1.0);
            p.brows = true;
        }
        Uppercut => {
            let q = (t as f32 / behavior::UPPERCUT_MS as f32).min(1.0);
            // abaixa, sobe esticado com o punho para cima e cai encolhido
            let sy = lin(q, &[(0.0, 1.0), (0.12, 0.75), (0.2, 1.15), (0.55, 1.1), (0.8, 1.0), (1.0, 1.0)]);
            p.whole = (lin(q, &[(0.0, 0.0), (0.2, 2.0), (1.0, 1.0)]), 0.0, 2.0 - sy, sy);
            let up = (0.15..0.75).contains(&q);
            p.arm_r = if up { (-2.0, -7.0) } else { (0.0, -1.0) };
            p.reach = if up { 1.0 } else { 0.0 };
            p.arm_l = (16.0, -3.0);
            p.eyes = (1.0, -1.0);
            p.brows = true;
            p.mouth = up.then_some(0.6);
        }
        Sweep => {
            let q = (t as f32 / behavior::SWEEP_MS as f32).min(1.0);
            // agachado girando com a perna esticada
            let c = (t as f32 / 110.0 * std::f32::consts::PI).cos();
            let turn = if (0.2..0.85).contains(&q) { c.signum() * c.abs().max(0.35) } else { 1.0 };
            p.whole = (lin(q, &[(0.0, 0.0), (0.4, 2.0), (1.0, 0.0)]), 0.0, 1.2 * turn, CROUCH_SY);
            p.kick = if (0.25..0.85).contains(&q) { 7.0 } else { 0.0 };
            p.arm_l = (1.0, 1.0);
            p.arm_r = (-1.0, 1.0);
            p.brows = true;
        }
        Fireball => {
            let q = (t as f32 / behavior::FIREBALL_MS as f32).min(1.0);
            p.brows = true;
            p.eyes = (1.0, 0.0);
            if q < 0.4 {
                // puxa as mãos para trás, carregando (olhos piscando)
                p.whole.0 = -1.0;
                p.arm_l = (12.0, -1.0);
                p.arm_r = (-3.0, 0.0);
                p.eye_color = st(ph(t, 100, 0), &[(0.0, 0xffef4444), (0.5, 0xfffde68a)]);
            } else {
                // empurra as duas mãos para a frente
                p.whole.0 = lin(q, &[(0.4, -1.0), (0.5, 2.0), (0.8, 2.0), (1.0, 0.0)]);
                p.arm_l = (16.0, 0.0);
                p.reach = lin(q, &[(0.4, 0.0), (0.5, 3.0), (0.8, 3.0), (1.0, 0.0)]);
                p.eye_color = 0xffef4444;
            }
        }
        Super => {
            let q = (t as f32 / behavior::SUPER_MS as f32).min(1.0);
            p.brows = true;
            p.eyes = (1.0, 0.0);
            if q < 0.3 {
                // concentrando: braços para cima, olhos brilhando
                p.arm_l = (3.0, -5.0);
                p.arm_r = (-3.0, -5.0);
                p.whole.1 = -st(ph(t, 120, 0), &[(0.0, 0.0), (0.5, 1.0)]);
                p.eye_color = 0xfffde68a;
            } else {
                p.whole.0 = if q < 0.9 { -1.5 } else { 0.0 };
                p.arm_l = (16.0, -1.0);
                p.reach = 3.0;
                p.eye_color = st(ph(t, 80, 0), &[(0.0, 0xffef4444), (0.5, 0xfffde68a)]);
                p.mouth = Some(1.0);
            }
        }
        Floored => {
            // caído no chão; no fim levanta
            let q = (t as f32 / behavior::FLOORED_MS as f32).min(1.0);
            let sy = lin(q, &[(0.0, 0.55), (0.7, 0.55), (1.0, 1.0)]);
            p.whole = (0.0, 0.0, 2.0 - sy - 0.25 * (1.0 - sy), sy);
            p.eye_sy = 0.5;
            p.mouth = Some(0.6);
            p.arm_l = (-1.0, 2.0);
            p.arm_r = (1.0, 2.0);
        }
        Lunge | Claws | Hook | Barrel | Charge | Quake | Axe | Jet | Star | Meteor => gear::pose(&mut p, action, t),
        Eat => {
            // biscoito na boca: mastiga e, a cada mordida, fecha os olhos de gosto
            p.arm_r = (-6.0, 0.0);
            p.tool = (-6.0, 1.0);
            p.arm_l = (2.0, -1.0);
            let q = ph(t, 600, 0);
            p.mouth = Some(if q < 0.5 { 1.0 } else { 0.5 });
            if ph(t, behavior::EAT_MS / 3, 0) > 0.8 {
                p.eye_sy = happy;
            }
        }
        Sulk => {
            p.brows = true;
            p.eyes = (-1.0, 1.0);
            p.mouth = Some(0.6);
            p.arm_l = (3.0, 1.0);
            p.arm_r = (-3.0, 1.0);
            p.torso.1 = sink(3000, 1.0);
        }
        Hungry => {
            p.arm_r = (-4.0, 2.0);
            p.eyes = (0.0, 1.0);
            p.torso.1 = 1.0;
            let q = ph(t, 1600, 0);
            p.mouth = if q > 0.6 { Some(1.0) } else { None };
            p.eye_sy = if q > 0.6 { 0.75 } else { blink };
        }
        Sneeze => {
            let q = (t as f32 / 1500.0).min(1.0);
            let back = lin(q, &[(0.0, 0.0), (0.55, 1.0), (0.62, -1.0), (0.8, -0.5), (1.0, 0.0)]);
            p.whole = (-back.min(0.0), 0.0, 1.0, 1.0 + 0.08 * back.max(0.0) - 0.06 * (-back).max(0.0));
            p.eyes = (0.0, -back.max(0.0));
            if (0.3..0.62).contains(&q) {
                p.eye_sy = 0.5;
                p.mouth = Some(1.0);
            } else if (0.62..0.8).contains(&q) {
                p.eye_sy = 0.5;
                p.mouth = Some(2.0);
            }
        }
        Hiccup => {
            let q = ph(t, 1200, -200);
            if q < 0.15 {
                p.whole = (0.0, -1.5, 1.0, 1.05);
                p.mouth = Some(1.0);
                p.eyes = (0.0, -1.0);
                p.arm_l.1 = -1.0;
                p.arm_r.1 = -1.0;
            }
        }
        Trip => {
            let q = (t as f32 / behavior::TRIP_MS as f32).min(1.0);
            // tropeça para a frente, fica estatelado e levanta
            let sy = lin(q, &[(0.0, 1.0), (0.12, 1.0), (0.25, 0.5), (0.75, 0.5), (1.0, 1.0)]);
            let dx = lin(q, &[(0.0, 0.0), (0.12, 1.5), (0.25, 2.0), (0.75, 2.0), (1.0, 0.0)]);
            p.whole = (dx, 0.0, 2.0 - sy - 0.2 * (1.0 - sy), sy);
            p.leg_a = step(150, 0);
            p.leg_b = step(150, -75);
            if q > 0.2 {
                p.eye_sy = 0.5;
                p.mouth = Some(0.6);
                p.arm_l = (-1.0, 2.0);
                p.arm_r = (1.0, 2.0);
            } else {
                p.arm_l.1 = -3.0;
                p.arm_r.1 = -3.0;
            }
        }
        Popcorn => {
            // sentadinho, olhando a tela, de vez em quando leva pipoca à boca
            p.torso.1 = 2.0;
            p.eyes = (1.0, -1.0);
            let q = ph(t, 2600, 0);
            let k = lin(q, &[(0.0, 0.0), (0.6, 0.0), (0.7, 1.0), (0.85, 1.0), (0.95, 0.0)]);
            p.arm_l = (5.0 * k, -2.0 * k);
            p.mouth = if (0.7..0.85).contains(&q) { Some(1.0) } else { None };
        }
        Peek => {
            let q = ph(t, 2400, 0);
            p.whole.0 = lin(q, &[(0.0, 0.0), (0.3, 1.5), (0.6, 1.5), (0.8, 0.0)]);
            p.eyes = (1.0, 0.0);
            p.eye_sy = if (0.35..0.55).contains(&q) { 1.0 } else { blink };
            p.arm_r = (0.0, -1.0);
        }
        Sit => {
            p.torso.1 = 2.0;
            p.leg_a = st(ph(t, 900, 0), &[(0.0, -1.0), (0.5, 0.0)]);
            p.leg_b = st(ph(t, 900, -450), &[(0.0, -1.0), (0.5, 0.0)]);
            p.eyes = st(ph(t, 5000, 0), &[(0.0, (1.0, 1.0)), (0.5, (0.0, 0.0))]);
        }
        Climb => {
            let q = ph(t, 500, 0);
            p.arm_l.1 = st(q, &[(0.0, -4.0), (0.5, -2.0)]);
            p.arm_r.1 = st(q, &[(0.0, -2.0), (0.5, -4.0)]);
            p.leg_a = st(q, &[(0.0, -1.0), (0.5, 0.0)]);
            p.leg_b = st(q, &[(0.0, 0.0), (0.5, -1.0)]);
            p.eyes = (0.0, -1.0);
        }
        Hang => {
            p.arm_l.1 = -5.0;
            p.arm_r.1 = -5.0;
            p.whole.0 = (t as f32 / 1400.0 * std::f32::consts::TAU).sin() * 1.2;
            p.leg_a = step(700, 0);
            p.leg_b = step(700, -350);
            p.eyes = (0.0, 1.0);
            p.mouth = Some(0.6);
        }
        Pounce => {
            let q = (t as f32 / behavior::POUNCE_MS as f32).min(1.0);
            if q < 0.55 {
                // agacha e rebola
                let wiggle = st(ph(t, 160, 0), &[(0.0, -0.5), (0.5, 0.5)]);
                p.whole = (wiggle, 0.0, 1.15, 0.8);
                p.eyes = (1.0, 0.0);
                p.eye_sy = 1.0;
            } else {
                p.whole = hop((q - 0.55) / 0.45);
                p.whole.0 = 2.0 * (q - 0.55) / 0.45;
                p.arm_l.1 = -3.0;
                p.arm_r.1 = -3.0;
                p.mouth = Some(1.0);
            }
        }
        ChaseTail => {
            let q = ph(t, 700, 0);
            p.whole.0 = (q * std::f32::consts::TAU).sin() * 2.0;
            p.whole.2 = 1.0 - 0.15 * (q * std::f32::consts::TAU).cos().abs();
            p.eyes = (if q < 0.5 { -1.0 } else { 1.0 }, 0.0);
            p.leg_a = step(200, 0);
            p.leg_b = step(200, -100);
        }
        Tug => {
            // inclinado para trás, as duas mãos na corda, tremendo de força
            p.whole.0 = -1.5 + st(ph(t, 180, 0), &[(0.0, 0.0), (0.5, -0.4)]);
            p.arm_l = (13.0, 0.0);
            p.arm_r = (2.0, 0.0);
            p.leg_a = -0.5;
            p.eye_sy = 0.5;
            p.brows = true;
            p.mouth = Some(0.6);
        }
        Gift => {
            // estende o presente com as duas mãos, todo feliz
            let q = (t as f32 / behavior::GIFT_MS as f32).min(1.0);
            let k = lin(q, &[(0.0, 0.0), (0.2, 1.0), (0.85, 1.0), (1.0, 0.0)]);
            p.arm_l = (12.0 * k, -k);
            p.arm_r = (2.0 * k, -k);
            p.eye_sy = happy;
            p.mouth = Some(0.8);
        }
        Hug => {
            // bracinhos em volta do outro, balançando de leve
            p.arm_l = (12.0, -2.0);
            p.arm_r = (3.0, -2.0);
            p.whole.0 = 1.0 + st(ph(t, 900, 0), &[(0.0, 0.0), (0.5, 0.5)]);
            p.eye_sy = happy;
        }
        Build => {
            // levanta o bloco e encaixa lá em cima
            let q = (t as f32 / behavior::BUILD_MS as f32).min(1.0);
            let up = lin(q, &[(0.0, 0.0), (0.4, -5.0), (0.6, -5.0), (0.75, -3.0), (1.0, 0.0)]);
            p.arm_l = (10.0, up);
            p.arm_r = (2.0, up);
            p.eyes = (1.0, -1.0);
            p.mouth = if q > 0.75 { Some(0.8) } else { None };
            if q > 0.75 {
                p.eye_sy = happy;
            }
        }
        Count => {
            // mãos nos olhos, contando em voz alta
            p.arm_l = (4.0, -4.0);
            p.arm_r = (-4.0, -4.0);
            p.eye_sy = 0.1;
            p.mouth = Some(if ph(t, 800, 0) < 0.5 { 0.8 } else { 0.3 });
        }
    }
    p
}

/// Agachado: quanto da altura sobra.
const CROUCH_SY: f32 = 0.65;

/* ---------- Desenho ---------- */

/// Desenha o Clawd fazendo `action`, `t` ms depois de começar. `track`: olhos seguindo o cursor.
pub fn draw(pt: &mut Painter, action: Action, t: u64, track: (f32, f32)) {
    let mut p = pose(action, t, track);
    if matches!(action, Idle | Walk | Look | Inspect | Read | Computer | Checklist) {
        match pt.face {
            Face::Normal => {}
            Face::Sleepy => p.eye_sy = p.eye_sy.min(0.5),
            Face::Sad => {
                p.eyes.1 = 1.0;
                p.mouth = None;
            }
            Face::Grumpy => p.brows = true,
        }
    }
    let base = match pt.skin {
        Skin::Gold => GOLD,
        Skin::Worm => WORM,
        _ => pt.body,
    };
    // levou golpe: pisca de branco
    let body = if action == Hurt && t < 120 { 0xffffffff } else { base };
    let (dx, dy, sx, sy) = p.whole;
    pt.push_scale(dx, dy, sx, sy, 10.0, 16.0);
    wear_back(pt, &p, t);
    gear::back(pt, &p, action, t);

    match action {
        Computer => desk(pt, t),
        Telescope => telescope(pt, t),
        Water => plant(pt, t),
        _ => {}
    }

    match pt.kind {
        Kind::Clawd => clawd(pt, &p, action, t, body),
        Kind::Cat => cat::body(pt, &p, action, t, body),
    }
    gear::hands(pt, &p, action, t);
    if pt.skin == Skin::Gold {
        sparkles(pt, t);
    }
    pt.pop(); // corpo inteiro

    effects(pt, action, t);
}

/* ---------- Skins ---------- */

/// O que fica atrás do corpo: a capa e a aura de fogo.
fn wear_back(pt: &mut Painter, p: &Pose, t: u64) {
    let up = if pt.kind == Kind::Cat { 3.0 } else { 0.0 };
    match pt.skin {
        Skin::Cape => {
            // presa nos ombros, balançando atrás (as costas são o lado esquerdo do sprite)
            let flap = st(ph(t, 500, 0), &[(0.0, 0.0), (0.5, 1.0)]);
            let (red, dark) = (0xffdc2626, 0xff991b1b);
            pt.push(p.torso.0, p.torso.1.min(0.0));
            pt.rect(2.0, 7.0 - up, 3.0, 2.0, dark);
            pt.rect(1.0, 8.0 - up, 4.0, 5.0 + up, red);
            pt.rect(0.0 - flap, 10.0 - up, 2.0, 3.0 + up, red);
            pt.rect(0.0 - flap, 13.0, 2.0, 1.0, dark);
            pt.pop();
        }
        Skin::Fire => {
            // chamas subindo em volta do corpo
            for (i, x) in [3.0, 16.0, 5.0, 14.0, 8.0, 11.0, 2.0, 17.0].iter().enumerate() {
                let q = ph(t, 520, -(i as i64) * 65);
                let color = st(q, &[(0.0, 0xfffde68a), (0.35, 0xfff59e0b), (0.7, 0xffef4444)]);
                let y = 14.0 - (10.0 + up) * q;
                let wob = ((q * 9.0 + i as f32).sin() * 0.7).round();
                pt.rect_alpha(x + wob - 0.5, y, 1.5, 1.5, color, 1.0 - q * 0.8);
            }
        }
        _ => {}
    }
}

/// O que vai na cabeça (dentro do tronco, depois dos olhos). `up`: o gatinho tem a cabeça mais alta.
fn wear_head(pt: &mut Painter, t: u64, up: f32) {
    let y = |v: f32| v - up;
    match pt.skin {
        Skin::Bandana => {
            let red = 0xffef4444;
            pt.rect(4.0, y(6.5), 12.0, 1.0, red);
            // pontas soltas atrás, balançando
            let flap = st(ph(t, 360, 0), &[(0.0, 0.0), (0.5, 1.0)]);
            pt.rect(2.0, y(7.0), 2.0, 1.0, red);
            pt.rect(0.0, y(7.5) + flap, 2.0, 1.0, red);
        }
        Skin::Shades => {
            let dark = 0xff111827;
            pt.rect(5.0, y(7.5), 3.0, 2.0, dark);
            pt.rect(12.0, y(7.5), 3.0, 2.0, dark);
            pt.rect(8.0, y(7.5), 4.0, 0.6, dark);
            pt.rect(4.0, y(7.5), 1.0, 0.6, dark);
            pt.rect(15.0, y(7.5), 1.0, 0.6, dark);
            pt.rect(5.5, y(7.9), 1.0, 0.6, 0xffcbd5e1);
            pt.rect(12.5, y(7.9), 1.0, 0.6, 0xffcbd5e1);
        }
        Skin::Mohawk => {
            // crista no meio da cabeça: raiz escura, pontas loiras, balançando de leve
            let y = |v: f32| v - up.min(2.0);
            let (root, blond, light) = (0xff3b2412, 0xfff2c94c, 0xfffde68a);
            let sway = st(ph(t, 900, 0), &[(0.0, 0.0), (0.5, 0.5)]);
            // no Clawd sobra espaço em cima: crista mais alta
            let lift = if pt.kind == Kind::Cat { 0.0 } else { 2.0 };
            pt.rect(8.0, y(5.0), 4.0, 1.0, root);
            pt.rect(8.5, y(4.0 - lift), 3.0, 1.0 + lift, blond);
            pt.rect(9.0 + sway, y(3.0 - lift), 2.0, 1.0, blond);
            pt.rect(9.5 + sway, y(2.5 - lift), 1.0, 0.5, light);
            pt.rect(8.5, y(4.0 - lift), 1.0, 1.0, light);
        }
        Skin::Crown => {
            // no gatinho fica entre as orelhas, encostada na testa
            let y = |v: f32| v - up.min(2.0);
            let edge = 0xffb45309;
            pt.rect(6.0, y(4.0), 8.0, 2.0, GOLD);
            pt.rect(6.0, y(5.5), 8.0, 0.5, edge);
            for x in [6.0, 9.25, 12.5] {
                pt.rect(x, y(2.5), 1.5, 1.5, GOLD);
            }
            pt.rect(9.6, y(4.4), 0.8, 0.8, 0xffef4444);
            if ph(t, 1600, 0) < 0.12 {
                pt.rect(13.0, y(2.0), 1.0, 1.0, 0xffffffff);
            }
        }
        Skin::Champion => {
            // coroa de louros dos lados da cabeça e a medalha no peito
            let (leaf, dark) = (0xff65a30d, 0xff3f6212);
            for (x, yy) in [(4.0, 6.0), (3.5, 7.5), (4.5, 4.8), (15.0, 6.0), (15.5, 7.5), (14.5, 4.8)] {
                pt.rect(x, y(yy), 1.2, 1.0, leaf);
            }
            pt.rect(5.5, y(4.2), 1.0, 0.8, dark);
            pt.rect(13.5, y(4.2), 1.0, 0.8, dark);
            pt.rect(8.6, 9.5, 0.8, 1.2, 0xff2563eb);
            pt.rect(10.6, 9.5, 0.8, 1.2, 0xffdc2626);
            pt.rect(9.0, 10.6, 2.0, 1.8, GOLD);
            if ph(t, 1800, 0) < 0.12 {
                pt.rect(10.4, 10.8, 0.6, 0.6, 0xffffffff);
            }
        }
        Skin::Helmet => {
            // capacete com rede e a correia no queixo
            let y = |v: f32| v - up.min(2.0);
            let (green, dark, light) = (0xff5b7340, 0xff435730, 0xff75905a);
            pt.rect(6.0, y(2.5), 8.0, 1.0, green);
            pt.rect(5.0, y(3.5), 10.0, 1.5, green);
            pt.rect(3.5, y(5.0), 13.0, 1.0, dark);
            pt.rect(7.0, y(3.0), 2.0, 0.6, light);
            for x in [6.5, 9.5, 12.5] {
                pt.rect(x, y(4.0), 1.0, 0.6, dark);
            }
            pt.rect(4.0, y(6.0), 0.7, 4.0, dark);
            pt.rect(15.3, y(6.0), 0.7, 4.0, dark);
        }
        Skin::Pirate => {
            let hat = |v: f32| v - up.min(2.0);
            let (black, bone) = (0xff1f2430, 0xfff8fafc);
            pt.rect(3.0, hat(4.6), 14.0, 1.4, black);
            pt.rect(5.0, hat(3.2), 10.0, 1.4, black);
            pt.rect(7.0, hat(2.0), 6.0, 1.2, black);
            pt.rect(3.0, hat(4.4), 14.0, 0.5, GOLD);
            // caveirinha
            pt.rect(9.0, hat(2.6), 2.0, 1.2, bone);
            pt.rect(9.4, hat(3.8), 1.2, 0.5, bone);
            // tapa-olho
            pt.rect(4.0, y(7.0), 12.0, 0.5, black);
            pt.rect(12.0, y(7.0), 3.0, 2.6, black);
        }
        Skin::Worm => {
            // anéis no corpo e olhões
            let ring = 0xffd97f83;
            for v in [10.2, 11.6] {
                pt.rect(4.0, v, 12.0, 0.6, ring);
            }
            let look = st(ph(t, 2600, 0), &[(0.0, 0.0), (0.5, 0.6), (0.8, -0.4)]);
            for x in [5.4, 10.8] {
                pt.rect(x, y(6.4), 3.8, 3.2, 0xffffffff);
                pt.rect(x + 1.4 + look, y(7.4), 1.3, 1.7, 0xff111827);
            }
            pt.rect(8.6, y(10.0), 2.8, 0.6, 0xff9f4a52);
        }
        Skin::Viking => {
            let y = |v: f32| v - up.min(2.0);
            let (iron, dark, horn) = (0xff9ca3af, 0xff6b7280, 0xfff5e9c8);
            pt.rect(6.0, y(2.8), 8.0, 1.2, iron);
            pt.rect(5.0, y(4.0), 10.0, 1.6, iron);
            pt.rect(4.5, y(5.4), 11.0, 0.8, dark);
            pt.rect(9.3, y(2.8), 1.4, 4.6, dark);
            // chifres
            pt.rect(2.8, y(3.8), 2.4, 1.3, horn);
            pt.rect(2.0, y(2.3), 1.3, 2.1, horn);
            pt.rect(14.8, y(3.8), 2.4, 1.3, horn);
            pt.rect(16.7, y(2.3), 1.3, 2.1, horn);
        }
        Skin::Astronaut => {
            // redoma de vidro com o aro branco
            let y = |v: f32| v - up;
            let (rim, glass) = (0xfff1f5f9, 0xffbfe3ff);
            let top = if pt.kind == Kind::Cat { 5.0 } else { 3.2 };
            pt.rect(5.0, y(top), 10.0, 0.9, rim);
            pt.rect(3.4, y(top + 0.9), 1.6, 1.0, rim);
            pt.rect(15.0, y(top + 0.9), 1.6, 1.0, rim);
            pt.rect(2.6, y(top + 1.9), 0.9, 8.0 - top + up, rim);
            pt.rect(16.5, y(top + 1.9), 0.9, 8.0 - top + up, rim);
            pt.rect(3.2, 9.9, 13.6, 1.0, rim);
            pt.rect_alpha(3.5, y(top + 1.2), 13.0, 8.7 - top + up, glass, 0.28);
            pt.rect_alpha(5.0, y(top + 1.8), 1.0, 2.6, 0xffffffff, 0.8);
            pt.rect(15.6, y(top - 1.0), 0.7, 1.8, 0xff94a3b8);
            if ph(t, 1200, 0) < 0.5 {
                pt.rect(15.3, y(top - 1.8), 1.3, 1.0, 0xffef4444);
            }
        }
        Skin::General => {
            let y = |v: f32| v - up.min(2.0);
            let (navy, dark) = (0xff33415c, 0xff1e293b);
            pt.rect(4.5, y(2.4), 11.0, 1.8, navy);
            pt.rect(5.5, y(4.2), 9.0, 0.9, GOLD);
            pt.rect(4.5, y(5.1), 11.0, 0.9, dark);
            pt.rect(9.3, y(2.8), 1.4, 1.4, 0xfffde68a);
            // ombreiras e medalhas
            pt.rect(3.4, 9.3, 2.6, 0.9, GOLD);
            pt.rect(14.0, 9.3, 2.6, 0.9, GOLD);
            pt.rect(6.4, 10.6, 1.0, 1.2, 0xffdc2626);
            pt.rect(7.7, 10.6, 1.0, 1.2, 0xff2563eb);
            pt.rect(6.4, 11.8, 1.0, 0.6, GOLD);
            pt.rect(7.7, 11.8, 1.0, 0.6, GOLD);
        }
        _ => {}
    }
    if pt.skin.above_head() == 0.0 {
        season_hat(pt, t, up);
    }
}

/// Enfeite da época do ano em cima da cabeça.
fn season_hat(pt: &mut Painter, t: u64, up: f32) {
    let y = |v: f32| v - up;
    match pt.season {
        Season::None if pt.night => {
            // touca de dormir caída para o lado, com pompom
            let (cap, stripe, white) = (0xff6366f1, 0xff818cf8, 0xfff8fafc);
            pt.rect(5.0, y(4.5), 10.0, 1.5, cap);
            pt.rect(6.0, y(3.5), 7.0, 1.0, stripe);
            pt.rect(8.0, y(2.5), 6.0, 1.0, cap);
            pt.rect(13.0, y(3.0), 2.0, 1.0, stripe);
            pt.rect(14.5, y(3.5), 1.5, 1.5, white);
        }
        Season::None => {}
        Season::Christmas => {
            let (red, dark, white) = (0xffdc2626, 0xffb91c1c, 0xfff8fafc);
            let swing = st(ph(t, 1400, 0), &[(0.0, 0.0), (0.5, 0.5)]);
            pt.rect(6.0, y(3.5), 8.0, 1.5, red);
            pt.rect(7.5, y(2.5), 5.5, 1.0, red);
            pt.rect(10.0, y(1.5), 4.0, 1.0, dark);
            pt.rect(13.0 + swing, y(1.0), 1.5, 1.5, dark);
            pt.rect(14.0 + swing, y(1.5), 1.6, 1.6, white);
            pt.rect(4.5, y(5.0), 11.0, 1.5, white);
        }
        Season::NewYear => {
            let (a, b) = (0xff7c3aed, 0xfffacc15);
            pt.rect(7.5, y(5.0), 5.0, 1.0, a);
            pt.rect(8.0, y(4.0), 4.0, 1.0, b);
            pt.rect(8.5, y(3.0), 3.0, 1.0, a);
            pt.rect(9.0, y(2.0), 2.0, 1.0, b);
            let pop = if ph(t, 900, 0) < 0.5 { 0xfff472b6 } else { 0xff38bdf8 };
            pt.rect(9.25, y(1.0), 1.5, 1.2, pop);
        }
        Season::Carnival => {
            let sway = st(ph(t, 700, 0), &[(0.0, 0.0), (0.5, 0.4)]);
            pt.rect(4.5, y(5.0), 11.0, 1.0, GOLD);
            for (i, (x, top, c)) in [(6.5, 2.0, 0xffec4899), (9.5, 1.0, 0xff22d3ee), (12.5, 2.0, 0xff4ade80)].into_iter().enumerate() {
                let dx = if i == 1 { 0.0 } else { sway };
                pt.rect(x + dx, y(top), 1.0, 5.0 - top, c);
                pt.rect(x + dx - 0.25, y(top), 1.5, 1.0, c);
            }
            pt.rect(9.5, y(5.0), 1.0, 1.0, 0xffef4444);
        }
        Season::Easter => {
            let (white, pink) = (0xfff8fafc, 0xfff9a8d4);
            let flop = st(ph(t, 2200, 0), &[(0.0, 0.0), (0.8, 0.0), (0.9, 1.0)]);
            pt.rect(6.0, y(1.0), 2.0, 5.0, white);
            pt.rect(6.5, y(2.0), 1.0, 3.0, pink);
            pt.rect(12.0 + flop, y(1.0 + flop), 2.0, 5.0 - flop, white);
            pt.rect(12.5 + flop, y(2.0 + flop), 1.0, 3.0 - flop, pink);
        }
        Season::June => {
            let (straw, shade, band) = (0xffe9c46a, 0xffc79a3c, 0xffdc2626);
            pt.rect(3.0, y(5.0), 14.0, 1.0, straw);
            pt.rect(6.0, y(3.0), 8.0, 2.0, straw);
            pt.rect(6.0, y(4.2), 8.0, 0.8, band);
            pt.rect(7.0, y(3.0), 1.0, 1.0, shade);
            pt.rect(11.0, y(3.5), 1.0, 1.0, shade);
        }
        Season::Halloween => {
            let (hat, band) = (0xff2e1065, 0xfff97316);
            pt.rect(3.0, y(5.0), 14.0, 1.0, hat);
            pt.rect(6.0, y(3.0), 8.0, 2.0, hat);
            pt.rect(6.0, y(4.0), 8.0, 0.8, band);
            pt.rect(7.5, y(1.5), 5.0, 1.5, hat);
            pt.rect(9.0, y(0.5), 2.5, 1.0, hat);
            pt.rect(11.0, y(1.0), 2.0, 0.8, hat);
        }
    }
}

/// Balde de pipoca do lado dele, com uma pipoquinha pulando de vez em quando.
fn popcorn(pt: &mut Painter, t: u64) {
    let (red, white, corn) = (0xffef4444, 0xfffafafa, 0xfffde68a);
    let (x, y) = (15.0, 11.0);
    pt.rect(x, y, 4.0, 5.0, white);
    pt.rect(x + 0.5, y, 1.0, 5.0, red);
    pt.rect(x + 2.5, y, 1.0, 5.0, red);
    pt.rect(x - 0.5, y - 1.0, 5.0, 1.2, corn);
    pt.rect(x + 0.5, y - 1.8, 1.2, 1.0, white);
    pt.rect(x + 2.4, y - 1.6, 1.2, 1.0, corn);
    let q = ph(t, 3100, 0);
    if q < 0.3 {
        let k = q / 0.3;
        pt.rect(x + 1.5 - 2.0 * k, y - 2.0 - 4.0 * k * (1.0 - k) * 2.0, 1.0, 1.0, white);
    }
}

/// A cor um pouco mais escura (braços cruzados na frente do corpo).
fn shade(c: u32) -> u32 {
    let ch = |sh: u32| (((c >> sh) & 0xff) * 4 / 5) << sh;
    0xff00_0000 | ch(16) | ch(8) | ch(0)
}

/// Brilhinhos piscando no corpo dourado.
fn sparkles(pt: &mut Painter, t: u64) {
    for (i, (x, y)) in [(5.0, 7.0), (14.0, 11.0), (9.0, 12.0)].iter().enumerate() {
        let q = ph(t, 1500, -(i as i64) * 500);
        if q < 0.15 {
            pt.rect(*x, *y, 1.0, 1.0, 0xffffffff);
            pt.rect_alpha(*x - 1.0, *y, 3.0, 1.0, 0xfffff7d6, 0.6);
            pt.rect_alpha(*x, *y - 1.0, 1.0, 3.0, 0xfffff7d6, 0.6);
        }
    }
}

/// Objeto na mão (lupa, caneca, regador, moeda), já no lugar do braço direito.
fn held(pt: &mut Painter, action: Action, t: u64) {
    match action {
        Inspect => magnifier(pt),
        Coffee => mug(pt, t),
        Water => watering_can(pt, t),
        Coin => coin(pt, t),
        Eat => cookie_bitten(pt, t),
        Tug => rope(pt),
        Build => {
            // o bloco nas mãos até encaixar
            let q = (t as f32 / behavior::BUILD_MS as f32).min(1.0);
            if q < 0.65 {
                let up = lin(q, &[(0.0, 0.0), (0.4, -5.0), (0.65, -5.0)]);
                pt.rect(19.0, 8.0 + up, 4.0, 3.0, 0xff6f695f);
                pt.rect(19.5, 8.5 + up, 3.0, 2.0, 0xffbdb6aa);
            }
        }
        Gift => {
            let q = (t as f32 / behavior::GIFT_MS as f32).min(1.0);
            if (0.15..0.9).contains(&q) {
                pt.push(4.0, -1.0);
                mug(pt, t);
                pt.pop();
            }
        }
        Hug => {
            // coraçãozinho subindo
            let q = ph(t, 1300, 0);
            let a = lin(q, &[(0.0, 0.0), (0.2, 1.0), (0.8, 1.0), (1.0, 0.0)]);
            let y = -3.0 - 4.0 * q;
            let red = 0xffef4f6b;
            pt.rect_alpha(9.0, y, 1.0, 1.0, red, a);
            pt.rect_alpha(11.0, y, 1.0, 1.0, red, a);
            pt.rect_alpha(8.5, y + 1.0, 4.0, 1.0, red, a);
            pt.rect_alpha(9.5, y + 2.0, 2.0, 1.0, red, a);
        }
        _ => {}
    }
}

/// Corda do cabo de guerra: sai das mãos para a frente (encontra a do outro no meio).
fn rope(pt: &mut Painter) {
    let (rope, dark) = (0xffc8a165, 0xff8f6d3a);
    pt.rect(18.0, 10.0, 14.0, 1.0, rope);
    for x in [20.0, 24.0, 28.0] {
        pt.rect(x, 10.0, 1.0, 1.0, dark);
    }
}

/// Gravata de reunião: colarinho, nó e a gravata pendurada (`top`: onde fica o nó).
fn wear_tie(pt: &mut Painter, top: f32) {
    let (red, dark, white) = (0xff1e3a8a, 0xff172554, 0xfff8fafc);
    pt.rect(8.2, top - 0.2, 1.3, 0.6, white);
    pt.rect(10.5, top - 0.2, 1.3, 0.6, white);
    pt.rect(9.4, top, 1.2, 0.9, dark);
    pt.rect(9.3, top + 0.8, 1.4, 2.2, red);
    pt.rect(9.6, top + 3.0, 0.8, 0.5, red);
}

/// Balão de pensamento com o sonho (biscoito, bola, amigo, coração, estrela).
fn dream_bubble(pt: &mut Painter, dream: u8, t: u64) {
    let q = ph(t, 6000, 0);
    if q < 0.25 {
        return;
    }
    let a = lin(q, &[(0.25, 0.0), (0.35, 1.0), (0.9, 1.0), (1.0, 0.0)]);
    let cloud = 0xfff1f0f7;
    pt.rect_alpha(4.0, 3.0, 1.0, 1.0, cloud, a);
    pt.rect_alpha(2.5, 1.0, 1.5, 1.5, cloud, a);
    pt.rect_alpha(-5.0, -6.0, 8.0, 6.0, cloud, a);
    pt.rect_alpha(-4.0, -7.0, 6.0, 8.0, cloud, a);
    let (x, y) = (-2.5, -4.5);
    match dream {
        1 => {
            pt.rect_alpha(x, y, 3.0, 3.0, 0xffd9a05b, a);
            pt.rect_alpha(x + 0.5, y + 0.5, 0.8, 0.8, 0xff5b3a1e, a);
            pt.rect_alpha(x + 1.8, y + 1.6, 0.8, 0.8, 0xff5b3a1e, a);
        }
        2 => {
            pt.rect_alpha(x, y, 3.0, 3.0, 0xfff97316, a);
            pt.rect_alpha(x + 1.3, y, 0.4, 3.0, 0xff7c2d12, a);
            pt.rect_alpha(x, y + 1.3, 3.0, 0.4, 0xff7c2d12, a);
        }
        3 => {
            // outro Clawd, azulzinho
            pt.rect_alpha(x - 0.5, y + 0.5, 4.0, 2.0, PALETTE[0], a);
            pt.rect_alpha(x, y + 2.5, 0.5, 1.0, PALETTE[0], a);
            pt.rect_alpha(x + 2.5, y + 2.5, 0.5, 1.0, PALETTE[0], a);
            pt.rect_alpha(x + 0.3, y + 1.0, 0.5, 0.6, EYE, a);
            pt.rect_alpha(x + 2.2, y + 1.0, 0.5, 0.6, EYE, a);
        }
        4 => {
            let red = 0xffef4444;
            pt.rect_alpha(x, y, 1.2, 1.2, red, a);
            pt.rect_alpha(x + 1.8, y, 1.2, 1.2, red, a);
            pt.rect_alpha(x, y + 1.0, 3.0, 1.0, red, a);
            pt.rect_alpha(x + 0.6, y + 2.0, 1.8, 0.8, red, a);
            pt.rect_alpha(x + 1.1, y + 2.6, 0.8, 0.6, red, a);
        }
        _ => {
            let gold = 0xfffacc15;
            pt.rect_alpha(x + 1.1, y - 0.5, 0.8, 4.0, gold, a);
            pt.rect_alpha(x - 0.5, y + 1.0, 4.0, 0.8, gold, a);
            pt.rect_alpha(x + 0.5, y + 0.5, 2.0, 2.0, gold, a);
        }
    }
}

/// Biscoito na mão, cada vez menor a cada mordida.
fn cookie_bitten(pt: &mut Painter, t: u64) {
    let bites = (t * 3 / behavior::EAT_MS).min(2) as f32;
    let (dough, chip) = (0xffd9a05b, 0xff5b3a1e);
    let w = 3.0 - bites;
    pt.rect(18.0, 8.0, w.max(1.0), 3.0, dough);
    pt.rect(18.0, 9.0, w.max(1.0) + 0.5, 1.0, dough);
    if bites < 2.0 {
        pt.rect(18.5, 8.5, 0.7, 0.7, chip);
    }
    if bites < 1.0 {
        pt.rect(19.8, 9.8, 0.7, 0.7, chip);
    }
}

/// O corpo do Clawd: pernas, tronco, olhos e braços (dentro do quadro do corpo inteiro).
fn clawd(pt: &mut Painter, p: &Pose, action: Action, t: u64, body: u32) {
    pt.push(0.0, p.leg_a);
    pt.rect(5.0, 13.0, 1.0, 3.0, body);
    pt.rect(12.0, 13.0, 1.0, 3.0, body);
    pt.pop();
    pt.push(0.0, p.leg_b);
    pt.rect(7.0, 13.0, 1.0, 3.0, body);
    if p.kick > 0.0 {
        // perna da frente esticada (voadora)
        pt.rect(14.0, 12.0, 2.0 + p.kick, 2.0, body);
    } else {
        pt.rect(14.0, 13.0, 1.0, 3.0, body);
    }
    pt.pop();

    pt.push(p.torso.0, p.torso.1);
    pt.rect(4.0, 6.0, 12.0, 7.0, body);
    if action == Workout {
        pt.rect(4.0, 6.0, 12.0, 1.0, 0xffef4444);
    }
    // olhos (fechar = metade de baixo)
    let (ex, ey) = p.eyes;
    let eh = 2.0 * p.eye_sy;
    if p.ko {
        // olhos de X
        for x in [6.0, 13.0] {
            for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 2.0), (1.0, 2.0)] {
                pt.rect(x + dx, 7.5 + dy, 1.0, 1.0, EYE);
            }
        }
    } else {
        pt.rect(6.0 + ex, 8.0 + ey + (2.0 - eh), 1.0, eh, p.eye_color);
        pt.rect(13.0 + ex, 8.0 + ey + (2.0 - eh), 1.0, eh, p.eye_color);
    }
    if p.brows {
        pt.rect(5.0 + ex, 7.0, 2.0, 0.6, EYE);
        pt.rect(12.0 + ex, 7.0, 2.0, 0.6, EYE);
    }
    if let Some(m) = p.mouth {
        pt.rect(8.0, 11.0, 4.0, m, EYE);
    }
    wear_head(pt, t, 0.0);
    if pt.tie {
        wear_tie(pt, 12.0);
    }
    if action == Read {
        book(pt, t);
    }
    pt.push(p.arm_l.0, p.arm_l.1);
    pt.rect(2.0, 9.0, 2.0, 2.0, body);
    pt.pop();
    pt.push(p.tool.0, p.tool.1);
    held(pt, action, t);
    pt.pop();
    pt.push(p.arm_r.0, p.arm_r.1);
    pt.rect(16.0, 9.0, if p.long_arm { 3.0 } else { 2.0 } + p.reach, 2.0, body);
    pt.pop();
    if action == Checklist {
        clipboard(pt, t);
    }
    pt.pop(); // tronco
}

/// O que aparece em volta (fora do corpo): confete, coração, notas, zzz, golpes, poeira…
fn effects(pt: &mut Painter, action: Action, t: u64) {
    // o gatinho é mais alto (orelhas): o que fica em cima da cabeça sobe junto
    let up = if pt.kind == Kind::Cat { 3.0 } else { 0.0 };
    match action {
        Juggle => juggle(pt, t),
        Balloon => balloon(pt, t),
        Meditate => aura(pt, t),
        Workout => {
            let q = ph(t, 1600, 0);
            pt.rect_alpha(17.0, 4.0 + 5.0 * q * q, 1.0, 1.0, 0xff7dd3fc, lin(q, &[(0.0, 0.0), (0.2, 1.0), (1.0, 0.0)]));
        }
        Celebrate => confetti(pt, t),
        Eat => {
            // farelinho caindo
            for (i, x) in [9.0, 11.0, 10.0].into_iter().enumerate() {
                let q = ph(t, 900, -(i as i64) * 300);
                pt.rect_alpha(x, 12.0 + 3.2 * q, 0.6, 0.6, 0xffd9a05b, 1.0 - q);
            }
        }
        Sulk => {
            // braços cruzados e uma nuvenzinha com rabisco em cima da cabeça
            if pt.kind == Kind::Clawd {
                pt.rect(6.0, 10.0, 8.0, 1.0, shade(pt.body));
            }
            pt.push(0.0, -up);
            let bob = st(ph(t, 1400, 0), &[(0.0, 0.0), (0.5, -0.5)]);
            let cloud = 0xff9ca3af;
            pt.rect(6.0, 1.0 + bob, 8.0, 2.0, cloud);
            pt.rect(7.0, 0.0 + bob, 3.0, 1.0, cloud);
            pt.rect(11.0, 0.5 + bob, 2.0, 1.0, cloud);
            let ink = 0xff374151;
            pt.rect(8.0, 1.5 + bob, 1.0, 0.6, ink);
            pt.rect(9.0, 2.0 + bob, 1.0, 0.6, ink);
            pt.rect(10.0, 1.5 + bob, 1.0, 0.6, ink);
            pt.rect(11.0, 2.0 + bob, 1.0, 0.6, ink);
            pt.pop();
        }
        Hungry => {
            // barriga roncando: risquinhos do lado
            let q = ph(t, 1600, 0);
            if q > 0.6 {
                let a = lin(q, &[(0.6, 1.0), (1.0, 0.0)]);
                pt.rect_alpha(17.5, 10.0, 1.0, 0.6, 0xffd4d0e0, a);
                pt.rect_alpha(18.5, 11.0, 1.0, 0.6, 0xffd4d0e0, a);
                pt.rect_alpha(17.5, 12.0, 1.0, 0.6, 0xffd4d0e0, a);
            }
        }
        Sneeze => {
            let q = t as f32 / 1500.0;
            if (0.6..1.0).contains(&q) {
                let k = (q - 0.6) / 0.4;
                for (i, (dx, dy)) in [(0.0, 0.0), (1.0, -1.0), (1.5, 1.0), (2.5, 0.0)].into_iter().enumerate() {
                    pt.rect_alpha(17.0 + dx + 3.0 * k, 10.0 - up + dy + i as f32 * 0.2, 0.7, 0.7, 0xffcfe8ff, 1.0 - k);
                }
            }
        }
        Trip => {
            let q = t as f32 / behavior::TRIP_MS as f32;
            if (0.22..0.45).contains(&q) {
                dust(pt, t);
            }
        }
        Popcorn => popcorn(pt, t),
        ChaseTail => dust(pt, t),
        Pounce => {
            let q = t as f32 / behavior::POUNCE_MS as f32;
            if q > 0.9 {
                dust(pt, t);
            }
        }
        Pet => {
            // (sobe só um pouquinho: o coração já vai até o topo da janela)
            pt.push(0.0, -up / 3.0);
            heart(pt, t);
            pt.pop();
        }
        Dance => notes(pt, t),
        Sleep => {
            pt.push(up / 3.0, -up);
            zzz(pt, t);
            if pt.dream > 0 {
                let dream = pt.dream;
                dream_bubble(pt, dream, t);
            }
            pt.pop();
        }
        Ouch => whip_crack(pt, t),
        Punch => {
            let q = t as f32 / behavior::PUNCH_MS as f32;
            if (0.4..0.65).contains(&q) && !gear::scratch(pt, q, 9.0) {
                impact(pt, 25.0, 9.0, t);
            }
        }
        Kick => {
            let q = t as f32 / behavior::KICK_MS as f32;
            if (0.5..0.7).contains(&q) {
                impact(pt, 28.0, 6.0, t);
            }
        }
        Laser => {
            // sai dos olhos (os do gatinho ficam mais para cima)
            pt.push(0.0, -up);
            laser(pt, t);
            pt.pop();
        }
        Spin => whirl(pt, t),
        Block => shield(pt, t),
        Hurt => {
            if t < 250 {
                impact(pt, 19.0, 8.0, t);
            }
        }
        Ko => {
            pt.push(0.0, -up);
            dizzy(pt, t);
            pt.pop();
        }
        Dizzy => {
            // em pé: as estrelinhas giram acima da cabeça
            pt.push(0.0, -5.0 - up);
            dizzy(pt, t);
            pt.pop();
        }
        Run | Flee => dust(pt, t),
        Dash => {
            for (y, len, off) in [(7.0, 5.0, 0i64), (10.0, 7.0, -90), (13.0, 4.0, -180)] {
                let q = ph(t, 270, off);
                pt.rect_alpha(-2.0 - len - 3.0 * q, y, len, 1.0, 0xffd4d0e0, lin(q, &[(0.0, 0.0), (0.3, 0.9), (1.0, 0.0)]));
            }
        }
        Taunt => {
            if ph(t, 1400, 0) < 0.5 {
                // "!" de provocação
                pt.rect(10.0, -3.0 - up, 1.0, 3.0, 0xffef4444);
                pt.rect(10.0, 1.0 - up, 1.0, 1.0, 0xffef4444);
            }
        }
        Duck => {
            let q = (t as f32 / 550.0).min(1.0);
            if q < 0.6 {
                pt.rect_alpha(15.0, 9.0 - 4.0 * q, 1.0, 2.0, 0xff7dd3fc, 1.0 - q);
            }
        }
        Rock | Paper | Scissors if t >= behavior::RPS_SHAKE_MS => hand(pt, action),
        LowBlock => {
            // escudo baixo, rente ao chão
            pt.rect_alpha(19.0, 8.0, 2.0, 8.0, 0xff60a5fa, 0.85);
            pt.rect_alpha(18.0, 9.0, 1.0, 6.0, 0xff60a5fa, 0.85);
            pt.rect_alpha(19.0, 9.0, 1.0, 2.0, 0xffe0f2fe, 0.85);
        }
        LowPunch => {
            let q = t as f32 / behavior::LOW_PUNCH_MS as f32;
            if (0.4..0.65).contains(&q) && !gear::scratch(pt, q, 12.0) {
                impact(pt, 25.0, 12.0, t);
            }
        }
        LowKick => {
            let q = t as f32 / behavior::LOW_KICK_MS as f32;
            if (0.4..0.65).contains(&q) {
                impact(pt, 28.0, 13.0, t);
            }
        }
        Uppercut => {
            let q = t as f32 / behavior::UPPERCUT_MS as f32;
            if (0.15..0.45).contains(&q) {
                impact(pt, 18.0, -1.0 - up, t);
            }
            if (0.15..0.6).contains(&q) {
                // risquinhos de subida embaixo
                for (x, off) in [(7.0, 0i64), (11.0, -60), (15.0, -120)] {
                    let k = ph(t, 180, off);
                    pt.rect_alpha(x, 12.0 + 2.0 * k, 1.0, 2.0, 0xffd4d0e0, 1.0 - k);
                }
            }
        }
        Sweep => {
            let q = t as f32 / behavior::SWEEP_MS as f32;
            if (0.25..0.85).contains(&q) {
                dust(pt, t);
                for x in [-4.0, 24.0] {
                    pt.rect_alpha(x, 14.0, 4.0, 1.0, 0xffd4d0e0, 0.7);
                }
            }
            if (0.45..0.65).contains(&q) {
                impact(pt, 29.0, 13.0, t);
            }
        }
        Fireball => {
            let q = t as f32 / behavior::FIREBALL_MS as f32;
            if q < 0.45 {
                // a bolinha crescendo entre as mãos
                let r = 1.0 + 2.0 * (q / 0.45);
                pt.rect_alpha(19.0 - r / 2.0, 9.5 - r / 2.0, r, r, 0xffef4444, 0.85);
                pt.rect_alpha(19.0 - r / 4.0, 9.5 - r / 4.0, r / 2.0, r / 2.0, 0xfffde68a, 1.0);
            }
        }
        Super => {
            let q = t as f32 / behavior::SUPER_MS as f32;
            if q < 0.3 {
                // faíscas subindo em volta
                rising(pt, t, 300, [0, -100, -200], [(1.0, 10.0), (18.0, 8.0), (10.0, 3.0)], 0xfffde68a, false);
            } else if q < 0.9 {
                // o começo do raio sai das mãos (o resto é desenhado no ringue)
                let flick = st(ph(t, 70, 0), &[(0.0, 0.0), (0.5, 1.0)]);
                let (edge, core) = gear::beam(pt.kind, pt.skin);
                pt.rect(19.0, 6.0 - flick, 12.0, 7.0 + 2.0 * flick, edge);
                pt.rect(19.0, 8.0, 12.0, 3.0, core);
            }
            gear::cannon(pt, q);
        }
        Floored if t < 500 => {
            pt.push(0.0, 3.0 - up);
            dizzy(pt, t);
            pt.pop();
        }
        Lunge | Claws | Hook | Barrel | Charge | Quake | Axe | Jet | Star | Meteor => gear::effects(pt, action, t),
        _ => {}
    }
    if action == Flee {
        let q = ph(t, 700, 0);
        pt.rect_alpha(16.0 + 2.0 * q, 3.0 + 4.0 * q * q, 1.0, 2.0, 0xff7dd3fc, 1.0 - q);
        pt.rect_alpha(2.0 - 2.0 * q, 4.0 + 4.0 * q * q, 1.0, 2.0, 0xff7dd3fc, 1.0 - q);
    }
}

/// Poeirinha atrás dos pés, correndo.
fn dust(pt: &mut Painter, t: u64) {
    for off in [0i64, -120, -240] {
        let q = ph(t, 360, off);
        let a = lin(q, &[(0.0, 0.0), (0.2, 0.7), (1.0, 0.0)]);
        let r = 1.0 + q;
        pt.rect_alpha(2.0 - 5.0 * q, 15.0 - r - q * 2.0, r, r, 0xffc8bfae, a);
    }
}

/// A mão do pedra-papel-tesoura, grande, na frente dele.
fn hand(pt: &mut Painter, action: Action) {
    let (c, edge) = (pt.body, EYE);
    let (x, y) = (21.0, 6.0);
    match action {
        Rock => {
            pt.rect(x - 0.5, y + 0.5, 4.0, 4.0, edge);
            pt.rect(x, y + 1.0, 3.0, 3.0, c);
            if pt.kind == Kind::Cat {
                // patinha fechada: os dedinhos rosa
                for dy in [1.0, 2.0, 3.0] {
                    pt.rect(x + 2.0, y + dy, 1.0, 0.6, 0xfff4a3b4);
                }
            }
        }
        Paper => {
            pt.rect(x - 0.5, y - 1.5, 4.0, 6.0, edge);
            pt.rect(x, y - 1.0, 3.0, 5.0, c);
            pt.rect(x + 1.0, y - 1.0, 0.4, 3.0, edge);
            pt.rect(x + 2.0, y - 1.0, 0.4, 3.0, edge);
            if pt.kind == Kind::Cat {
                // patinha aberta: a almofadinha
                pt.rect(x + 0.5, y + 2.5, 2.0, 1.5, 0xfff4a3b4);
            }
        }
        _ => {
            // tesoura: dois dedos em V
            for (dx, dy) in [(0.0, 3.0), (1.0, 2.0), (2.0, 1.0), (3.0, 0.0)] {
                pt.rect(x + dx, y + dy - 1.0, 1.0, 1.0, c);
            }
            for (dx, dy) in [(0.0, 3.0), (1.0, 4.0), (2.0, 5.0), (3.0, 6.0)] {
                pt.rect(x + dx, y + dy - 1.0, 1.0, 1.0, c);
            }
            pt.rect(x - 1.0, y + 1.5, 1.5, 2.0, c);
        }
    }
}

/// Estrelinha de pancada (amarela e branca), piscando.
fn impact(pt: &mut Painter, x: f32, y: f32, t: u64) {
    let big = st(ph(t, 120, 0), &[(0.0, true), (0.5, false)]);
    let r = if big { 2.0 } else { 1.0 };
    pt.rect(x - r, y, 2.0 * r + 1.0, 1.0, 0xfffde68a);
    pt.rect(x, y - r, 1.0, 2.0 * r + 1.0, 0xfffde68a);
    pt.rect(x, y, 1.0, 1.0, 0xffffffff);
    if big {
        for (dx, dy) in [(-2.0, -2.0), (2.0, -2.0), (-2.0, 2.0), (2.0, 2.0)] {
            pt.rect(x + dx, y + dy, 1.0, 1.0, 0xfff59e0b);
        }
    }
}

/// Laser dos olhos: carrega, dispara um raio comprido, apaga.
fn laser(pt: &mut Painter, t: u64) {
    let q = t as f32 / behavior::LASER_MS as f32;
    if q < 0.3 {
        // brilho carregando nos olhos
        let a = q / 0.3;
        pt.rect_alpha(12.0, 7.0, 3.0, 4.0, 0xffef4444, a * 0.5);
        return;
    }
    if q >= 0.8 {
        return;
    }
    let len = lin(q, &[(0.3, 2.0), (0.45, 22.0), (0.8, 22.0)]);
    let flick = st(ph(t, 80, 0), &[(0.0, 0.0), (0.5, 0.5)]);
    pt.rect(14.0, 8.0 - flick, len, 2.0 + flick * 2.0, 0xffef4444);
    pt.rect(14.0, 8.5, len, 1.0, 0xfffde68a);
    if len > 20.0 {
        impact(pt, 14.0 + len, 9.0, t);
    }
}

/// Riscos de vento em volta do tornado.
fn whirl(pt: &mut Painter, t: u64) {
    for (i, y) in [2.0, 6.0, 10.0, 14.0].iter().enumerate() {
        let q = ph(t, 300, -(i as i64) * 75);
        let x = lin(q, &[(0.0, 0.0), (0.5, 20.0), (1.0, 0.0)]);
        pt.rect_alpha(x - 2.0, *y, 4.0, 1.0, 0xffd4d0e0, 0.8);
    }
    let q = t as f32 / behavior::SPIN_MS as f32;
    if (0.55..0.75).contains(&q) {
        impact(pt, 27.0, 8.0, t);
    }
}

/// Escudo azul na frente.
fn shield(pt: &mut Painter, t: u64) {
    let a = lin((t as f32 / 700.0).min(1.0), &[(0.0, 0.0), (0.1, 0.85), (0.8, 0.85), (1.0, 0.0)]);
    pt.rect_alpha(19.0, 4.0, 2.0, 11.0, 0xff60a5fa, a);
    pt.rect_alpha(18.0, 6.0, 1.0, 7.0, 0xff60a5fa, a);
    pt.rect_alpha(19.0, 5.0, 1.0, 3.0, 0xffe0f2fe, a);
}

/// Nocaute: estrelinhas girando em cima da cabeça.
fn dizzy(pt: &mut Painter, t: u64) {
    for i in 0..3 {
        let a = (ph(t, 1200, -(i * 400)) * std::f32::consts::TAU).sin();
        let b = (ph(t, 1200, -(i * 400)) * std::f32::consts::TAU).cos();
        let (x, y) = (10.0 + 5.0 * a, 7.0 + 1.5 * b);
        let color = if b > 0.0 { 0xfffde68a } else { 0xfff59e0b };
        pt.rect(x, y, 1.0, 1.0, color);
    }
}

/// Chicotinho estalando atrás dele e gotinhas de suor voando.
fn whip_crack(pt: &mut Painter, t: u64) {
    let brown = 0xff7a4a2a;
    if t < 260 {
        // cabo e a corda descendo em curva até as costas
        let q = t as f32 / 260.0;
        pt.rect(-9.0, -9.0, 2.0, 4.0, 0xff3b2516);
        let lash: [(f32, f32); 8] = [(-7.0, -8.0), (-5.0, -8.0), (-3.0, -7.0), (-1.0, -6.0), (0.0, -4.0), (1.0, -2.0), (2.0, 0.0), (2.0, 2.0)];
        let shown = ((q * lash.len() as f32).ceil() as usize).clamp(1, lash.len());
        for &(x, y) in &lash[..shown] {
            pt.rect(x, y, 2.0, 1.0, brown);
        }
    }
    if (180..520).contains(&t) {
        // estalo
        let a = 1.0 - (t - 180) as f32 / 340.0;
        for (x, y, w, h) in [(1.0, 1.0, 1.0, 1.0), (-1.0, 3.0, 2.0, 1.0), (3.0, -1.0, 1.0, 2.0), (-1.0, -1.0, 1.0, 1.0), (4.0, 3.0, 1.0, 1.0)] {
            pt.rect_alpha(x, y, w, h, 0xfffde68a, a);
        }
    }
    if t >= 150 {
        // suor
        let q = ((t - 150) as f32 / 700.0).min(1.0);
        let a = 1.0 - q;
        pt.rect_alpha(15.0 + 3.0 * q, 4.0 - 4.0 * q + 6.0 * q * q, 1.0, 2.0, 0xff7dd3fc, a);
        pt.rect_alpha(3.0 - 3.0 * q, 5.0 - 3.0 * q + 6.0 * q * q, 1.0, 2.0, 0xff7dd3fc, a);
    }
}

/// Modo turbo: risquinhos de velocidade atrás dele e uma gota de suor de vez em quando.
pub fn draw_turbo(pt: &mut Painter, t: u64) {
    for (y, len, off) in [(7.0, 4.0, 0i64), (10.0, 6.0, -120), (13.0, 3.0, -240)] {
        let q = ph(t, 360, off);
        let a = lin(q, &[(0.0, 0.0), (0.3, 0.8), (1.0, 0.0)]);
        pt.rect_alpha(-2.0 - len - 3.0 * q, y, len, 1.0, 0xffd4d0e0, a);
    }
    let q = ph(t, 1400, 0);
    if q < 0.5 {
        pt.rect_alpha(16.0, 4.0 + 6.0 * q, 1.0, 2.0, 0xff7dd3fc, 1.0 - 2.0 * q);
    }
}

fn desk(pt: &mut Painter, t: u64) {
    pt.rect(17.0, 11.0, 13.0, 1.0, 0xff7a5236);
    pt.rect(18.0, 12.0, 1.0, 4.0, 0xff5c3d28);
    pt.rect(28.0, 12.0, 1.0, 4.0, 0xff5c3d28);
    pt.rect(24.0, 9.0, 2.0, 2.0, 0xff3b3552);
    pt.rect(19.0, 1.0, 11.0, 8.0, 0xff3b3552);
    pt.rect(20.0, 2.0, 9.0, 6.0, 0xff120f24);
    let lines: [(f32, f32, u32); 6] = [(0.0, 4.0, 0xffb494ff), (1.0, 5.0, 0xff6ee7b7), (2.0, 3.0, ORANGE), (1.0, 6.0, 0xffe9e7f2), (0.0, 3.0, 0xffb494ff), (2.0, 4.0, 0xff6ee7b7)];
    let k = (ph(t, 3000, 0) * 6.0).floor() * 2.0;
    for offset in [0.0, 12.0] {
        for (i, (indent, w, c)) in lines.iter().enumerate() {
            let y = 3.0 + offset + i as f32 * 2.0 - k;
            if (2.0..8.0).contains(&y) {
                pt.rect(21.0 + indent, y, *w, 1.0, *c);
            }
        }
    }
    pt.rect_alpha(28.0, 8.0, 1.0, 1.0, 0xff34d399, st(ph(t, 1100, 0), &[(0.0, 1.0), (0.5, 0.3)]));
    pt.rect(18.0, 10.0, 5.0, 1.0, 0xffd4d0e0);
}

fn telescope(pt: &mut Painter, t: u64) {
    let leg = 0xff4b4466;
    for (x, y, h) in [(22.0, 9.0, 7.0), (21.0, 9.0, 3.0), (20.0, 12.0, 2.0), (19.0, 14.0, 2.0), (23.0, 9.0, 3.0), (24.0, 12.0, 2.0), (25.0, 14.0, 2.0)] {
        pt.rect(x, y, 1.0, h, leg);
    }
    pt.rect(21.0, 8.0, 3.0, 1.0, leg);
    pt.rect(17.0, 7.0, 2.0, 2.0, 0xff2a2540);
    pt.rect(19.0, 6.0, 3.0, 2.0, 0xffd9d4ee);
    pt.rect(22.0, 5.0, 3.0, 2.0, 0xffd9d4ee);
    pt.rect(25.0, 4.0, 3.0, 2.0, 0xffd9d4ee);
    pt.rect(28.0, 3.0, 2.0, 3.0, 0xff8b7fc7);
    let a = st(ph(t, 1400, 0), &[(0.0, 1.0), (0.5, 0.35)]);
    pt.rect_alpha(33.0, -5.0, 1.0, 3.0, 0xfffde68a, a);
    pt.rect_alpha(32.0, -4.0, 3.0, 1.0, 0xfffde68a, a);
    pt.rect_alpha(36.0, -7.0, 1.0, 1.0, 0xfffde68a, 1.35 - a);
}

fn magnifier(pt: &mut Painter) {
    pt.rect(18.0, 8.0, 1.0, 1.0, 0xff7a5236);
    pt.rect(19.0, 5.0, 2.0, 2.0, 0xffbfe3ff);
    pt.rect(19.0, 5.0, 1.0, 1.0, 0xffffffff);
    pt.rect(19.0, 4.0, 2.0, 1.0, 0xff4b4466);
    pt.rect(19.0, 7.0, 2.0, 1.0, 0xff4b4466);
    pt.rect(18.0, 5.0, 1.0, 2.0, 0xff4b4466);
    pt.rect(21.0, 5.0, 1.0, 2.0, 0xff4b4466);
}

fn rising(pt: &mut Painter, t: u64, period: u64, offsets: [i64; 3], pixels: [(f32, f32); 3], color: u32, reverse: bool) {
    for (off, (x, y)) in offsets.iter().zip(pixels) {
        let mut q = ph(t, period, *off);
        if reverse {
            q = 1.0 - q;
        }
        let a = lin(q, &[(0.0, 0.0), (0.2, 0.8), (1.0, 0.0)]);
        pt.rect_alpha(x, y - 4.0 * q, 1.0, 1.0, color, a);
    }
}

fn mug(pt: &mut Painter, t: u64) {
    rising(pt, t, 1800, [0, 600, 1200], [(19.0, 6.0), (20.0, 5.0), (19.0, 4.0)], 0xffd4d0e0, false);
    // o gatinho toma leite numa caneca azul
    let (cup, drink) = match pt.kind {
        Kind::Clawd => (0xfff4f1ea, 0xff6b4226),
        Kind::Cat => (0xff7cb7f2, 0xfffffdf5),
    };
    pt.rect(18.0, 8.0, 3.0, 3.0, cup);
    pt.rect(18.0, 8.0, 3.0, 1.0, drink);
    pt.rect(21.0, 9.0, 1.0, 1.0, cup);
}

fn book(pt: &mut Painter, t: u64) {
    pt.rect(4.0, 13.0, 12.0, 1.0, 0xff9f3a4a);
    pt.rect(5.0, 10.0, 5.0, 3.0, 0xfff5ecd7);
    pt.rect(10.0, 10.0, 5.0, 3.0, 0xfffbf5e6);
    pt.rect(6.0, 11.0, 3.0, 1.0, 0xffcdbf9f);
    pt.rect(11.0, 11.0, 3.0, 1.0, 0xffcdbf9f);
    let sx = lin(ph(t, 3200, 0), &[(0.0, 1.0), (0.7, 1.0), (0.85, 0.0), (1.0, -1.0)]);
    pt.push_scale(0.0, 0.0, sx, 1.0, 10.0, 0.0);
    pt.rect(10.0, 10.0, 5.0, 3.0, 0xfffffaf0);
    pt.pop();
}

fn plant(pt: &mut Painter, t: u64) {
    let grown = 0.2 + 0.16 * (t / 1000).min(5) as f32;
    pt.push_scale(0.0, 0.0, 1.0, grown, 0.0, 12.0);
    pt.rect(22.0, 8.0, 1.0, 4.0, 0xff22c55e);
    pt.rect(20.0, 9.0, 2.0, 1.0, 0xff4ade80);
    pt.rect(23.0, 8.0, 2.0, 1.0, 0xff4ade80);
    pt.rect(21.0, 7.0, 1.0, 1.0, 0xff4ade80);
    if t >= 4000 {
        pt.rect(22.0, 6.0, 1.0, 1.0, 0xfff472b6);
    }
    pt.pop();
    pt.rect(20.0, 12.0, 6.0, 1.0, 0xffea580c);
    pt.rect(21.0, 13.0, 4.0, 3.0, 0xffc2410c);
}

fn watering_can(pt: &mut Painter, t: u64) {
    pt.rect(16.0, 6.0, 1.0, 2.0, 0xff64748b);
    pt.rect(17.0, 6.0, 3.0, 3.0, 0xff94a3b8);
    pt.rect(20.0, 6.0, 1.0, 1.0, 0xff94a3b8);
    pt.rect(21.0, 5.0, 1.0, 1.0, 0xff94a3b8);
    rising(pt, t, 900, [0, 300, 600], [(22.0, 6.0), (22.0, 8.0), (23.0, 7.0)], 0xff38bdf8, true);
}

fn coin(pt: &mut Painter, t: u64) {
    let dy = lin(ph(t, 1200, 0), &[(0.0, 0.0), (0.45, -12.0), (0.55, -12.0), (1.0, 0.0)]);
    let sx = st(ph(t, 240, 0), &[(0.0, 1.0), (0.5, 0.4)]);
    pt.push_scale(0.0, dy, sx, 1.0, 18.0, 0.0);
    pt.rect(17.0, 7.0, 2.0, 2.0, 0xfffacc15);
    pt.rect(17.0, 7.0, 1.0, 1.0, 0xfffef08a);
    pt.pop();
}

fn clipboard(pt: &mut Painter, t: u64) {
    pt.rect(17.0, 6.0, 5.0, 7.0, 0xff8b5a3c);
    pt.rect(18.0, 5.0, 3.0, 1.0, 0xff9ca3af);
    pt.rect(18.0, 7.0, 3.0, 5.0, 0xfff8fafc);
    pt.rect(19.0, 8.0, 2.0, 1.0, 0xffcbd5e1);
    pt.rect(19.0, 10.0, 2.0, 1.0, 0xffcbd5e1);
    if (0.3..0.95).contains(&ph(t, 2400, 0)) {
        pt.rect(18.0, 8.0, 1.0, 1.0, 0xff22c55e);
    }
    if t >= 800 && (0.3..0.95).contains(&ph(t, 2400, -800)) {
        pt.rect(18.0, 10.0, 1.0, 1.0, 0xff22c55e);
    }
    let (dx, dy) = st(ph(t, 2400, 0), &[(0.0, (-1.0, 2.0)), (0.15, (-2.0, 3.0)), (0.33, (-1.0, 4.0)), (0.48, (-2.0, 5.0)), (0.66, (0.0, 0.0))]);
    pt.push(dx, dy);
    pt.rect(22.0, 5.0, 1.0, 3.0, 0xfffacc15);
    pt.rect(22.0, 8.0, 1.0, 1.0, EYE);
    pt.pop();
}

fn juggle(pt: &mut Painter, t: u64) {
    let path = |q: f32| -> (f32, f32) {
        let xs = [(0.0, 0.0), (0.125, 3.0), (0.25, 7.0), (0.375, 11.0), (0.5, 14.0), (0.75, 7.0), (1.0, 0.0)];
        let ys = [(0.0, 0.0), (0.125, -8.0), (0.25, -11.0), (0.375, -8.0), (0.5, 0.0), (0.75, 2.0), (1.0, 0.0)];
        (lin(q, &xs), lin(q, &ys))
    };
    for (color, off) in [(0xff844dfe, 0), (0xfffde68a, 500), (0xff6ee7b7, 1000)] {
        let (x, y) = path(ph(t, 1500, off));
        pt.rect(2.0 + x.round(), 7.0 + y.round(), 2.0, 2.0, color);
    }
}

fn balloon(pt: &mut Painter, t: u64) {
    let sway = st(ph(t, 1200, 0), &[(0.0, -1.0), (0.5, 1.0)]);
    pt.push(sway, 0.0);
    pt.rect(18.0, -7.0, 3.0, 1.0, 0xffef4444);
    pt.rect(17.0, -6.0, 5.0, 4.0, 0xffef4444);
    pt.rect(18.0, -2.0, 3.0, 1.0, 0xffef4444);
    pt.rect(19.0, -1.0, 1.0, 1.0, 0xffb91c1c);
    pt.rect(18.0, -6.0, 1.0, 1.0, 0xfffca5a5);
    pt.pop();
    pt.rect(19.0, 0.0, 1.0, 2.0, 0xffd4d0e0);
    pt.rect(18.0, 2.0, 1.0, 3.0, 0xffd4d0e0);
    pt.rect(17.0, 5.0, 1.0, 2.0, 0xffd4d0e0);
}

fn aura(pt: &mut Painter, t: u64) {
    for (x, y, c, off) in [(1.0, 3.0, 0xffb494ff, 0), (18.0, 2.0, 0xfffde68a, 500), (0.0, 10.0, 0xfffde68a, 1000), (19.0, 11.0, 0xffb494ff, 250)] {
        pt.rect_alpha(x, y, 1.0, 1.0, c, st(ph(t, 1600, off), &[(0.0, 1.0), (0.5, 0.35)]));
    }
}

fn confetti(pt: &mut Painter, t: u64) {
    let pieces: [(f32, f32, u32, i64); 8] = [
        (-9.0, -8.0, 0xff844dfe, 0),
        (8.0, -9.0, 0xfffde68a, -150),
        (-6.0, -12.0, 0xff6ee7b7, -300),
        (5.0, -13.0, 0xfff472b6, -450),
        (-11.0, -3.0, 0xff38bdf8, -600),
        (11.0, -4.0, 0xff844dfe, -750),
        (0.0, -14.0, 0xfffde68a, -900),
        (-3.0, -10.0, 0xfff472b6, -1050),
    ];
    for (i, (dx, dy, c, off)) in pieces.iter().enumerate() {
        let q = ph(t, 1200, *off);
        let e = 1.0 - (1.0 - q) * (1.0 - q);
        pt.rect_alpha(9.0 + (i % 3) as f32 + dx * e, 4.0 + dy * e, 1.0, 1.0, *c, 1.0 - q);
    }
}

fn heart(pt: &mut Painter, t: u64) {
    let q = (t as f32 / 1000.0).min(1.0);
    let a = lin(q, &[(0.0, 0.0), (0.2, 1.0), (1.0, 0.0)]);
    let dy = -7.0 * (1.0 - (1.0 - q) * (1.0 - q));
    let c = 0xfff472b6;
    pt.push(0.0, dy);
    for (x, y, w) in [(9.0, -4.0, 1.0), (11.0, -4.0, 1.0), (8.0, -3.0, 5.0), (9.0, -2.0, 3.0), (10.0, -1.0, 1.0)] {
        pt.rect_alpha(x, y, w, 1.0, c, a);
    }
    pt.pop();
}

fn notes(pt: &mut Painter, t: u64) {
    for (i, off) in [0i64, -800, -1600].iter().enumerate() {
        let q = ph(t, 2400, *off);
        let a = lin(q, &[(0.0, 0.0), (0.2, 1.0), (1.0, 0.0)]);
        let (x0, drift) = if i == 1 { (-3.0, -3.0) } else { (20.0, 3.0) };
        let (x, y) = (x0 + drift * q, 6.0 - 9.0 * q);
        pt.rect_alpha(x + 1.0, y, 1.0, 3.0, 0xff844dfe, a);
        pt.rect_alpha(x, y + 2.0, 1.0, 1.0, 0xff844dfe, a);
        pt.rect_alpha(x + 2.0, y, 1.0, 1.0, 0xff844dfe, a);
    }
}

fn zzz(pt: &mut Painter, t: u64) {
    for off in [0i64, -800, -1600] {
        let q = ph(t, 2400, off);
        let a = lin(q, &[(0.0, 0.0), (0.2, 1.0), (1.0, 0.0)]);
        let (x, y) = ((13.0 + 4.0 * q).round(), (3.0 - 9.0 * q).round());
        let c = 0xffb494ff;
        pt.rect_alpha(x, y, 3.0, 1.0, c, a);
        pt.rect_alpha(x + 1.0, y + 1.0, 1.0, 1.0, c, a);
        pt.rect_alpha(x, y + 2.0, 3.0, 1.0, c, a);
    }
}

/// Animações das brincadeiras e da batalha andando (para a folha de prévia e os testes).
#[cfg(test)]
const NEW: [Action; 14] = [Run, Flee, Dash, Duck, Grab, Throw, Carry, Ride, Taunt, Vault, Rock, Paper, Scissors, Dizzy];

/// Humor, coisas de bicho e o resto da vida dele.
#[cfg(test)]
const LIFE: [Action; 18] = [Eat, Sulk, Hungry, Sneeze, Hiccup, Trip, Popcorn, Peek, Sit, Climb, Hang, Pounce, ChaseTail, Tug, Gift, Hug, Count, Build];

/// Animações do duelo (jogo de luta).
#[cfg(test)]
const FIGHT: [Action; 9] = [Crouch, LowBlock, LowPunch, LowKick, Uppercut, Sweep, Fireball, Super, Floored];

/// Os golpes próprios dos lutadores do duelo.
#[cfg(test)]
const OWN: [Action; 10] = [Lunge, Claws, Hook, Barrel, Charge, Quake, Axe, Jet, Star, Meteor];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::behavior::BRAIN;

    #[test]
    fn every_action_draws_without_panicking_and_stays_near_the_body() {
        let all = BRAIN.iter().map(|(a, _)| *a).chain([Celebrate, Pet, Dangle, Fall, Land, Ouch]).chain(NEW).chain(FIGHT).chain(OWN).chain(LIFE);
        for action in all {
            for t in (0..6000).step_by(97) {
                for flip in [false, true] {
                    for (_, kind) in KINDS {
                        let mut c = Canvas::new(240, 160);
                        let mut p = Painter::new(&mut c, 90.0, 100.0, 3.0, flip);
                        p.kind = kind;
                        draw(&mut p, action, t, (1.0, -1.0));
                        assert!(c.px.iter().any(|px| px >> 24 > 0), "{kind:?} {action:?} desenhou nada");
                        // nada sai da janela (que deixa 18 pixels do sprite de cada lado e 12 em cima)
                        let (x0, y0) = (90 - 18 * 3, 100 - 12 * 3);
                        for y in 0..160 {
                            for x in 0..240 {
                                if c.px[y * 240 + x] >> 24 > 0 {
                                    assert!(x >= x0 && x < 90 + 38 * 3 && y >= y0 && y < 100 + 16 * 3, "{kind:?} {action:?} t={t}: ({x}, {y}) fora");
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_skin_stays_in_the_window_and_shows() {
        for skin in SKINS {
            for action in [Idle, Walk, Guard, Punch, Kick, Hurt, Ko, Crouch, Sweep, Uppercut, Super, Floored, Sleep, Celebrate].into_iter().chain(OWN) {
                for t in (0..3000).step_by(137) {
                    for (_, kind) in KINDS {
                        let mut plain = Canvas::new(240, 160);
                        let mut p = Painter::new(&mut plain, 90.0, 100.0, 3.0, false);
                        p.kind = kind;
                        draw(&mut p, action, t, (0.0, 0.0));
                        let mut c = Canvas::new(240, 160);
                        let mut p = Painter::new(&mut c, 90.0, 100.0, 3.0, true);
                        p.kind = kind;
                        p.skin = skin;
                        p.armed = t % 2 == 1;
                        draw(&mut p, action, t, (0.0, 0.0));
                        let (x0, y0) = (90 - 18 * 3, 100 - 12 * 3);
                        for y in 0..160 {
                            for x in 0..240 {
                                if c.px[y * 240 + x] >> 24 > 0 {
                                    assert!(x >= x0 && x < 90 + 38 * 3 && y >= y0 && y < 100 + 16 * 3, "{skin:?} {kind:?} {action:?} t={t}: ({x}, {y}) fora");
                                }
                            }
                        }
                    }
                }
            }
            // a skin muda o desenho
            let mut plain = Canvas::new(240, 160);
            draw(&mut Painter::new(&mut plain, 90.0, 100.0, 3.0, false), Idle, 50, (0.0, 0.0));
            let mut c = Canvas::new(240, 160);
            let mut p = Painter::new(&mut c, 90.0, 100.0, 3.0, false);
            p.skin = skin;
            draw(&mut p, Idle, 50, (0.0, 0.0));
            assert_ne!(plain.px, c.px, "{skin:?} não aparece");
            assert_eq!(Skin::from_id(skin.id()), skin);
        }
        assert_eq!(Skin::from_id("???"), Skin::None);
    }

    #[test]
    fn flip_mirrors_the_props() {
        let mut right = Canvas::new(240, 160);
        draw(&mut Painter::new(&mut right, 90.0, 100.0, 3.0, false), Computer, 0, (0.0, 0.0));
        let mut left = Canvas::new(240, 160);
        draw(&mut Painter::new(&mut left, 90.0, 100.0, 3.0, true), Computer, 0, (0.0, 0.0));
        // a mesa (x 17..30 do sprite) fica à direita num e espelhada à esquerda no outro
        let has = |c: &Canvas, r: std::ops::Range<usize>| (100..140).any(|y| r.clone().any(|x| c.px[y * 240 + x] >> 24 > 0));
        assert!(has(&right, 160..170) && !has(&right, 70..80));
        assert!(has(&left, 70..80) && !has(&left, 160..170));
    }
}

/// `CLAWD_PREVIEW=arquivo.ppm cargo test preview -- --ignored`: todas as animações numa folha.
#[cfg(test)]
#[test]
#[ignore]
fn preview() {
    use crate::behavior::BRAIN;
    let Ok(path) = std::env::var("CLAWD_PREVIEW") else { return };
    // CLAWD_PREVIEW_SET=batalha: só as poses da batalha, quadros espalhados pela duração de cada golpe
    let set = std::env::var("CLAWD_PREVIEW_SET").unwrap_or_default();
    let battle = set == "batalha" || set == "novas" || set == "luta" || set == "lutadores" || set == "vida";
    let actions: Vec<Action> = if set == "vida" {
        LIFE.to_vec()
    } else if set == "novas" {
        NEW.to_vec()
    } else if set == "luta" {
        FIGHT.to_vec()
    } else if set == "lutadores" {
        OWN.to_vec()
    } else if battle {
        vec![Guard, Punch, Kick, Laser, Spin, Block, Hurt, Ko]
    } else {
        BRAIN.iter().map(|(a, _)| *a).chain([Celebrate, Pet, Dangle, Fall, Land, Ouch]).collect()
    };
    let (cw, ch, frames) = (150usize, 110usize, 6usize);
    let time = |action: Action, f: usize| -> u64 {
        let mut one = || 0.0;
        match behavior::duration(action, &mut one) {
            Some(d) if battle && d < 2000 => (d * (2 * f as u64 + 1)) / 12,
            _ => 150 + f as u64 * 410,
        }
    };
    // CLAWD_PREVIEW_KIND=gato: o gatinho
    let kind = Kind::from_id(&std::env::var("CLAWD_PREVIEW_KIND").unwrap_or_default());
    let mut sheet = Canvas::new(cw * frames, ch * actions.len());
    for (row, action) in actions.iter().enumerate() {
        for f in 0..frames {
            let mut c = Canvas::new(cw, ch);
            let mut p = Painter::new(&mut c, 45.0, 55.0, 3.0, false);
            p.kind = kind;
            draw(&mut p, *action, time(*action, f), (0.0, 0.0));
            for y in 0..ch {
                for x in 0..cw {
                    sheet.px[(row * ch + y) * sheet.w + f * cw + x] = c.px[y * cw + x];
                }
            }
        }
    }
    let mut out = format!("P6 {} {} 255\n", sheet.w, sheet.h).into_bytes();
    for px in &sheet.px {
        let a = (px >> 24) & 255;
        let bg = 0x1a;
        for shift in [16, 8, 0] {
            let c = (px >> shift) & 255;
            out.push((c + bg * (255 - a) / 255) as u8);
        }
    }
    std::fs::write(path, out).unwrap();
}

/// `CLAWD_ICON_DIR=pasta cargo test icon_rgba -- --ignored`: o rosto do Clawd em RGBA cru (16..256 px).
#[cfg(test)]
#[test]
#[ignore]
fn icon_rgba() {
    let Ok(dir) = std::env::var("CLAWD_ICON_DIR") else { return };
    for size in [16usize, 24, 32, 48, 64, 256] {
        let mut c = Canvas::new(size, size);
        let s = size as f32 / 16.0;
        {
            let mut p = Painter::new(&mut c, -2.0 * s, (size as f32 - 10.0 * s) / 2.0 - 6.0 * s, s, false);
            draw(&mut p, Idle, 0, (0.0, 0.0));
        }
        let mut out = Vec::with_capacity(size * size * 4);
        for px in &c.px {
            out.extend_from_slice(&[(px >> 16) as u8, (px >> 8) as u8, *px as u8, (px >> 24) as u8]);
        }
        std::fs::write(format!("{dir}/icon-{size}.rgba"), out).unwrap();
    }
}

/// `CLAWD_SHEET_DIR=pasta cargo test anim_sheet -- --ignored` (`CLAWD_PREVIEW_KIND=gato`):
/// todas as animações quadro a quadro, para `tools/sheet_gif.py` montar a folha animada.
#[cfg(test)]
#[test]
#[ignore]
fn anim_sheet() {
    use crate::behavior::BRAIN;
    let Ok(dir) = std::env::var("CLAWD_SHEET_DIR") else { return };
    let kind = Kind::from_id(&std::env::var("CLAWD_PREVIEW_KIND").unwrap_or_default());
    let label = |a: Action| match a {
        Walk => "andar", Idle => "parado", Look => "olhar", Inspect => "lupa", Jump => "pular",
        Computer => "computador", Telescope => "telescópio", Coffee => "café", Read => "ler",
        Dance => "dançar", Sleep => "dormir", Wave => "acenar", Leap => "pulão", Workout => "malhar",
        Juggle => "malabares", Balloon => "balão", Meditate => "meditar", Yawn => "bocejar",
        Checklist => "checklist", Coin => "moeda", Water => "regar", Celebrate => "comemorar",
        Pet => "carinho", Dangle => "pendurado", Fall => "caindo", Land => "aterrissar",
        Ouch => "chicotada", Guard => "guarda", Punch => "soco", Kick => "voadora", Laser => "laser",
        Block => "escudo", Spin => "tornado", Hurt => "levou golpe", Ko => "nocaute", Run => "correr",
        Flee => "fugir", Dash => "investida", Duck => "agachar", Grab => "agarrar", Throw => "arremessar",
        Carry => "segurar", Ride => "carona", Taunt => "provocar", Vault => "pula-sela", Rock => "pedra",
        Paper => "papel", Scissors => "tesoura", Dizzy => "tonto", Crouch => "agachado",
        LowBlock => "defesa baixa", LowPunch => "soco agachado", LowKick => "chute baixo",
        Uppercut => "gancho", Sweep => "rasteira", Fireball => "bola de laser", Super => "super",
        Floored => "derrubado", Lunge => "bote", Claws => "garras", Hook => "arpéu", Barrel => "barril",
        Charge => "investida viking", Quake => "terremoto", Axe => "machadada", Jet => "jato",
        Star => "tiro de cima", Meteor => "meteoro", Eat => "comer", Sulk => "emburrado", Hungry => "fome",
        Sneeze => "espirro", Hiccup => "soluço", Trip => "tropeção", Popcorn => "pipoca", Peek => "espiar",
        Sit => "sentar", Climb => "escalar", Hang => "pendurar", Pounce => "bote", ChaseTail => "rabo",
        Tug => "cabo de guerra", Gift => "presente", Hug => "abraço", Count => "contar", Build => "construir",
    };
    let actions: Vec<Action> = BRAIN
        .iter()
        .map(|(a, _)| *a)
        .chain([Celebrate, Pet, Dangle, Fall, Land, Ouch, Guard, Punch, Kick, Laser, Block, Spin, Hurt, Ko])
        .chain(NEW)
        .chain(FIGHT)
        .chain(LIFE)
        .collect();
    let (cw, ch, frames, step) = (150usize, 100usize, 80u64, 60u64);
    let mut bin = Vec::new();
    for action in &actions {
        let mut one = || 0.5;
        // golpes e reações curtas repetem com uma pausinha
        let cycle = behavior::duration(*action, &mut one).filter(|&d| d < 4000).map(|d| d + 400);
        for f in 0..frames {
            let t = cycle.map_or(f * step, |c| (f * step) % c);
            let mut c = Canvas::new(cw, ch);
            let mut p = Painter::new(&mut c, 45.0, 47.0, 3.0, false);
            p.kind = kind;
            draw(&mut p, *action, t, (0.0, 0.0));
            for px in &c.px {
                bin.extend_from_slice(&px.to_le_bytes());
            }
        }
    }
    let names: Vec<String> = actions.iter().map(|a| serde_json::Value::String(label(*a).into()).to_string()).collect();
    std::fs::create_dir_all(&dir).unwrap();
    let meta = format!("{{\"w\":{cw},\"h\":{ch},\"frames\":{frames},\"frame_ms\":{step},\"names\":[{}]}}", names.join(","));
    std::fs::write(format!("{dir}/sheet.json"), meta).unwrap();
    std::fs::write(format!("{dir}/sheet.bin"), bin).unwrap();
}
