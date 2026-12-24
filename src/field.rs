//! A janelinha da Guerra de Clawds: um pedaço do mapa (a câmera segue a ação), o placar em cima, as
//! armas embaixo e o minimapa. Recolhida, vira uma tirinha com de quem é a vez. Só desenho e onde
//! cada clique cai: a regra do jogo fica em `war`.

mod boss;
pub mod ending;
mod ghost;
mod idol;
mod juice;
mod omen;
mod scene;
mod snake;
pub mod show;

use crate::behavior::{Action, CROUCH_MS};
use crate::canvas::Canvas;
use crate::render::TextRaster;
use crate::sprite::{self, Kind, Painter, Skin};
use crate::war::boss::Act;
use crate::war::{Boost, Crate, Fighter, Fx, Loot, Phase, Prop, Thing, Twist, War, Weapon};
use crate::war::{BANNER_MS, BUILD_REACH, ENDLESS, FX_MS, HEAL, JET_FUEL, REST_MS, SHIELD, TALL, UNDO, UNDO_R, UNDO_REACH, WEAPONS};
use crate::warmap::{self, Land, Map};

const PANEL: u32 = 0xff1b1730;
const SHIELD_BLUE: u32 = 0xff60a5fa;
const SKY: u32 = 0xff8ec5ff;
const PANEL_EDGE: u32 = 0xff3a3550;
const SLOT: u32 = 0xff2a2540;
const DARK: u32 = 0xff0e0b18;
const WHITE: u32 = 0xffffffff;
const HINT: u32 = 0xffc9c3e6;
const YELLOW: u32 = 0xfffacc15;
const RED: u32 = 0xffef4444;
const ORANGE: u32 = 0xfffb923c;
const OUTLINE: u32 = 0xff120b06;

/// Até quanto a terra de cima escurece a de baixo.
const SHADE: i32 = 40;

/// Cores de cada mapa.
struct Theme {
    /// Céu, de cima para baixo.
    sky: [u32; 2],
    /// Morros ao longe.
    far: [u32; 2],
    /// Terra: a normal, a escura e a clara.
    dirt: [u32; 3],
    deep: u32,
    /// Superfície: a de cima e a de baixo.
    top: [u32; 2],
    sea: u32,
    foam: u32,
    /// Cipó, corda ou cabo dos degraus.
    rope: u32,
    /// Nuvens (0: não tem).
    cloud: u32,
}

fn theme(map: Map) -> &'static Theme {
    match map {
        Map::Isles => &Theme {
            sky: [0xff5aa9e6, 0xffbfe6f7],
            far: [0xff8fc7e8, 0xff74b3d8],
            dirt: [0xff8a5a3c, 0xff7d5036, 0xff976545],
            deep: 0xff5f3b29,
            top: [0xff6fce58, 0xff4aa53a],
            sea: 0xd02b6cb0,
            foam: 0xe6bfe3ff,
            rope: 0xff4c8a35,
            cloud: 0xfff4fbff,
        },
        Map::Cave => &Theme {
            sky: [0xff1c1830, 0xff2a2342],
            far: [0xff241f3b, 0xff2f2848],
            dirt: [0xff6a5a72, 0xff5e4f66, 0xff76657e],
            deep: 0xff40354a,
            top: [0xff8f7f9b, 0xff7b6b87],
            sea: 0xd01f7a6d,
            foam: 0xe67fe3cf,
            rope: 0xff6b4f38,
            cloud: 0,
        },
        Map::Snow => &Theme {
            sky: [0xff7d9cc4, 0xffdbe8f3],
            far: [0xffb9cde2, 0xff9fb8d4],
            dirt: [0xff7f93ad, 0xff7487a1, 0xff8c9fb8],
            deep: 0xff56687f,
            top: [0xffffffff, 0xffd9e8f5],
            sea: 0xd0245a86,
            foam: 0xf0e8f6ff,
            rope: 0xff8a9bb0,
            cloud: 0xffe6eef7,
        },
        Map::Desert => &Theme {
            sky: [0xffef9f5a, 0xfffbe3b0],
            far: [0xffe6b071, 0xffd99a5c],
            dirt: [0xffcf8d4f, 0xffc27f43, 0xffdb9c5d],
            deep: 0xff935a2e,
            top: [0xfff3cf86, 0xffe3b566],
            sea: 0xf0b98a4a,
            foam: 0xf0e8c98c,
            rope: 0xff8a5a30,
            cloud: 0xfffdeccb,
        },
        Map::Moon => &Theme {
            sky: [0xff07070f, 0xff1a1a33],
            far: [0xff20203a, 0xff2a2a48],
            dirt: [0xff8d8f9e, 0xff828493, 0xff999bab],
            deep: 0xff5a5c6b,
            top: [0xffc6c8d6, 0xffaaacbc],
            sea: 0xf0120f2a,
            foam: 0xc06d5bd0,
            rope: 0xff50526a,
            cloud: 0,
        },
        Map::Cheese => &Theme {
            sky: [0xff9c5d8f, 0xfff0b7a6],
            far: [0xffd592a0, 0xffc47e93],
            dirt: [0xfff2c14b, 0xffe9b43c, 0xfff8cf67],
            deep: 0xffc98a22,
            top: [0xfffde28d, 0xfff7d063],
            sea: 0xf0b83227,
            foam: 0xf0e8604c,
            rope: 0xffa06a4a,
            cloud: 0xfff7cfc4,
        },
        Map::Office => &Theme {
            sky: [0xff56657f, 0xff8b9ab3],
            far: [0xff7f8ea8, 0xff6d7c97],
            dirt: [0xff4e5873, 0xff465069, 0xff57627e],
            deep: 0xff363e54,
            top: [0xff7f8cb0, 0xff66739a],
            sea: 0xf04a2c1a,
            foam: 0xf0c69a6b,
            rope: 0xff2f3646,
            cloud: 0xffb9c5d8,
        },
        Map::Volcano => &Theme {
            sky: [0xff2a0f1c, 0xff8c2f22],
            far: [0xff521a22, 0xff441620],
            dirt: [0xff4b3a40, 0xff423338, 0xff57444a],
            deep: 0xff2b2024,
            top: [0xff77595a, 0xff614a4c],
            sea: 0xf0e2571d,
            foam: 0xffffd34d,
            rope: 0xff6a4a3a,
            cloud: 0xff4a2430,
        },
        Map::Park => &Theme {
            sky: [0xff150f38, 0xff7a3b86],
            far: [0xff33205a, 0xff2a1a4a],
            dirt: [0xff5a4668, 0xff503d5e, 0xff665274],
            deep: 0xff352843,
            top: [0xff62b08a, 0xff3f8a6a],
            sea: 0xe0203f8f,
            foam: 0xe6a9c8ff,
            rope: 0xffd9c27a,
            cloud: 0xff4d3478,
        },
        Map::Jungle => &Theme {
            sky: [0xff3f8f8a, 0xffd8efb0],
            far: [0xff6fb09a, 0xff4a8f78],
            dirt: [0xff6e5638, 0xff624b30, 0xff7c6343],
            deep: 0xff3f3020,
            top: [0xff64b84a, 0xff3f8f38],
            sea: 0xe0256b5f,
            foam: 0xe6a8f0d0,
            rope: 0xff4c7a35,
            cloud: 0xffe8f8e0,
        },
        Map::Desktop => &Theme {
            sky: [0xff123a4a, 0xff7fd0b4],
            far: [0xff2f8f86, 0xff25766f],
            dirt: [0xff3a4358, 0xff333b4f, 0xff434d64],
            deep: 0xff15304a,
            top: [0xff8f9bb5, 0xff6f7b96],
            // a tela azul
            sea: 0xf00a63c9,
            foam: 0xf0dbeafe,
            rope: 0xff59647e,
            cloud: 0xffa9dfcd,
        },
    }
}

pub const KEYS_HINT: &str = "A/D andar · W/S mirar · Enter pular (2× mortal para trás) · Backspace pulo reto · Espaço (segurar) atira · botão direito ou M: armas · Tab: ver cada Clawd · P passa a vez · H recolhe · Esc sai";

/// Tecla de cada arma, na ordem de `WEAPONS`.
pub const KEYS: [&str; WEAPONS.len()] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "=", "F", "V", "C", "E", "G", "Z", "Q", "T", "N", "B", "K", "X", "L"];

/// Quanto a notícia e a fala ficam na tela.
const FEED_MS: u64 = 3800;
const SPEECH_MS: u64 = 2400;
/// O amassado de quem acabou de cair, e uma volta do mortal.
const LAND_MS: u64 = 350;
const SPIN_MS: u64 = 720;

/// Menu de armas: colunas, tamanho de cada quadradinho, margem e o rodapé com o nome.
const MENU_COLS: i32 = 9;
const MENU_CELL: (i32, i32) = (25, 21);
const MENU_PAD: i32 = 4;
const MENU_FOOT: i32 = 17;

/// Tamanhos da janela: quanto do mapa aparece (em pixels do sprite).
pub const SIZES: [(i32, i32); 3] = [(240, 136), (310, 180), (430, 246)];
/// O menor pedaço do mapa que a janela mostra: cabem as armas. (O maior é o mapa: `Cam::most`.)
const VIEW_MIN: (i32, i32) = (240, 110);
/// Quanto de céu dá para ver em cima do mapa.
const SKY_ROOM: i32 = 40;
/// As duas barras, em pixels do sprite.
const TOP_BAR: i32 = 13;
const LOW_BAR: i32 = 25;
/// De uma arma até a outra, na barra de baixo.
const SLOT_WIDE: i32 = 11;
/// Quantas cabem em cada uma das duas fileiras dela.
const SLOT_COLS: usize = 13;
/// De quanto em quanto tempo (ms) a câmera anda o passo cheio de `Cam::follow`.
const CAM_BEAT: f32 = 32.0;
/// De quanto em quanto tempo sai um quadro (ms): com algo se mexendo (o relógio do Windows bate a cada
/// 15,6 ms, então 15 pega todas as batidas) e com tudo quieto.
pub const FAST_MS: u64 = 15;
pub const CALM_MS: u64 = 30;
/// PC lento ou janela enorme: nunca espera mais que isto.
const SLOW_MS: u64 = 100;

/// Está na hora do próximo quadro? Devolve a hora marcada dele, para passar na próxima chamada como
/// `last` (0: desenha já). A hora vai de `step` em `step`, então um atraso pequeno não se acumula.
/// `cost`: quanto levou o último quadro; desenhar nunca toma mais que metade do tempo.
pub fn frame_due(now: u64, last: u64, step: u64, cost: u64) -> Option<u64> {
    let step = step.max((2 * cost).min(SLOW_MS));
    let due = last + step;
    (now >= due).then_some(if now < due + step { due } else { now })
}

/// Escalas que o zoom deixa escolher.
const ZOOMS: std::ops::RangeInclusive<i32> = 2..=8;

/// A janelinha: escala, quanto do mapa aparece e para onde a câmera olha.
#[derive(Clone, Copy, Debug)]
pub struct Cam {
    pub s: i32,
    pub vw: i32,
    pub vh: i32,
    /// Tamanho do mapa.
    land: (i32, i32),
    x: f32,
    y: f32,
    /// Quanto dá para descer além do fundo do mapa (na vitrine do painel, que tem botões embaixo).
    under: i32,
    /// Você arrastou o mapa: fica ali até mexer no jogo.
    pub free: bool,
}

/// O que tem num ponto da janela.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// Barra de cima: arrasta a janela.
    Bar,
    /// Borda ou canto: muda o tamanho. -1, 0 ou 1 em cada direção.
    Edge(i32, i32),
    /// Recolhe na tirinha.
    Fold,
    /// Muda o volume.
    Volume,
    Close,
    Weapon(Weapon),
    /// Ponto do mapa, clicado no minimapa.
    Mini(f32, f32),
    /// Ponto do mapa.
    Field(f32, f32),
}

impl Cam {
    /// Num mapa de tamanho `land`. `size`: posição em `SIZES`; `s`: pixels de tela por pixel do sprite.
    pub fn new(land: (i32, i32), size: usize, s: i32) -> Cam {
        let (vw, vh) = SIZES[size.min(SIZES.len() - 1)];
        Cam { s, vw, vh, land, x: (land.0 - vw) as f32 / 2.0, y: 60.0, under: 0, free: false }
    }

    /// A janela que melhor preenche `w` × `h` pixels com esta escala.
    pub fn fit(land: (i32, i32), s: i32, w: i32, h: i32) -> Cam {
        let mut cam = Cam::new(land, 0, s);
        cam.resize(w, h);
        cam
    }

    /// O maior pedaço que a janela mostra: o mapa todo e o céu.
    fn most(&self) -> (i32, i32) {
        (self.land.0, self.land.1 + SKY_ROOM)
    }

    /// Muda o tamanho da janela para caber em `w` × `h` pixels; aparece mais (ou menos) mapa.
    pub fn resize(&mut self, w: i32, h: i32) {
        self.vw = (w / self.s).clamp(VIEW_MIN.0, self.most().0);
        self.vh = (h / self.s - TOP_BAR - LOW_BAR).clamp(VIEW_MIN.1, self.most().1);
        self.place(self.x, self.y);
    }

    /// A menor escala em que o mapa enche uma janela de `w` × `h`, sem baixar da de agora.
    pub fn fill(&self, w: i32, h: i32) -> Cam {
        let s = (self.s..=*ZOOMS.end()).find(|s| w / s <= self.most().0).unwrap_or(*ZOOMS.end());
        Cam::fit(self.land, s, w, h)
    }

    /// Aproxima ou afasta uma janela de `w` × `h` pixels; o ponto do mapa em (x, y) fica onde está.
    /// `false`: já está no limite.
    pub fn zoom(&mut self, closer: bool, (w, h): (i32, i32), (x, y): (i32, i32)) -> bool {
        let s = if closer { self.s + 1 } else { self.s - 1 };
        let whole = (self.vw, self.vh) == self.most();
        let tight = w / s.max(1) < VIEW_MIN.0 || h / s.max(1) < VIEW_MIN.1 + TOP_BAR + LOW_BAR;
        if !ZOOMS.contains(&s) || (closer && tight) || (!closer && whole) {
            return false;
        }
        let (mx, my) = self.world(x, y);
        self.s = s;
        self.resize(w, h);
        let (nx, ny) = self.world(x, y);
        self.place(self.x + mx - nx, self.y + my - ny);
        true
    }

    /// Anda com o mapa sem prender a câmera ali (puxando a borda da esquerda ou a de cima).
    pub fn shift(&mut self, dx: i32, dy: i32) {
        self.place(self.x + dx as f32, self.y + dy as f32);
    }

    fn top(&self) -> i32 {
        TOP_BAR * self.s
    }

    /// Tamanho da janela em pixels.
    pub fn size(&self) -> (i32, i32) {
        (self.vw * self.s, (TOP_BAR + self.vh + LOW_BAR) * self.s)
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.free = true;
        self.place(self.x + dx, self.y + dy);
    }

    /// Põe o ponto do mapa no meio.
    pub fn look(&mut self, x: f32, y: f32) {
        self.place(x - self.vw as f32 / 2.0, y - self.vh as f32 / 2.0);
    }

    fn place(&mut self, x: f32, y: f32) {
        self.x = x.clamp(0.0, (self.land.0 - self.vw) as f32);
        self.y = y.clamp(-SKY_ROOM as f32, (self.land.1 + self.under - self.vh) as f32);
    }

    /// Onde a ação está: o tiro, a explosão, quem caiu ou quem joga.
    fn action(war: &War) -> (f32, f32) {
        let me = war.acting();
        match war.phase {
            Phase::Flying => {
                if let Some(at) = war.foe().and_then(boss::focus) {
                    return at;
                }
                if let Some(s) = war.shells.iter().find(|s| s.weapon != Weapon::Boulder).or(war.shells.first()) {
                    return (s.x, s.y);
                }
                // o tiro já foi e ele continua fugindo: a câmera vai junto
                if let Some(f) = war.fighters.iter().filter(|f| f.alive && !f.grounded && !me.walking).max_by(|a, b| a.vx.abs().total_cmp(&b.vx.abs())) {
                    return (f.x, f.y);
                }
            }
            Phase::Settle { .. } => {
                // alguém tem algo a dizer
                let talking = war.news.filter(|n| war.now < n.at + SPEECH_MS).and_then(|n| n.speech(war));
                if let Some((i, _)) = talking {
                    return (war.fighters[i].x, war.fighters[i].y - 14.0);
                }
                if let Some(f) = war.fighters.iter().filter(|f| f.alive && !f.grounded).max_by(|a, b| a.vx.abs().total_cmp(&b.vx.abs())) {
                    return (f.x, f.y);
                }
                if let Some(p) = war.props.iter().find(|p| p.fuse.is_some()) {
                    return (p.x, p.y);
                }
                if let Some(e) = war.effects.last() {
                    return (e.x, e.y);
                }
            }
            Phase::Over { winner, .. } => {
                if let Some(f) = war.fighters.iter().find(|f| f.alive && (Some(f.team) == winner || war.won(f.team))) {
                    return (f.x, f.y - 10.0);
                }
            }
            Phase::Turn { .. } => {}
        }
        (me.x + me.dir * 30.0, me.y - 18.0)
    }

    /// Um quadro (30 por segundo): vai suave até a ação.
    ///
    /// `ms`: quanto tempo passou desde a última vez, para a velocidade não depender dos quadros por
    /// segundo. `true`: ainda está andando.
    pub fn follow(&mut self, war: &War, ms: f32) -> bool {
        if self.free && matches!(war.phase, Phase::Turn { .. }) {
            return false;
        }
        self.free = false;
        let (x, y) = Cam::action(war);
        let (tx, ty) = (x - self.vw as f32 / 2.0, y - self.vh as f32 / 2.0);
        // tiro rápido: a câmera acelera junto
        let k = if war.phase == Phase::Flying { 0.3 } else { 0.16 };
        let k = 1.0 - (1.0 - k as f32).powf(ms / CAM_BEAT);
        let (x, y) = (self.x, self.y);
        self.place(x + (tx - x) * k, y + (ty - y) * k);
        // (menos que isto por batida não dá para ver)
        (self.x - x).abs().max((self.y - y).abs()) > 0.1 * ms / CAM_BEAT
    }

    /// Ponto da janela → ponto do mapa.
    pub fn world(&self, x: i32, y: i32) -> (f32, f32) {
        let s = self.s as f32;
        (self.x.round() + x as f32 / s, self.y.round() + (y - self.top()) as f32 / s)
    }

    /// Canto de cima/esquerdo e tamanho do minimapa, em pixels.
    fn mini(&self) -> (i32, i32, i32, i32) {
        // (mapa maior, minimapa um pouco maior)
        let w = (60 + (self.land.0 - warmap::W).max(0) / 40) * self.s;
        let h = w * self.land.1 / self.land.0;
        (self.vw * self.s - w - 3 * self.s, self.top() + 3 * self.s, w, h)
    }

    /// Canto do quadradinho da arma `i`.
    fn slot(&self, i: usize) -> (i32, i32) {
        let (col, row) = ((i % SLOT_COLS) as i32, (i / SLOT_COLS) as i32);
        ((3 + col * SLOT_WIDE) * self.s, self.top() + (self.vh + 2 + row * SLOT_WIDE) * self.s)
    }

    /// Canto e tamanho do menu de armas, em pixels.
    fn menu(&self) -> (i32, i32, i32, i32) {
        let rows = (WEAPONS.len() as i32 + MENU_COLS - 1) / MENU_COLS;
        let w = (MENU_COLS * MENU_CELL.0 + 2 * MENU_PAD) * self.s;
        let h = (rows * MENU_CELL.1 + 2 * MENU_PAD + MENU_FOOT) * self.s;
        ((self.vw * self.s - w) / 2, self.top() + (self.vh * self.s - h) / 2, w, h)
    }

    fn menu_cell(&self, i: usize) -> (i32, i32) {
        let (x, y, ..) = self.menu();
        let i = i as i32;
        (x + (MENU_PAD + i % MENU_COLS * MENU_CELL.0) * self.s, y + (MENU_PAD + i / MENU_COLS * MENU_CELL.1) * self.s)
    }

    /// Com o menu aberto: a arma embaixo do mouse. `None`: fora de todas.
    pub fn menu_hit(&self, x: i32, y: i32) -> Option<Weapon> {
        let (w, h) = (MENU_CELL.0 * self.s, MENU_CELL.1 * self.s);
        (0..WEAPONS.len()).find(|&i| {
            let (cx, cy) = self.menu_cell(i);
            (cx..cx + w).contains(&x) && (cy..cy + h).contains(&y)
        }).map(|i| WEAPONS[i])
    }

    pub fn hit(&self, x: i32, y: i32) -> Spot {
        let s = self.s;
        let (w, h) = self.size();
        // a beirada fina em volta; perto dos cantos, os dois lados de uma vez
        let (thin, long) = ((3 * s / 2).max(4), 8 * s);
        let side = |v: i32, max: i32, t: i32| i32::from(v >= max - t) - i32::from(v < t);
        if side(x, w, thin) != 0 || side(y, h, thin) != 0 {
            return Spot::Edge(side(x, w, long), side(y, h, long));
        }
        if y < self.top() {
            return if x >= w - 12 * s {
                Spot::Close
            } else if x >= w - 24 * s {
                Spot::Fold
            } else if x >= w - 37 * s {
                Spot::Volume
            } else {
                Spot::Bar
            };
        }
        if y >= h - LOW_BAR * s {
            let near = -s / 2..SLOT_WIDE * s - s / 2;
            let i = (0..WEAPONS.len()).find(|&i| near.contains(&(x - self.slot(i).0)) && near.contains(&(y - self.slot(i).1)));
            return i.map_or(Spot::Bar, |i| Spot::Weapon(WEAPONS[i]));
        }
        let (mx, my, mw, mh) = self.mini();
        if (mx..mx + mw).contains(&x) && (my..my + mh).contains(&y) {
            return Spot::Mini((x - mx) as f32 * self.land.0 as f32 / mw as f32, (y - my) as f32 * self.land.1 as f32 / mh as f32);
        }
        let (x, y) = self.world(x, y);
        Spot::Field(x, y)
    }
}

/// Como é cada time.
#[derive(Clone)]
pub struct Side {
    pub name: String,
    pub color: u32,
    pub kind: Kind,
    pub skin: Skin,
}

impl Side {
    /// O seu lado: a skin dourada pinta o corpo todo.
    pub fn new(name: String, body: u32, kind: Kind, skin: Skin) -> Side {
        Side { name, color: if skin == Skin::Gold { 0xffe8b923 } else { body }, kind, skin }
    }

    /// O robô que joga contra este lado: outro bicho, de outra cor.
    pub fn robot(&self) -> Side {
        let color = sprite::PALETTE.iter().copied().find(|&c| c != self.color).unwrap_or(sprite::PALETTE[0]);
        Side { name: "Robô".into(), color, kind: if self.kind == Kind::Cat { Kind::Clawd } else { Kind::Cat }, skin: Skin::None }
    }
}

pub struct Info<'a> {
    pub sides: &'a [Side; 2],
    /// Seu time.
    pub me: usize,
    /// Contra um colega, pela rede: sem o foco o jogo não para.
    pub online: bool,
    /// Aviso grande ("conectando…").
    pub notice: Option<&'a str>,
    /// A janela tem o foco do teclado (senão o jogo está em pausa).
    pub focused: bool,
    /// Onde o mouse está no mapa (para as armas de clicar).
    pub target: Option<(f32, f32)>,
    /// Efeitos reduzidos: sem tremida nem clarão.
    pub calm: bool,
    /// Volume, de 0 a 3.
    pub volume: u8,
    /// Menu de armas aberto, e onde o mouse está na janela.
    pub menu: bool,
    pub mouse: Option<(i32, i32)>,
    /// Pergunta antes de sair ou de passar a vez: o que é e como responder.
    pub ask: Option<(&'a str, &'a str)>,
    /// Passando o replay: que lance é.
    pub replay: Option<&'a str>,
    /// Acabou: o resumo.
    pub card: Option<&'a ending::Card>,
}

/// O mapa inteiro já pintado: só o que explodiu é refeito.
pub struct Field {
    land: Canvas,
    mini: Canvas,
    /// Quanto cada pixel queimou nas explosões, e quantos buracos já entraram na conta.
    burnt: Vec<u8>,
    holes: usize,
    scene: scene::Scene,
    juice: juice::Juice,
}

/// Número "sorteado" fixo para cada pixel da terra.
fn speck(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca6b);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^ (h >> 13)
}

impl Field {
    pub fn new(war: &War, cam: &Cam) -> Field {
        let land = &war.world.land;
        let size = land.w as usize * land.h as usize;
        let mut f = Field {
            land: Canvas::new(land.w as usize, land.h as usize),
            mini: Canvas::new(1, 1),
            burnt: vec![0; size],
            holes: 0,
            scene: scene::Scene::new(war.map),
            juice: juice::Juice::new(war),
        };
        f.scorch(war);
        f.paint(war, (0, 0, land.w, land.h));
        f.rescale(war, cam);
        f
    }

    /// O zoom mudou: só o minimapa depende dele.
    pub fn rescale(&mut self, war: &War, cam: &Cam) {
        let (_, _, w, h) = cam.mini();
        self.mini = Canvas::new(w as usize, h as usize);
        self.shrink(war);
    }

    /// Tem algo se mexendo no campo? (Água, nuvens e bandeiras não contam: devagar, ficam iguais.)
    pub fn lively(&self, war: &War) -> bool {
        let moving = |f: &Fighter| f.alive && (f.walking || !f.grounded || f.flip_at.is_some());
        let tool = war.jet.is_some() || war.drill.is_some() || war.rope.is_some() || war.charge.is_some();
        matches!(war.phase, Phase::Flying | Phase::Settle { .. }) || tool || !war.shells.is_empty() || !war.effects.is_empty() || self.juice.busy() || war.visitor().is_some() || war.fighters.iter().any(moving)
    }

    /// Refaz o minimapa.
    fn shrink(&mut self, war: &War) {
        shrink(&mut self.mini, &war.world.land, war.map);
    }

    /// Refaz os pedaços que mudaram.
    pub fn repaint(&mut self, war: &War) {
        self.scorch(war);
        for &(x0, y0, x1, y1) in &war.dirty {
            // o que ficou embaixo do buraco também muda: a luz vem de cima
            self.paint(war, (x0, y0, x1, y1 + SHADE + 6));
        }
        if !war.dirty.is_empty() {
            self.shrink(war);
        }
    }

    /// A borda das crateras novas fica queimada.
    fn scorch(&mut self, war: &War) {
        let (w, h) = (self.land.w as i32, self.land.h as i32);
        for &(x, y, r) in war.holes.get(self.holes..).unwrap_or_default() {
            if r == UNDO {
                // voltou a ser como era: nem queimado fica
                let far = UNDO_R as i32;
                for py in (y as i32 - far).max(0)..(y as i32 + far).min(h) {
                    for px in (x as i32 - far).max(0)..(x as i32 + far).min(w) {
                        if (px - x as i32).pow(2) + (py - y as i32).pow(2) <= far * far {
                            self.burnt[(py * w + px) as usize] = 0;
                        }
                    }
                }
            }
            if r <= 9.5 {
                continue;
            }
            let far = r as i32 + 5;
            for py in (y as i32 - far).max(0)..(y as i32 + far).min(h) {
                for px in (x as i32 - far).max(0)..(x as i32 + far).min(w) {
                    let d = (px as f32 - x).hypot(py as f32 - y) - r;
                    let burn = (4.4 - d - (speck(px, py) % 20) as f32 / 10.0).clamp(0.0, 3.0) as u8;
                    let old = &mut self.burnt[(py * w + px) as usize];
                    *old = burn.max(*old);
                }
            }
        }
        self.holes = war.holes.len();
    }

    fn paint(&mut self, war: &War, (x0, y0, x1, y1): (i32, i32, i32, i32)) {
        let land = &war.world.land;
        let w = self.land.w;
        let (x0, y0, x1, y1) = (x0.max(0), y0.max(0), x1.min(land.w), y1.min(land.h));
        for y in y0..y1 {
            for x in x0..x1 {
                let i = y as usize * w + x as usize;
                let color = cell(land, theme(war.map), x, y);
                self.land.px[i] = match self.burnt[i] {
                    n if n > 0 && land.at(x, y) => mix(color, 0xff17100f, n as f32 * 0.24),
                    _ => color,
                };
            }
        }
    }

    /// Desenha a janela inteira em `c`.
    pub fn draw(&mut self, c: &mut Canvas, war: &War, info: &Info, cam: &Cam, text: &mut impl TextRaster) {
        self.stage(c, war, info, cam, text);
        self.minimap(c, war, info, cam);
        if !self.scene.gone(war) {
            visit_clock(c, war, cam, text);
        }
        top_bar(c, war, info, cam, text);
        weapons(c, war, cam, text);
        if let Some(line) = info.replay {
            ending::ribbon(c, line, war.now, cam, text);
        } else if let Some(card) = info.card {
            card.draw(c, info.sides, cam, info.mouse, text);
        } else {
            boss::bar(c, war, cam, text);
            feed(c, war, cam, text);
            banner(c, war, info, cam, text);
        }
        if info.menu {
            menu(c, war, info, cam, text);
        }
        if let Some((what, how)) = info.ask {
            ask(c, cam, what, how, text);
        }
        grip(c, cam.s);
    }

    /// Só o campo, sem as barras nem os avisos (o lugar das barras fica como estava).
    fn stage(&mut self, c: &mut Canvas, war: &War, info: &Info, cam: &Cam, text: &mut impl TextRaster) {
        let (w, h) = cam.size();
        if (c.w as i32, c.h as i32) != (w, h) {
            c.resize(w as usize, h as usize);
        }
        let s = cam.s;
        self.scene.tick(war, cam);
        self.juice.tick(war, info.calm);
        // a tremida só mexe no desenho
        let mut cam = *cam;
        let (jx, jy) = self.juice.jolt();
        cam.shift(jx, jy);
        let cam = &cam;
        let (cx, cy) = (cam.x.round() as i32, cam.y.round() as i32);
        self.scene.draw(c, &self.land, war, cam, &self.juice.lights(war));
        (c.ox, c.oy) = (cx * s, cy * s - cam.top());
        frozen(c, war, s, text);
        pads(c, war, s);
        falls(c, war, cam, s);
        idol::temple(c, war, s);
        self.juice.graves(c, war, info.sides, s);
        for p in &war.props {
            prop_at(c, war, p, s);
        }
        for k in &war.crates {
            crate_at(c, war, k, s);
        }
        boss::draw(c, war, s);
        for (i, f) in war.fighters.iter().enumerate().filter(|(_, f)| f.alive && !f.swallowed()) {
            fighter(c, war, i, f, &info.sides[f.team], s);
            bubble(c, war, f, s);
        }
        if !war.acting().swallowed() {
            juice::held(c, war, war.acting(), &info.sides[war.acting().team], s);
        }
        rope(c, war, s);
        umbrella(c, war, s);
        for shell in &war.shells {
            shell_at(c, war, shell.weapon, (shell.x, shell.y), (shell.vx, shell.vy), shell.age, &info.sides[war.fighters[shell.owner].team], s);
        }
        if let Some(stone) = war.boulder() {
            idol::boulder(c, war, stone, s);
        }
        match war.visitor() {
            Some(who) if who.weapon == Weapon::Snake => snake::crawl(c, war, who, s),
            Some(train) => ghost::train(c, war, train, s),
            None => ghost::alarm(c, war, s),
        }
        for shell in war.shells.iter().filter(|k| matches!(k.weapon, Weapon::Grenade | Weapon::Dynamite | Weapon::Sticky)) {
            // quanto falta para o pavio acabar
            let left = shell.fuse.saturating_sub(shell.age).div_ceil(1000);
            let up = if shell.weapon == Weapon::Dynamite { 18.0 } else { 14.0 };
            outlined(c, text, &left.to_string(), (5 * s).max(11), px(shell.x, s), px(shell.y - up, s), if left <= 1 { RED } else { WHITE });
        }
        boss::flying(c, war, s);
        self.juice.draw(c, s);
        effects(c, war, info.calm, s, text);
        wade(c, war, cam);
        tide(c, war, s);
        boss::marks(c, war, s);
        for (i, f) in war.fighters.iter().enumerate().filter(|(_, f)| f.alive) {
            tag(c, war, i, f, info.sides[f.team].color, s, text);
        }
        speech(c, war, s, text);
        if let Phase::Turn { .. } = war.phase {
            if war.jet.is_none() && war.rope.is_none() {
                aim(c, war, info, s);
            }
        }
        (c.ox, c.oy) = (0, 0);
        weather(c, war, cam);
    }

    fn minimap(&self, c: &mut Canvas, war: &War, info: &Info, cam: &Cam) {
        let (x, y, w, h) = cam.mini();
        c.fill(x - 1, y - 1, x + w + 1, y + h + 1, PANEL_EDGE);
        c.fill(x, y, x + w, y + h, 0xff000000 | (theme(war.map).sky[0] & 0xffffff));
        c.draw_over(&self.mini, x, y);
        let at = |mx: f32, my: f32| (x + (mx * w as f32 / cam.land.0 as f32) as i32, y + (my * h as f32 / cam.land.1 as f32) as i32);
        let (_, sy) = at(0.0, war.world.sea);
        c.fill(x, sy.max(y), x + w, y + h, theme(war.map).sea);
        for k in &war.crates {
            let (px, py) = at(k.x, k.y);
            c.fill(px - 1, py - 2, px + 1, py, if matches!(k.loot, Loot::Boost(_)) { YELLOW } else { WHITE });
        }
        for p in war.props.iter().filter(|p| p.thing == Thing::Idol) {
            // é para todo mundo saber que ele está lá
            let (px, py) = at(p.x, p.y);
            c.fill(px - 2, py - 4, px + 2, py, DARK);
            c.fill(px - 1, py - 3, px + 1, py - 1, if (war.now / 400).is_multiple_of(2) { YELLOW } else { WHITE });
        }
        for (i, f) in war.fighters.iter().enumerate().filter(|(_, f)| f.alive) {
            let (px, py) = at(f.x, f.y);
            let blink = i == war.active && (war.now / 300).is_multiple_of(2);
            c.fill(px - 2, py - 4, px + 2, py, DARK);
            c.fill(px - 1, py - 3, px + 1, py - 1, if blink { YELLOW } else { info.sides[f.team].color });
        }
        boss::mini(c, war, at);
        // o pedaço que está na janela
        let ((x0, y0), (x1, y1)) = (at(cam.x, cam.y.max(0.0)), at(cam.x + cam.vw as f32, cam.y + cam.vh as f32));
        for (a, b, d, e) in [(x0, y0, x1, y0 + 1), (x0, y1 - 1, x1, y1), (x0, y0, x0 + 1, y1), (x1 - 1, y0, x1, y1)] {
            c.fill(a, b, d, e, 0xb0ffffff);
        }
    }
}

/// Quanto falta para a visita passar, embaixo do minimapa: quem conta pode estar atrás de alguma coisa.
fn visit_clock(c: &mut Canvas, war: &War, cam: &Cam, text: &mut impl TextRaster) {
    let Some(left) = war.visit_in().filter(|_| war.visitor().is_none() && !matches!(war.phase, Phase::Over { .. })) else { return };
    let (x, y, w, h) = cam.mini();
    let who = war.map.visitor().map_or("", Weapon::name).to_lowercase();
    let (line, color) = match left {
        1 => (format!("{who} nesta vez!"), if war.now / 350 % 2 == 0 { RED } else { YELLOW }),
        n => (format!("{who} em {n} vezes"), if n == 2 { YELLOW } else { WHITE }),
    };
    outlined(c, text, &line, (4 * cam.s).max(11), x + w / 2, y + h + 5 * cam.s, color);
}

/// Cor do pixel (x, y) do terreno (0: ar).
fn cell(land: &Land, th: &Theme, x: i32, y: i32) -> u32 {
    let m = land.mat(x, y);
    if m == 0 {
        return 0;
    }
    if m == warmap::BACK {
        // o fundo da toca: a mesma terra, na sombra; perto do teto, mais escura
        let shade = if speck(x / 2, y / 2) % 9 == 0 { 0.66 } else { 0.54 };
        let near = [1, 4, 9].iter().filter(|d| land.at(x, y - **d)).count() as f32;
        let side = if land.at(x - 1, y) || land.at(x + 1, y) { 0.8 } else { 1.0 };
        return mix(0xff0b0810, th.deep, shade * side * (1.0 - 0.17 * near));
    }
    if m == warmap::VINE {
        return th.rope;
    }
    if m == warmap::TENT {
        // lona listrada, na sombra
        return if x.rem_euclid(44) < 22 { warmap::COLORS[m as usize] } else { 0xffa8927f };
    }
    if m == warmap::PLANKS {
        let row = y.div_euclid(6);
        let seam = y.rem_euclid(6) == 0 || (x + (row & 1) * 15).rem_euclid(30) == 0;
        return if seam || speck(x / 2, y / 2) % 13 == 0 { 0xff3b2a20 } else { warmap::COLORS[m as usize] };
    }
    if let Some(color) = wilds(land, x, y, m) {
        return color;
    }
    if m > warmap::BACK {
        return warmap::COLORS[(m as usize).min(warmap::COLORS.len() - 1)];
    }
    if m == warmap::MAGMA {
        // acesa no meio, escura encostada na pedra
        let deep = [2, 4, 7].iter().filter(|d| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|(dx, dy)| matches!(land.mat(x + dx * **d, y + dy * **d), warmap::MAGMA | 0))).count();
        let color = [0xffa8321a, 0xffe8641e, 0xffffa13d, 0xffffd34d][deep];
        return if speck(x / 2, y / 2) % 7 == 0 { mix(color, 0xffa8321a, 0.35) } else { color };
    }
    if m == warmap::ICE {
        // claro na borda de cima, com riscos de luz na diagonal
        let color = if !land.at(x, y - 1) || !land.at(x - 1, y) {
            0xfff2fbff
        } else if (x + y).rem_euclid(17) < 2 && speck(x / 5, y / 5) % 3 > 0 {
            0xffd8f1fc
        } else if !land.at(x + 1, y) || !land.at(x, y + 1) {
            0xff6fb0d6
        } else {
            warmap::COLORS[warmap::ICE as usize]
        };
        return color;
    }
    if m != warmap::GROUND {
        // objetos: a cor do material, com a borda de baixo mais escura
        let color = warmap::COLORS[(m as usize).min(warmap::COLORS.len() - 1)];
        let edge = !land.at(x, y + 1) || !land.at(x + 1, y);
        return if edge { 0xff000000 | (color >> 1 & 0x7f7f7f) + (color >> 2 & 0x3f3f3f) } else { color };
    }
    if let Some(d) = (1..=3).find(|d| !land.at(x, y - d)) {
        // a superfície, com a franja irregular; a quina de cima pega sol
        return match d {
            3 if !speck(x, 0).is_multiple_of(3) => th.dirt[0],
            1 if !land.at(x - 1, y) || !land.at(x - 1, y - 2) && !land.at(x + 2, y - 2) => mix(th.top[0], 0xffffffff, 0.28),
            _ => th.top[usize::from(d > 1)],
        };
    }
    if !land.at(x + 1, y) || !land.at(x, y + 1) {
        return th.deep;
    }
    let color = match speck(x / 2, y / 2) % 23 {
        0 => th.deep,
        1..=3 => th.dirt[2],
        4..=8 => th.dirt[1],
        _ => th.dirt[0],
    };
    if !land.at(x - 1, y) {
        return th.dirt[2];
    }
    // quanto mais fundo, mais escuro (a franja entre um tom e outro é irregular)
    let rough = (speck(x / 2, y / 2 + 7) % 6) as i32;
    let dark = [6, 18, SHADE].iter().filter(|d| land.at(x, y - **d - rough)).count();
    mix(color, th.deep, dark as f32 * 0.17)
}

/// O que só a selva tem: blocos de pedra, casca, folhas, ruína por dentro e a cachoeira.
fn wilds(land: &Land, x: i32, y: i32, m: u8) -> Option<u32> {
    let color = warmap::COLORS[m as usize];
    let edge = !land.at(x, y + 1) || !land.at(x + 1, y);
    let lit = !land.at(x, y - 1) || !land.at(x - 1, y);
    let dust = speck(x / 2, y / 2);
    // blocos desencontrados, com a junta escura
    let block = |w: i32, h: i32| {
        let row = y.div_euclid(h);
        let bx = x + (row & 1) * w / 2;
        (y.rem_euclid(h) == 0 || bx.rem_euclid(w) == 0, speck(bx.div_euclid(w), row))
    };
    Some(match m {
        warmap::TEMPLE => {
            let (seam, k) = block(18, 9);
            let tone = [0xffa99a74, 0xffa09068, 0xffb3a580, 0xff978a66][k as usize % 4];
            if edge {
                mix(tone, 0xff000000, 0.35)
            } else if lit {
                mix(tone, 0xffffffff, 0.25)
            } else if seam {
                0xff7d7150
            } else if k % 11 == 0 && dust % 3 == 0 {
                0xff6f8f4a
            } else if dust % 17 == 0 {
                mix(tone, 0xff5a5138, 0.4)
            } else {
                tone
            }
        }
        warmap::RUIN => {
            let (seam, k) = block(18, 9);
            let roof = [2, 5, 9].iter().filter(|d| land.at(x, y - **d)).count() as f32;
            let tone = if seam { 0xff38342a } else { [color, 0xff454033, 0xff514c3b][k as usize % 3] };
            mix(tone, 0xff15120e, 0.16 * roof)
        }
        warmap::BARK => {
            // riscos em pé, que serpenteiam devagar
            let sway = (speck(0, y / 13) % 3) as i32;
            let k = speck((x + sway) / 3, y / 26);
            let tone = [0xff7a5233, 0xff6d482c, 0xff88603d, 0xff7a5233, 0xff5d3c24][k as usize % 5];
            if edge { 0xff4a2f1c } else if lit { mix(tone, 0xffffd9a0, 0.25) } else { tone }
        }
        warmap::HOLLOW => {
            let k = speck((x + y / 17) / 3, y / 22);
            let side = if land.at(x - 2, y) || land.at(x + 2, y) || land.at(x, y - 3) { 0.4 } else { 0.0 };
            mix([color, 0xff35241a, 0xff463125][k as usize % 3], 0xff120b08, side)
        }
        warmap::CANOPY | warmap::FOLIAGE => {
            // montinhos de folhas, claros em cima
            let y0 = y + (speck(x.div_euclid(7), 5) % 5) as i32;
            let row = y0.div_euclid(9);
            let col = x + (speck(row, 12) % 14) as i32;
            let (k, dx, dy) = (speck(col.div_euclid(14), row), col.rem_euclid(14) - 7, y0.rem_euclid(9));
            let tuft = dy * 2 + dx.abs() < 7 + (k % 7) as i32;
            if m == warmap::FOLIAGE {
                return Some(if tuft && dust % 3 > 0 { color } else { 0xff245f3a });
            }
            let deep = [8, 22, 44].iter().filter(|d| land.mat(x, y - **d) == warmap::CANOPY).count() as f32;
            if !land.at(x, y - 1) || !land.at(x, y - 2) && dust % 3 > 0 {
                0xff9fe06a
            } else if edge {
                0xff1f5a37
            } else {
                mix(if tuft { 0xff5cbb4e } else { 0xff3c9648 }, 0xff1f5f3c, deep * 0.2)
            }
        }
        warmap::GOLD => {
            // moedas
            let k = speck(x / 3, y / 2);
            if lit { 0xfffff0a8 } else if edge { 0xffb07c18 } else { [0xfff2c53d, 0xffe0a92c, 0xfffbdc6c, 0xfff2c53d, 0xffc98f20][k as usize % 5] }
        }
        warmap::FALLS => [0xff6fc3e8, 0xff8fd6f2, 0xff57aedb, 0xffc9f0ff][speck(x, y / 9) as usize % 4],
        _ => return None,
    })
}

/// O terreno inteiro encolhido para caber em `c` (onde é ar, fica como está).
fn shrink(c: &mut Canvas, land: &Land, map: Map) {
    let th = theme(map);
    for y in 0..c.h {
        for x in 0..c.w {
            let (lx, ly) = ((x as i32 * 2 + 1) * land.w / (2 * c.w as i32), (y as i32 * 2 + 1) * land.h / (2 * c.h as i32));
            let m = land.mat(lx, ly);
            let above = land.at(lx, ly - land.h / c.h as i32);
            c.px[y * c.w + x] = match m {
                0 => 0,
                warmap::BACK => mix(0xff0b0810, th.deep, 0.5),
                warmap::GROUND => if above { th.dirt[0] } else { th.top[0] },
                m => warmap::COLORS[(m as usize).min(warmap::COLORS.len() - 1)],
            };
        }
    }
}

/// Retrato de um chefe para o painel.
pub fn boss_portrait(kind: crate::war::Kind, w: usize, h: usize) -> Canvas {
    boss::portrait(kind, w, h)
}

/// Miniatura do mapa para o painel.
pub fn thumb(map: Map, w: usize, h: usize) -> Canvas {
    let mut c = Canvas::new(w, h);
    let mut over = Canvas::new(w, h);
    let th = theme(map);
    for y in 0..h as i32 {
        c.fill(0, y, w as i32, y + 1, mix(th.sky[0], th.sky[1], y as f32 / h as f32));
    }
    shrink(&mut over, &warmap::sketch(map, 3), map);
    c.draw_over(&over, 0, 0);
    c.fill(0, h as i32 - (h as i32 / 14).max(2), w as i32, h as i32, th.sea);
    c
}

fn mix(a: u32, b: u32, k: f32) -> u32 {
    let ch = |s: u32| {
        let (a, b) = ((a >> s & 255) as f32, (b >> s & 255) as f32);
        ((a + (b - a) * k) as u32) << s
    };
    0xff000000 | ch(16) | ch(8) | ch(0)
}

/// Neve, brasas do vulcão e poeira do deserto passando na frente.
fn weather(c: &mut Canvas, war: &War, cam: &Cam) {
    let (n, color, vx, vy) = match war.map {
        Map::Snow => (46, 0xd0ffffff, 10.0, 26.0),
        Map::Volcano => (26, 0xd0ffa13d, 8.0, -20.0),
        Map::Desert => (20, 0x90f7dfa8, 60.0, 5.0),
        // folhas e papeizinhos: também mostram o vento
        Map::Isles => (9, 0xd06fce58, 0.0, 9.0),
        Map::Office => (6, 0xd0f1f0ea, 0.0, 8.0),
        // confete
        Map::Park => (12, 0xd0f27fb2, 0.0, 11.0),
        Map::Jungle => (10, 0xd06fce58, 0.0, 8.0),
        _ => return,
    };
    let (t, s) = (war.now as f32 / 1000.0, cam.s);
    for i in 0..n {
        let k = speck(i, 31);
        let (w, h) = (cam.vw as f32, cam.vh as f32);
        let speed = 0.6 + (k % 80) as f32 / 100.0;
        let x = ((k % 1009) as f32 + t * (vx * speed + war.wind * 40.0) - cam.x).rem_euclid(w);
        let y = ((k / 1009 % 1013) as f32 + t * vy * speed - cam.y).rem_euclid(h);
        let (x, y) = (px(x, s), cam.top() + px(y, s));
        c.fill(x, y, x + s, (y + s).min(cam.top() + cam.vh * s), color);
    }
}

fn px(v: f32, s: i32) -> i32 {
    (v * s as f32).round() as i32
}

/// Quadrado de `size` pixels do sprite com o meio em (x, y).
fn dot(c: &mut Canvas, x: f32, y: f32, size: f32, color: u32, s: i32) {
    let h = size / 2.0;
    c.fill(px(x - h, s), px(y - h, s), px(x + h, s), px(y + h, s), color);
}

/// Cor do que sai dos respiros do mapa.
fn steam(map: Map) -> u32 {
    match map {
        Map::Volcano => 0xffe3c2,
        Map::Cheese => 0xf4e2a0,
        _ => 0xe6f6ff,
    }
}

/// Os respiros, as ratoeiras e as bocas do buraco de minhoca. Quem está em cima vê a seta de pular.
fn pads(c: &mut Canvas, war: &War, s: i32) {
    let under = war.pad(war.acting());
    for p in &war.world.land.spots {
        let (x, y) = (p.1 as f32, p.2 as f32);
        if !matches!(p.0, warmap::Spot::Spring | warmap::Spot::Portal) || !war.pad_works(p) {
            continue;
        }
        let t = war.now as f32 / 1000.0;
        match (p.0, war.map) {
            (warmap::Spot::Portal, _) => {
                // um anel girando, com o fundo escuro
                for dy in -8i32..=8 {
                    let half = ((64 - dy * dy).max(0) as f32).sqrt() * 0.62;
                    dot_row(c, x, y - 8.0 + dy as f32, half, 0xe0140a2e, s);
                }
                for i in 0..22 {
                    let a = i as f32 * std::f32::consts::TAU / 22.0 + t * 2.4;
                    let color = [0xff7dd3fc, 0xffa78bfa, 0xffe879f9][i % 3];
                    dot(c, x + a.cos() * 5.4, y - 8.0 + a.sin() * 8.4, 1.8, color, s);
                    dot(c, x + (a * 2.0).cos() * 2.4, y - 8.0 + (a * 2.0).sin() * 4.2, 1.0, color & 0xffffff | 0x90000000, s);
                }
            }
            (_, Map::Cheese) => {
                // ratoeira armada
                dot_row(c, x, y - 1.0, 9.0, 0xff9a6a3a, s);
                dot_row(c, x, y - 2.0, 9.0, 0xffc79255, s);
                for i in 0..5 {
                    dot(c, x - 7.0 + i as f32 * 1.4, y - 3.5 - i as f32 * 0.4, 1.4, 0xffcbd5e1, s);
                }
                dot(c, x + 5.0, y - 3.5, 2.4, 0xfff5c542, s);
                dot(c, x, y - 3.5, 2.0, 0xff94a3b8, s);
            }
            (_, Map::Jungle) => {
                // cogumelo que joga para o alto: respira, e afunda com alguém em cima
                let low = if under.is_some_and(|u| (u.1, u.2) == (p.1, p.2)) { 2.0 } else { ((t * 2.2 + x).sin() * 0.5 + 0.5).round() };
                for dy in 0..5 {
                    dot_row(c, x, y - 1.0 - dy as f32, if dy == 0 { 3.0 } else { 2.0 }, if dy == 4 { 0xffc9b48a } else { 0xfff3e6c4 }, s);
                }
                for (dy, half) in [(0, 8.0), (1, 9.0), (2, 9.0), (3, 8.0), (4, 7.0), (5, 5.0), (6, 3.0)] {
                    let up = y - 5.0 + low - dy as f32;
                    dot_row(c, x, up, half + 1.0, 0xff3a0d14, s);
                    dot_row(c, x, up, half, [0xff9b1c2b, 0xffc42a35, 0xffd93a3f, 0xffe5484a, 0xffe5484a, 0xfff0686a, 0xfff0686a][dy as usize], s);
                }
                dot_row(c, x, y - 12.0 + low, 3.0, 0xff3a0d14, s);
                for (dx, dy, size) in [(-5.0, 7.5, 2.0), (0.5, 9.0, 3.0), (5.5, 7.5, 2.0)] {
                    dot(c, x + dx, y - dy + low, size, 0xfffff4dc, s);
                }
            }
            (_, map) => {
                // a boca do respiro e o vapor subindo
                dot_row(c, x, y - 1.0, 6.0, mix(theme(map).top[0], 0xff000000, 0.45), s);
                dot_row(c, x, y - 2.0, 4.0, 0xff120c10, s);
                for i in 0..7 {
                    let k = (t * 0.55 + i as f32 / 7.0).fract();
                    let sway = (t * 2.0 + i as f32 * 1.9).sin() * (1.0 + 4.0 * k);
                    dot(c, x + sway, y - 3.0 - 24.0 * k, 1.6 + 3.0 * k, (((1.0 - k) * 215.0) as u32) << 24 | steam(map), s);
                }
            }
        }
        if under.is_some_and(|u| (u.1, u.2) == (p.1, p.2)) && matches!(war.phase, Phase::Turn { .. }) {
            let up = y - 33.0 - (t * 6.0).sin().abs() * 3.0;
            for i in 0..4 {
                dot_row(c, x, up + i as f32, 0.5 + i as f32, 0xfffff3a0, s);
            }
            dot_row(c, x, up + 4.0, 1.0, 0xfffff3a0, s);
            dot_row(c, x, up + 5.0, 1.0, 0xfffff3a0, s);
        }
    }
}

/// Uma linha deitada, com `x` no meio.
fn dot_row(c: &mut Canvas, x: f32, y: f32, half: f32, color: u32, s: i32) {
    c.fill(px(x - half, s), px(y, s), px(x + half, s), px(y + 1.0, s), color);
}

/// Bola "de pixel": linhas do tamanho de um pixel do sprite.
fn ball(c: &mut Canvas, x: f32, y: f32, r: f32, color: u32, s: i32) {
    for dy in -(r as i32)..=r as i32 {
        let half = (r * r - (dy * dy) as f32).max(0.0).sqrt().round();
        let y = (y.round() as i32 + dy) * s;
        c.fill(px((x - half).round(), s), y, px((x + half + 1.0).round(), s), y + s, color);
    }
}

fn outlined(c: &mut Canvas, text: &mut impl TextRaster, t: &str, size: i32, cx: i32, y: i32, color: u32) {
    let mask = text.mask(t, size, c.w as i32);
    let x = (cx - mask.w as i32 / 2 - c.ox).clamp(2, (c.w as i32 - mask.w as i32 - 2).max(2)) + c.ox;
    let o = (size / 14).max(1);
    for (dx, dy) in [(-o, 0), (o, 0), (0, -o), (0, o), (-o, -o), (o, o), (-o, o), (o, -o)] {
        c.blit_mask(x + dx, y + dy, &mask, OUTLINE);
    }
    c.blit_mask(x, y, &mask, color);
}

/// A água passa na frente das pernas de quem está nela: o cenário, que já tem a água, volta por cima.
fn wade(c: &mut Canvas, war: &War, cam: &Cam) {
    const DEEP: i32 = 14;
    let (s, w, t) = (cam.s, c.w as i32, war.now as f32 / 1000.0);
    let th = theme(war.map);
    let low = cam.top() + cam.vh * s;
    for f in war.fighters.iter().filter(|f| f.alive && f.y > war.world.sea - 3.0) {
        for x in f.x as i32 - 9..=f.x as i32 + 9 {
            let y = scene::surface(war.world.sea, x, t);
            let (x0, y0) = (x * s, y * s);
            if (c.ox..c.ox + w).contains(&x0) {
                c.fill(x0, y0, x0 + s, ((y + DEEP) * s).min(low + c.oy), th.sea);
                c.fill(x0, y0, x0 + s, y0 + s, th.foam);
            }
        }
    }
}

/// Tracejado de até onde a água vai estar quando quem joga agora jogar de novo.
fn tide(c: &mut Canvas, war: &War, s: i32) {
    let Some(y) = war.tide_mark() else { return };
    let y = px(y, s);
    let walk = (war.now / 90) as i32 % 12;
    for i in (c.ox / s - walk) / 12 - 1..=(c.ox + c.w as i32) / s / 12 + 1 {
        let x = (i * 12 + walk) * s;
        c.fill(x, y - 1, x + 7 * s, y + s + 1, 0x90120b06);
        c.fill(x, y, x + 7 * s, y + s, ORANGE);
    }
}

fn pose(war: &War, i: usize, f: &Fighter) -> (Action, u64) {
    if let Phase::Over { winner, at } = war.phase {
        if winner == Some(f.team) || war.won(f.team) {
            return (Action::Celebrate, war.now - at + i as u64 * 130);
        }
    }
    if f.hp <= 0 {
        (Action::Dizzy, war.now)
    } else if war.now < f.hurt_until {
        (Action::Hurt, 700u64.saturating_sub(f.hurt_until - war.now))
    } else if !f.grounded {
        // subindo, de pernas recolhidas
        (if f.vy < 0.0 { Action::Leap } else { Action::Fall }, CROUCH_MS + war.now)
    } else if i == war.active && war.resting() {
        // o agachadinho dura a pausa toda
        (Action::Land, (war.now - f.landed_at) * LAND_MS / REST_MS)
    } else if !f.walking && f.landed_at > 0 && war.now < f.landed_at + LAND_MS {
        (Action::Land, war.now - f.landed_at)
    } else if f.walking {
        (Action::Walk, war.now)
    } else {
        (Action::Idle, war.now + i as u64 * 777)
    }
}

/// A bolha do escudo em volta do Clawd: quanto menos aguenta, mais falhada.
fn bubble(c: &mut Canvas, war: &War, f: &Fighter, s: i32) {
    if f.shield <= 0 {
        return;
    }
    let (cx, cy) = f.center();
    let n = 28;
    for i in (0..n).filter(|i| i * 7 % n < 8 + 20 * f.shield / SHIELD) {
        let a = i as f32 * std::f32::consts::TAU / n as f32 + war.now as f32 / 1500.0;
        let shine = if a.sin() < -0.5 { 0xe0ffffff } else { 0xc060a5fa };
        dot(c, cx + a.cos() * 11.0, cy + a.sin() * 9.5, 1.8, shine, s);
    }
}

fn fighter(c: &mut Canvas, war: &War, i: usize, f: &Fighter, side: &Side, s: i32) {
    let (action, t) = pose(war, i, f);
    let sc = s as f32;
    let dress = |c: &mut Canvas, ox: f32, oy: f32| {
        let mut p = Painter::new(c, ox, oy, sc, f.dir < 0.0);
        p.body = side.color;
        p.kind = side.kind;
        p.skin = side.skin;
        sprite::draw(&mut p, action, t, (0.0, 0.0));
    };
    match f.flip_at.filter(|_| !f.grounded && war.now >= f.hurt_until) {
        Some(at) => {
            // o mortal: o Clawd inteiro gira para trás em volta da barriga
            let r = 16 * s;
            let belly = TALL as f32 / 2.0 * sc;
            let mut still = Canvas::new(2 * r as usize, 2 * r as usize);
            dress(&mut still, r as f32 - sprite::W / 2.0 * sc, r as f32 + belly - sprite::H * sc);
            let turn = ((war.now.saturating_sub(at) * 12 / SPIN_MS).min(12) as f32 / 12.0) * std::f32::consts::TAU;
            c.draw_over(&spun(&still, -turn * f.dir), px(f.x, s) - r - c.ox, (f.y * sc - belly).round() as i32 - r - c.oy);
        }
        None => dress(c, ((f.x - sprite::W / 2.0) * sc).round(), ((f.y - sprite::H) * sc).round()),
    }
    if war.drill.is_some() && i == war.active {
        // a broca girando
        let ((cx, cy), (dx, dy)) = (f.center(), f.aim_dir());
        for k in 0..4 {
            let d = 6.0 + k as f32 * 2.0;
            let spin = if (war.now / 60 + k).is_multiple_of(2) { 0xffcbd5e1 } else { 0xff6b7280 };
            dot(c, cx + dx * d, cy + dy * d, 5.0 - k as f32, spin, s);
        }
    }
    if let Some(fuel) = war.jet.filter(|_| i == war.active) {
        // a mochila, o fogo e o combustível
        let back = f.x - f.dir * 6.0;
        dot(c, back, f.y - 6.0, 4.0, 0xff6b7280, s);
        dot(c, back, f.y - 8.0, 3.0, RED, s);
        if !f.grounded {
            let long = 2.0 + (war.now / 40 % 3) as f32 * 1.6;
            dot(c, back, f.y - 2.0 + long / 2.0, long, ORANGE, s);
            dot(c, back, f.y - 2.5, 2.0, YELLOW, s);
        }
        let (x, y) = (px(f.x, s) - 7 * s, px(f.y + 2.0, s));
        c.fill(x, y, x + 14 * s, y + 2 * s, DARK);
        c.fill(x, y, x + (14.0 * s as f32 * fuel / JET_FUEL) as i32, y + 2 * s, YELLOW);
    }
}

/// O quadro (quadrado) girado em volta do meio, em radianos.
fn spun(src: &Canvas, turn: f32) -> Canvas {
    let mut out = Canvas::new(src.w, src.h);
    let (mid, (sin, cos)) = (src.w as f32 / 2.0, turn.sin_cos());
    for y in 0..out.h {
        for x in 0..out.w {
            let (dx, dy) = (x as f32 + 0.5 - mid, y as f32 + 0.5 - mid);
            let (sx, sy) = (mid + dx * cos + dy * sin, mid - dx * sin + dy * cos);
            if (0.0..src.w as f32).contains(&sx) && (0.0..src.h as f32).contains(&sy) {
                out.px[y * out.w + x] = src.px[sy as usize * src.w + sx as usize];
            }
        }
    }
    out
}

/// A corda, do gancho até a mão.
fn rope(c: &mut Canvas, war: &War, s: i32) {
    let Some(r) = war.rope else { return };
    // da mão até a última quina, e dela até o gancho
    let mut at = war.acting().center();
    let hook = war.bends.first().map_or((r.x, r.y), |b| (b.x, b.y));
    for (x, y) in std::iter::once((r.x, r.y)).chain(war.bends.iter().rev().map(|b| (b.x, b.y))) {
        let n = ((x - at.0).hypot(y - at.1) / 2.0).ceil().max(1.0);
        for i in 0..=n as i32 {
            let k = i as f32 / n;
            dot(c, at.0 + (x - at.0) * k, at.1 + (y - at.1) * k, 1.4, if i % 2 == 0 { 0xffd6a868 } else { 0xff9a6b35 }, s);
        }
        at = (x, y);
    }
    dot(c, hook.0, hook.1, 3.0, OUTLINE, s);
    dot(c, hook.0, hook.1, 2.0, 0xffcbd5e1, s);
}

/// Riscos de espuma descendo pelas cachoeiras.
fn falls(c: &mut Canvas, war: &War, cam: &Cam, s: i32) {
    if war.map != Map::Jungle {
        return;
    }
    const GAP: i32 = 46;
    let (land, sea) = (&war.world.land, war.world.sea as i32);
    let down = (war.now % 1_000_000) as i32 / 7;
    for x in cam.x as i32..cam.x as i32 + cam.vw {
        let from = (speck(x, 3) as i32 % GAP + down * (6 + x % 3) / 6) % GAP;
        for y in (from..sea).step_by(GAP as usize).filter(|&y| land.mat(x, y) == warmap::FALLS) {
            let long = 4 + x % 5;
            let end = (y..y + long).take_while(|&y| y < sea && land.mat(x, y) == warmap::FALLS).count() as i32;
            c.fill(x * s, y * s, (x + 1) * s, (y + end) * s, 0xc0f2fdff);
        }
    }
}

/// A janela que travou fica esbranquiçada, piscando devagar.
fn frozen(c: &mut Canvas, war: &War, s: i32, text: &mut impl TextRaster) {
    let Some(i) = war.stuck_pane() else { return };
    let panes = &war.world.land.panes;
    let [x, y, w, h] = panes[i];
    let a = 0x58 + (0x20 as f32 * (war.now as f32 / 260.0).sin()) as u32;
    // (só o que não está atrás de outra janela; o aviso vai no trecho mais largo)
    let (mut wide, mut at) = (0, (x + w / 2, y + 12));
    for py in y..y + h {
        let mut from = x;
        while from < x + w {
            let hidden = panes[..i].iter().filter(|p| warmap::desk::inside(p, from, py)).map(|p| p[0] + p[2]).max();
            if let Some(end) = hidden {
                from = end;
                continue;
            }
            let to = panes[..i].iter().filter(|p| (p[1]..p[1] + p[3]).contains(&py) && p[0] > from).map(|p| p[0]).min().unwrap_or(x + w).min(x + w);
            c.fill(from * s, py * s, to * s, (py + 1) * s, a << 24 | 0xffffff);
            if to - from > wide {
                (wide, at) = (to - from, ((from + to) / 2, (py + 12).min(y + h - 8)));
            }
            from = to;
        }
    }
    outlined(c, text, "(Não está respondendo)", (4 * s).max(11), at.0 * s, at.1 * s, WHITE);
}

/// O guarda-chuva de quem joga: aberto no ar, fechado na mão no chão.
fn umbrella(c: &mut Canvas, war: &War, s: i32) {
    let f = war.acting();
    if !war.glide || !f.alive || war.rope.is_some() || war.jet.is_some() {
        return;
    }
    if f.grounded {
        for i in 0..9 {
            dot(c, f.x - f.dir * 6.5, f.y - 3.0 - i as f32, if i < 2 { 1.0 } else { 2.6 - i as f32 * 0.2 }, if i < 2 { 0xffcbd5e1 } else { RED }, s);
        }
        return;
    }
    let (x, y) = (f.x, f.y - 15.0);
    c.fill(px(x - 0.5, s), px(y - 8.0, s), px(x + 0.5, s), px(y + 7.0, s), 0xffcbd5e1);
    for i in -9..=9 {
        // gomos vermelhos e brancos
        let up = (81 - i * i) as f32 / 81.0 * 7.0;
        let color = if (i + 9) / 4 % 2 == 0 { RED } else { WHITE };
        let (x0, top) = (px(x + i as f32 - 0.5, s), px(y - 7.0 - up, s));
        c.fill(x0, top - s, x0 + s, px(y - 6.0, s), OUTLINE);
        c.fill(x0, top, x0 + s, px(y - 7.0, s) + i32::from(i % 4 != 0) * s, color);
    }
}

/// O que alguém tem a dizer sobre a última jogada, num balão.
fn speech(c: &mut Canvas, war: &War, s: i32, text: &mut impl TextRaster) {
    let Some((i, line)) = war.news.filter(|n| war.now < n.at + SPEECH_MS).and_then(|n| n.speech(war)) else { return };
    let f = &war.fighters[i];
    let size = (4 * s).max(11);
    let m = text.mask(line, size, 90 * s);
    let (w, h) = (m.w as i32 + 6 * s, m.h as i32 + 3 * s);
    // em cima do nome dele, sem sair da janela
    let cx = px(f.x, s);
    if cx < c.ox - 8 * s || cx > c.ox + c.w as i32 + 8 * s {
        return;
    }
    let x = (cx - w / 2 - c.ox).clamp(2, (c.w as i32 - w - 2).max(2)) + c.ox;
    let y = px(f.y - 15.0, s) - size - size / 3 - 4 * s - h;
    c.fill(x, y + s, x + w, y + h - s, WHITE);
    c.fill(x + s, y, x + w - s, y + h, WHITE);
    for k in 0..3 {
        c.fill(cx - (2 - k) * s, y + h + k * s, cx + (3 - k) * s, y + h + (k + 1) * s, WHITE);
    }
    c.blit_mask(x + 3 * s, y + (h - m.h as i32) / 2, &m, DARK);
}

/// Foguete de pé em (x, y); `up` negativo: de cabeça para baixo.
fn rocket(c: &mut Canvas, x: f32, y: f32, up: f32, s: i32) {
    let mid = y - 25.0;
    let mut r = |dx: f32, y0: f32, w: f32, h: f32, color: u32| {
        let top = if up > 0.0 { mid + y0 } else { mid - y0 - h };
        c.fill(px((x + dx).round(), s), px(top.round(), s), px((x + dx + w).round(), s), px((top + h).round(), s), color);
    };
    r(-11.0, 9.0, 6.0, 16.0, RED);
    r(5.0, 9.0, 6.0, 16.0, RED);
    r(-3.0, 19.0, 6.0, 5.0, 0xff4b5563);
    r(-6.0, -13.0, 12.0, 33.0, 0xfff1f0ea);
    r(3.0, -13.0, 3.0, 33.0, 0xffc3c2bc);
    for k in 0..6 {
        let k = k as f32;
        r(-1.0 - k, -25.0 + k * 2.0, 2.0 + 2.0 * k, 2.0, RED);
    }
    r(-3.0, -7.0, 6.0, 6.0, 0xff2b2f3a);
    r(-2.0, -6.0, 4.0, 4.0, SKY);
}

/// Mina (com a luzinha), barril, estalactite ou foguete.
fn prop_at(c: &mut Canvas, war: &War, p: &Prop, s: i32) {
    match p.thing {
        Thing::Rocket => return rocket(c, p.x, p.y, 1.0, s),
        Thing::Idol => return idol::idol(c, (p.x, p.y), war.now, s),
        _ => {}
    }
    let mut r = |x: f32, y: f32, w: f32, h: f32, color: u32| {
        let (x, y) = (p.x.round() + x, p.y.round() + y);
        c.fill(px(x, s), px(y, s), px(x + w, s), px(y + h, s), color);
    };
    match p.thing {
        Thing::Barrel => {
            r(-4.0, -11.0, 8.0, 11.0, OUTLINE);
            r(-3.0, -10.0, 6.0, 9.0, 0xffc2410c);
            r(-3.0, -8.0, 6.0, 1.0, 0xff7c2d12);
            r(-3.0, -3.0, 6.0, 1.0, 0xff7c2d12);
            r(-1.0, -7.0, 2.0, 3.0, YELLOW);
        }
        Thing::Mine => {
            r(-4.0, -3.0, 8.0, 3.0, OUTLINE);
            r(-3.0, -2.0, 6.0, 1.0, 0xff64748b);
            let on = p.fuse.map_or((war.now / 700).is_multiple_of(2), |f| (f / 90).is_multiple_of(2));
            // (dormindo até a próxima vez: luz amarela, sem piscar)
            let color = if p.born == war.turn { YELLOW } else if on { RED } else { 0xff7f1d1d };
            r(-1.0, -5.0, 2.0, 2.0, color);
        }
        Thing::Spike => {
            for k in 0..7 {
                let half = (7 - k) as f32 / 2.0;
                let y = -15.0 + 2.0 * k as f32;
                r(-half, y, 2.0 * half, 2.0, 0xff7ec3d8);
                r(-half, y, half.max(1.0), 2.0, 0xffbfeaf2);
            }
        }
        Thing::Rocket | Thing::Idol => {}
    }
}

/// A caixa (branca com cruz: vida; de madeira: arma; colorida: efeito) e o paraquedas enquanto desce.
fn crate_at(c: &mut Canvas, war: &War, k: &Crate, s: i32) {
    let sway = if k.grounded { 0.0 } else { (war.now as f32 / 350.0).sin().round() };
    let mut r = |x: f32, y: f32, w: f32, h: f32, color: u32| {
        let (x, y) = (k.x.round() + x + sway, k.y.round() + y);
        c.fill(px(x, s), px(y, s), px(x + w, s), px(y + h, s), color);
    };
    if !k.grounded {
        r(-5.0, -24.0, 10.0, 2.0, RED);
        r(-8.0, -22.0, 16.0, 2.0, RED);
        r(-9.0, -20.0, 18.0, 2.0, RED);
        r(-3.0, -24.0, 6.0, 6.0, WHITE);
        for i in 0..4 {
            let i = i as f32;
            r(-9.0 + i, -18.0 + i * 2.5, 1.0, 2.5, HINT);
            r(8.0 - i, -18.0 + i * 2.5, 1.0, 2.5, HINT);
        }
    }
    r(-5.0, -9.0, 10.0, 9.0, OUTLINE);
    match k.loot {
        Loot::Health => {
            r(-4.0, -8.0, 8.0, 7.0, WHITE);
            r(-1.0, -7.0, 2.0, 5.0, RED);
            r(-3.0, -5.5, 6.0, 2.0, RED);
        }
        Loot::Weapon(_) => {
            r(-4.0, -8.0, 8.0, 7.0, 0xffc68a4e);
            r(-4.0, -6.0, 8.0, 1.0, 0xff8a5a3c);
            r(-4.0, -3.0, 8.0, 1.0, 0xff8a5a3c);
            r(-1.0, -6.0, 2.0, 3.0, YELLOW);
        }
        Loot::Boost(b) => {
            // brilha para chamar a atenção: cada efeito com a sua cor e o seu desenho
            let glow = 0.18 + 0.18 * (war.now as f32 / 260.0).sin();
            let (color, art): (u32, [u8; 5]) = match b {
                Boost::Double => (0xffb91c1c, [0b000110, 0b001100, 0b011110, 0b001100, 0b011000]),
                Boost::Shield => (0xff1d4ed8, [0b011110, 0b011110, 0b011110, 0b001100, 0b001100]),
                Boost::Again => (0xffb7791f, [0b000001, 0b010011, 0b111001, 0b010001, 0b000001]),
            };
            r(-4.0, -8.0, 8.0, 7.0, mix(color, WHITE, glow));
            for (j, row) in art.into_iter().enumerate() {
                for i in (0..6).filter(|i| row >> (5 - i) & 1 == 1) {
                    r(i as f32 - 3.0, j as f32 - 7.0, 1.0, 1.0, if b == Boost::Double { YELLOW } else { WHITE });
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn shell_at(c: &mut Canvas, war: &War, weapon: Weapon, (x, y): (f32, f32), (vx, vy): (f32, f32), age: u64, side: &Side, s: i32) {
    match weapon {
        // nenhuma destas sai voando
        Weapon::Umbrella | Weapon::Undo | Weapon::Swap => {}
        // (`stage` desenha: não cabem num ponto só)
        Weapon::Train | Weapon::Snake | Weapon::Boulder => {}
        Weapon::Bazooka => {
            let v = vx.hypot(vy).max(1.0);
            let (dx, dy) = (vx / v, vy / v);
            for i in 1..6 {
                let k = i as f32;
                dot(c, x - dx * k * 2.6, y - dy * k * 2.6, 2.4 - k * 0.25, 0x00d8d8e0 | (0xb0 - i * 0x1c) << 24, s);
            }
            dot(c, x - dx * 1.5, y - dy * 1.5, 3.0, 0xff4b5563, s);
            dot(c, x, y, 3.0, RED, s);
        }
        Weapon::Grenade => {
            ball(c, x, y - 1.0, 2.0, 0xff2f6b35, s);
            dot(c, x, y - 4.0, 1.6, 0xffcbd5e1, s);
            if (age / 120).is_multiple_of(2) {
                dot(c, x + 1.0, y - 5.5, 1.4, YELLOW, s);
            }
        }
        Weapon::Sticky => {
            // chiclete com pavio
            for (dx, dy) in [(-2.5, 0.5), (2.5, 0.5), (0.0, -3.0), (0.0, 2.0)] {
                dot(c, x + dx, y - 0.5 + dy, 2.4, 0xffdb2777, s);
            }
            ball(c, x, y - 0.5, 2.0, 0xfff472b6, s);
            dot(c, x - 0.6, y - 1.4, 1.0, WHITE, s);
            if (age / 120).is_multiple_of(2) {
                dot(c, x + 1.0, y - 5.0, 1.4, YELLOW, s);
            }
        }
        Weapon::Mole => {
            let d = if vx < 0.0 { -1.0 } else { 1.0 };
            let up = if (age / 80).is_multiple_of(2) { 0.0 } else { 1.0 };
            // (com contorno: embaixo da terra tudo é marrom)
            ball(c, x, y - 1.0, 4.0, OUTLINE, s);
            ball(c, x, y - 1.0, 3.0, 0xffa98a78, s);
            dot(c, x + d * 3.0, y - 0.5, 1.8, 0xfff9a8d4, s);
            dot(c, x + d * 1.2, y - 2.4, 1.0, DARK, s);
            // as patas não param
            dot(c, x + d * 2.0, y + 1.6 + up, 1.6, 0xfff9a8d4, s);
            dot(c, x - d * 2.0, y + 2.6 - up, 1.6, 0xfff9a8d4, s);
        }
        Weapon::Mine => {
            c.fill(px(x - 4.0, s), px(y - 2.0, s), px(x + 4.0, s), px(y + 1.0, s), OUTLINE);
            c.fill(px(x - 3.0, s), px(y - 1.0, s), px(x + 3.0, s), px(y, s), 0xff64748b);
            dot(c, x, y - 3.0, 2.0, YELLOW, s);
        }
        Weapon::Stink => {
            // um queijo que já era, com o cheiro subindo
            ball(c, x, y - 1.0, 2.4, 0xff84a332, s);
            dot(c, x - 1.0, y - 2.0, 1.2, 0xff4d6b16, s);
            dot(c, x + 1.4, y, 1.0, 0xff4d6b16, s);
            let k = (age % 500) as f32 / 500.0;
            dot(c, x + (k * 9.0).sin() * 1.5, y - 5.0 - 5.0 * k, 1.8, (((1.0 - k) * 200.0) as u32) << 24 | 0xa3e635, s);
        }
        Weapon::Pigeon => {
            let d = if vx < 0.0 { -1.0 } else { 1.0 };
            ball(c, x, y, 2.4, 0xff94a3b8, s);
            ball(c, x + d * 3.0, y - 2.0, 1.4, 0xff64748b, s);
            dot(c, x + d * 5.0, y - 1.8, 1.4, ORANGE, s);
            dot(c, x + d * 3.4, y - 2.6, 0.9, RED, s);
            dot(c, x - d, if (age / 80).is_multiple_of(2) { y - 4.0 } else { y + 2.0 }, 3.4, 0xffcbd5e1, s);
            // a carta
            c.fill(px(x + d * 4.0 - 1.5, s), px(y, s), px(x + d * 4.0 + 1.5, s), px(y + 2.0, s), WHITE);
        }
        Weapon::Cooker => {
            let hot = war.shells.iter().any(|k| k.whistling());
            let shake = if hot && (age / 40).is_multiple_of(2) { 0.6 } else { 0.0 };
            let mut r = |dx: f32, dy: f32, w: f32, h: f32, color: u32| c.fill(px(x + dx + shake, s), px(y - 2.0 + dy, s), px(x + dx + shake + w, s), px(y - 2.0 + dy + h, s), color);
            r(-5.0, -5.0, 10.0, 8.0, OUTLINE);
            r(-4.0, -4.0, 8.0, 6.0, if hot { 0xfff87171 } else { 0xff94a3b8 });
            r(-4.0, -4.0, 2.0, 6.0, 0xffcbd5e1);
            r(-5.0, -6.0, 10.0, 2.0, 0xff475569);
            r(-7.0, -3.0, 2.0, 2.0, 0xff1f2937);
            r(5.0, -3.0, 2.0, 2.0, 0xff1f2937);
            r(-1.0, -8.0, 2.0, 2.0, RED);
        }
        Weapon::Cat => {
            let sc = s as f32 * 0.6;
            let ox = (x * s as f32 - sprite::W / 2.0 * sc).round();
            let oy = (y * s as f32 - sprite::H * sc).round();
            let mut p = Painter::new(c, ox, oy, sc, vx < 0.0);
            p.body = if (age / 150).is_multiple_of(2) && age > 3500 { RED } else { side.color };
            p.kind = Kind::Cat;
            sprite::draw(&mut p, Action::Run, war.now, (0.0, 0.0));
            // pavio aceso
            dot(c, x, y - 11.0, 1.0, 0xff3b2a1a, s);
            dot(c, x + 1.0, y - 12.5, if (age / 90).is_multiple_of(2) { 2.4 } else { 1.4 }, YELLOW, s);
        }
        Weapon::Bird => {
            // passarinho amarelo, batendo asa (mergulhando, de bico para baixo)
            let d = if vx < 0.0 { -1.0 } else { 1.0 };
            ball(c, x, y, 2.0, YELLOW, s);
            if war.shells.iter().any(|k| k.dive) {
                dot(c, x, y + 3.0, 2.0, ORANGE, s);
                dot(c, x - 2.0, y - 3.0, 2.0, 0xffca8a04, s);
                dot(c, x + 2.0, y - 3.0, 2.0, 0xffca8a04, s);
            } else {
                dot(c, x + d * 3.0, y, 2.0, ORANGE, s);
                dot(c, x + d, y - 1.0, 1.0, DARK, s);
                dot(c, x - d, if (age / 90).is_multiple_of(2) { y - 3.0 } else { y + 2.0 }, 3.0, 0xffca8a04, s);
            }
        }
        Weapon::Triple => {
            for (dx, dy) in [(-2.0, 1.0), (2.0, 1.0), (0.0, -2.0)] {
                ball(c, x + dx, y + dy, 1.5, 0xff7c3aed, s);
            }
            dot(c, x, y, 1.4, WHITE, s);
        }
        Weapon::Shard => {
            ball(c, x, y, 1.0, 0xffa78bfa, s);
        }
        Weapon::Dynamite => {
            dot(c, x, y - 2.0, 4.0, RED, s);
            dot(c, x, y - 5.0, 4.0, RED, s);
            dot(c, x, y - 3.5, 1.4, WHITE, s);
            dot(c, x, y - 8.0, 1.2, HINT, s);
            dot(c, x + 1.0, y - 9.5, if (age / 90).is_multiple_of(2) { 2.6 } else { 1.4 }, YELLOW, s);
        }
        Weapon::Bomb => {
            ball(c, x, y, 2.0, 0xff374151, s);
            dot(c, x, y + 3.0, 2.0, RED, s);
            dot(c, x - 2.0, y - 3.5, 1.4, HINT, s);
            dot(c, x + 2.0, y - 3.5, 1.4, HINT, s);
        }
        Weapon::Statue => {
            // um Clawd de concreto
            let sc = s as f32 * 1.7;
            let mut p = Painter::new(c, (x * s as f32 - sprite::W / 2.0 * sc).round(), (y * s as f32 - sprite::H * sc).round(), sc, false);
            p.body = 0xff9aa0ab;
            sprite::draw(&mut p, Action::Idle, 0, (0.0, 0.0));
        }
        Weapon::Shove | Weapon::Strike | Weapon::Teleport | Weapon::Jet | Weapon::Wall | Weapon::Drill | Weapon::Fan | Weapon::Rope | Weapon::Shotgun => {}
        Weapon::Ember => {
            let v = vx.hypot(vy).max(1.0);
            for i in 1..5 {
                let k = i as f32;
                dot(c, x - vx / v * k * 2.2, y - vy / v * k * 2.2, 3.0 - k * 0.5, (0xd0 - i * 0x28) << 24 | (ORANGE & 0xffffff), s);
            }
            ball(c, x, y, 2.0, 0xff7c2d12, s);
            dot(c, x, y, 2.4, if (age / 80).is_multiple_of(2) { YELLOW } else { ORANGE }, s);
        }
        Weapon::Snow => {
            ball(c, x, y - 3.0, 4.0, 0xffb7cbe0, s);
            ball(c, x - 0.5, y - 3.5, 3.0, WHITE, s);
            let a = age as f32 / 90.0;
            dot(c, x + a.cos() * 2.0, y - 3.0 + a.sin() * 2.0, 1.6, 0xff9fb8d4, s);
        }
        Weapon::Rocket => {
            let v = vx.hypot(vy).max(1.0);
            rocket(c, x, y + 10.0, if vy < 0.0 { 1.0 } else { -1.0 }, s);
            if vy < 0.0 {
                for i in 0..6 {
                    let k = i as f32;
                    dot(c, x - vx / v * k * 2.0, y + 8.0 + k * 3.0, 6.0 - k * 0.8, (0xe0 - i * 0x20) << 24 | ((if (age / 60 + i as u64).is_multiple_of(2) { YELLOW } else { ORANGE }) & 0xffffff), s);
                }
            }
        }
        Weapon::Paper => {
            let tilt = (age as f32 / 130.0).sin();
            for i in -6..=6 {
                let k = i as f32;
                dot(c, x + k * 2.0, y + 1.5 + tilt * k * 0.7, 2.4, if i == 6 { HINT } else { WHITE }, s);
            }
        }
    }
}

fn effects(c: &mut Canvas, war: &War, calm: bool, s: i32, text: &mut impl TextRaster) {
    let shown = (c.ox / s - 20)..((c.ox + c.w as i32) / s + 20);
    for e in war.effects.iter().filter(|e| shown.contains(&(e.x as i32))) {
        let age = (war.now - e.at) as f32;
        let k = age / FX_MS as f32;
        match e.fx {
            Fx::Boom { r } => juice::boom(c, (e.x, e.y), r, age, calm, s),
            // as gotas e a nuvem são do `juice`
            Fx::Splash | Fx::Gas { .. } => {}
            Fx::Damage(n) => {
                let y = e.y - 14.0 * k;
                outlined(c, text, &format!("-{n}"), 6 * s, px(e.x, s), px(y - 6.0, s), RED);
            }
            Fx::Block(n) => outlined(c, text, &format!("escudo -{n}"), 5 * s, px(e.x, s), px(e.y - 6.0 - 14.0 * k, s), SHIELD_BLUE),
            Fx::Heal(n) => outlined(c, text, &format!("+{n}"), 6 * s, px(e.x, s), px(e.y - 6.0 - 14.0 * k, s), 0xff4ade80),
            Fx::Got(loot) => {
                let y = e.y - 14.0 * k;
                let line = match loot {
                    Loot::Health => format!("+{HEAL} vida"),
                    Loot::Weapon(w) => format!("+1 {}", w.name()),
                    Loot::Boost(b) => format!("{}!", b.name()),
                };
                outlined(c, text, &line, 5 * s, px(e.x, s), px(y - 8.0, s), YELLOW);
            }
            Fx::Idol => outlined(c, text, "Ídolo de ouro: dano em dobro!", 6 * s, px(e.x, s), px(e.y - 10.0 - 12.0 * k, s), YELLOW),
            Fx::Warp => {
                let a = ((1.0 - k) * 220.0) as u32;
                for i in 0..10 {
                    let n = speck(i, e.at as i32);
                    dot(c, e.x + (n % 15) as f32 - 7.0, e.y - (n / 16 % 12) as f32 - 16.0 * k, 2.0 - k, a << 24 | 0x7dd3fc, s);
                }
            }
            Fx::Gush => {
                // o jato de vapor (ou a mola da ratoeira)
                let a = ((1.0 - k) * 210.0) as u32;
                for i in 0..26 {
                    let n = speck(i, e.at as i32);
                    let up = (n % 64) as f32 * (0.4 + k);
                    dot(c, e.x + ((n / 64 % 11) as f32 - 5.0) * (0.5 + up / 40.0), e.y - up, 3.0 - 1.6 * k, a << 24 | steam(war.map), s);
                }
            }
            Fx::Plane => {
                // aviãozinho de papel
                let (x, y) = (e.x - 190.0 + 380.0 * k, e.y + (k * 9.0).sin() * 2.0);
                for i in 0..9 {
                    let i = i as f32;
                    dot(c, x - i * 1.6, y - i * 0.55, 2.0, WHITE, s);
                    dot(c, x - i * 1.6, y + i * 0.2, 1.6, 0xffcbd5e1, s);
                }
            }
            Fx::Dust => {
                // poeira no pé, espalhando para os lados
                let t = age / 320.0;
                if t < 1.0 {
                    let a = ((1.0 - t) * 200.0) as u32;
                    for d in [-1.0f32, -0.5, 0.5, 1.0] {
                        dot(c, e.x + d * (3.0 + 7.0 * t), e.y - 1.0 - 3.0 * t * (1.3 - d.abs()), 2.4 - 1.4 * t, a << 24 | (mix(theme(war.map).top[0], WHITE, 0.45) & 0xffffff), s);
                    }
                }
            }
            Fx::Trace => {
                // o risco do tiro, da arma até onde acertou
                let t = age / 170.0;
                if t < 1.0 {
                    let a = ((1.0 - t) * 230.0) as u32;
                    let (x, y) = war.acting().muzzle();
                    let n = ((e.x - x).hypot(e.y - y) / 1.5).ceil().max(1.0);
                    for i in 0..=n as i32 {
                        let k = i as f32 / n;
                        dot(c, x + (e.x - x) * k, y + (e.y - y) * k, 1.0, a << 24 | (YELLOW & 0xffffff), s);
                    }
                    ball(c, e.x, e.y, 4.0 * (1.0 - t), a << 24 | 0xffffff, s);
                    dot(c, x, y, 5.0 * (1.0 - t), a << 24 | (ORANGE & 0xffffff), s);
                }
            }
            Fx::Puff => {
                if age < 300.0 {
                    let t = age / 300.0;
                    let a = ((1.0 - t) * 255.0) as u32;
                    for d in [-3.0, 0.0, 3.0] {
                        dot(c, e.x + d * t, e.y + d * (1.0 + t), 3.0 - 2.0 * t, a << 24 | 0xffffff, s);
                    }
                }
            }
        }
    }
}

/// Nome e barrinha de vida em cima da cabeça, e a seta em quem joga.
#[allow(clippy::too_many_arguments)]
fn tag(c: &mut Canvas, war: &War, i: usize, f: &Fighter, color: u32, s: i32, text: &mut impl TextRaster) {
    let (cx, top) = (px(f.x, s), px(f.y - 15.0, s));
    // fora deste pedaço do campo (o texto não pode grudar na borda)
    if cx < c.ox - 8 * s || cx > c.ox + c.w as i32 + 8 * s {
        return;
    }
    let half = 7 * s;
    c.fill(cx - half - 1, top - 1, cx + half + 1, top + 2 * s + 1, DARK);
    let w = 2 * half * f.hp / war.rules.hp();
    c.fill(cx - half, top, cx - half + w, top + 2 * s, color);
    if f.poison > 0 {
        // envenenado: bolhas verdes subindo do lado
        for i in 0..3u64 {
            let k = ((war.now + i * 430) % 1300) as f32 / 1300.0;
            dot(c, f.x + [-6.0, 7.0, 4.0][i as usize] + (k * 8.0).sin(), f.y - 3.0 - 11.0 * k, 2.4 - 1.2 * k, (((1.0 - k * 0.6) * 255.0) as u32) << 24 | 0x84cc16, s);
        }
    }
    if f.shield > 0 {
        // o escudo: outra barrinha, azul, em cima da vida
        let w = 2 * half * f.shield / SHIELD;
        c.fill(cx - half - 1, top - s - 1, cx + half + 1, top, DARK);
        c.fill(cx - half, top - s, cx - half + w, top, SHIELD_BLUE);
    }
    if f.double {
        let bob = if (war.now / 250).is_multiple_of(2) { YELLOW } else { ORANGE };
        outlined(c, text, "2x", (5 * s).max(11), cx + half + 6 * s, top - 2 * s, bob);
    }
    let size = (4 * s).max(11);
    outlined(c, text, &f.name, size, cx, top - size - size / 3 - 1, WHITE);
    if war.king(f.team) == Some(i) {
        // a coroa, do lado da barrinha
        let (x, y) = (cx - half - 8 * s, top - 3 * s);
        c.fill(x - s, y - s, x + 7 * s, y + 6 * s, OUTLINE);
        c.fill(x, y + 3 * s, x + 6 * s, y + 5 * s, YELLOW);
        for k in [0, 5] {
            c.fill(x + k * s, y, x + (k + 1) * s, y + 3 * s, YELLOW);
        }
        c.fill(x + 2 * s, y, x + 4 * s, y + 3 * s, YELLOW);
    }
    let mine = i == war.active && matches!(war.phase, Phase::Turn { .. });
    if mine && (war.now < war.turn_at + 4000) {
        let bob = ((war.now as f32 / 180.0).sin() * 2.0).round() as i32;
        let y = top - size - size / 3 - 9 * s + bob * s;
        for k in 0..4 {
            c.fill(cx - (4 - k) * s, y + k * s, cx + (4 - k) * s, y + (k + 1) * s, YELLOW);
        }
    }
}

fn aim(c: &mut Canvas, war: &War, info: &Info, s: i32) {
    let f = war.acting();
    if war.weapon.targets() {
        // o alvo vai junto com o mouse
        let Some((x, y)) = info.target.filter(|_| f.team == info.me) else { return };
        let good = war.can_aim(x, y);
        let color = if good { YELLOW } else { RED };
        if war.weapon == Weapon::Wall {
            // até onde ela alcança, e como vai ficar
            let (cx, cy) = f.center();
            for i in 0..48 {
                let a = (i as f32 + (war.now as f32 / 400.0).fract()) * std::f32::consts::TAU / 48.0;
                dot(c, cx + a.cos() * BUILD_REACH, cy + a.sin() * BUILD_REACH, 1.2, 0xa0ffffff, s);
            }
            let (hw, hh) = (warmap::WALL_W as f32 / 2.0, warmap::WALL_H as f32 / 2.0);
            c.fill(px(x - hw, s), px(y - hh, s), px(x + hw, s), px(y + hh, s), 0x90000000 | (if good { 0x8b8fa3 } else { 0xef4444 }));
        }
        if war.weapon == Weapon::Undo {
            // até onde alcança, o círculo e o que volta
            let (cx, cy) = f.center();
            for i in 0..56 {
                let a = (i as f32 + (war.now as f32 / 400.0).fract()) * std::f32::consts::TAU / 56.0;
                dot(c, cx + a.cos() * UNDO_REACH, cy + a.sin() * UNDO_REACH, 1.2, 0xa0ffffff, s);
                dot(c, x + a.cos() * UNDO_R, y + a.sin() * UNDO_R, 1.4, color, s);
            }
            let r = UNDO_R as i32;
            for py in y as i32 - r..=y as i32 + r {
                for px in (x as i32 - r..=x as i32 + r).filter(|px| (px + py) % 2 == 0 && war.undoes((x, y), *px, py)) {
                    c.fill(px * s, py * s, (px + 1) * s, (py + 1) * s, 0xb0a7f3d0);
                }
            }
        }
        for (dx, dy, w, h) in [(-9.0, -0.5, 6.0, 1.0), (3.0, -0.5, 6.0, 1.0), (-0.5, -9.0, 1.0, 6.0), (-0.5, 3.0, 1.0, 6.0)] {
            c.fill(px(x + dx, s) - 1, px(y + dy, s) - 1, px(x + dx + w, s) + 1, px(y + dy + h, s) + 1, OUTLINE);
            c.fill(px(x + dx, s), px(y + dy, s), px(x + dx + w, s), px(y + dy + h, s), color);
        }
        // (o pombo também tem por onde sair)
        if war.weapon != Weapon::Pigeon {
            return;
        }
    }
    if matches!(war.weapon, Weapon::Cat | Weapon::Dynamite | Weapon::Jet | Weapon::Umbrella | Weapon::Mine | Weapon::Swap) {
        return;
    }
    let (cx, cy) = f.center();
    let (dx, dy) = f.aim_dir();
    let far = if matches!(war.weapon, Weapon::Shove | Weapon::Drill) { 15.0 } else { 34.0 };
    // a mira do último tiro dele
    let mark = f.mark.filter(|_| war.weapon.charges() && f.team == info.me);
    if let Some(m) = mark.filter(|m| m.dir == f.dir && (m.aim - f.aim).abs() > 1.0) {
        let a = m.aim.to_radians();
        let (x, y) = (cx + a.cos() * m.dir * far, cy - a.sin() * far);
        dot(c, x, y, 4.0, 0x90120b06, s);
        dot(c, x, y, 2.0, 0xc0ffffff, s);
    }
    if war.weapon == Weapon::Rope {
        // onde o gancho vai prender (vermelho: não alcança nada)
        let (x, y, caught) = war.hook();
        let n = ((x - cx).hypot(y - cy) / 7.0) as i32;
        for i in 2..n {
            let k = i as f32 / n as f32;
            dot(c, cx + (x - cx) * k, cy + (y - cy) * k, 1.0, if caught { 0xc0ffffff } else { 0x70ffffff }, s);
        }
        dot(c, x, y, 5.0, OUTLINE, s);
        dot(c, x, y, 3.0, if caught { 0xff4ade80 } else { RED }, s);
    }
    if war.weapon == Weapon::Shotgun {
        // tiro reto: a linha vai longe
        for i in 0..14 {
            let d = far + 8.0 + i as f32 * 8.0;
            dot(c, cx + dx * d, cy + dy * d, 1.0, (0xc0 - i * 12) << 24 | 0xffffff, s);
        }
    }
    let mut d = 12.0;
    while d < far {
        dot(c, cx + dx * d, cy + dy * d, 1.8, OUTLINE, s);
        dot(c, cx + dx * d, cy + dy * d, 1.0, WHITE, s);
        d += 5.0;
    }
    // a cruz da mira
    let (x, y) = (cx + dx * far, cy + dy * far);
    for (w, h, color) in [(8.0, 3.0, OUTLINE), (3.0, 8.0, OUTLINE), (6.0, 1.0, RED), (1.0, 6.0, RED)] {
        c.fill(px(x - w / 2.0, s), px(y - h / 2.0, s), px(x + w / 2.0, s), px(y + h / 2.0, s), color);
    }
    if let Some(power) = war.charge {
        // a força cresce da boca da arma até a mira
        let n = (power * 14.0).ceil() as i32;
        for i in 0..n {
            let k = i as f32 / 14.0;
            let color = if k < 0.4 { YELLOW } else if k < 0.75 { ORANGE } else { RED };
            let d = 8.0 + k * (far - 10.0);
            dot(c, cx + dx * d, cy + dy * d, 2.0 + 3.0 * k, color, s);
        }
        if let Some(m) = mark {
            // um risco na força do último tiro
            let d = 8.0 + m.power * (far - 10.0);
            for side in [-4.0, -3.0, -2.0, 2.0, 3.0, 4.0] {
                dot(c, cx + dx * d - dy * side, cy + dy * d + dx * side, 1.4, WHITE, s);
            }
        }
    }
}

/// Desenho da arma no quadradinho dela, com o meio em (cx, cy).
fn icon(c: &mut Canvas, weapon: Weapon, cx: i32, cy: i32, u: i32) {
    let mut r = |x: i32, y: i32, w: i32, h: i32, color: u32| c.fill(cx + x * u, cy + y * u, cx + (x + w) * u, cy + (y + h) * u, color);
    match weapon {
        Weapon::Bazooka => {
            r(-5, -1, 8, 3, 0xff9ca3af);
            r(3, -2, 2, 5, 0xffd1d5db);
            r(-2, 2, 2, 3, 0xff6b7280);
            r(-6, -1, 1, 3, ORANGE);
        }
        Weapon::Grenade => {
            r(-3, -2, 6, 6, 0xff3f8f49);
            r(-2, -3, 4, 8, 0xff3f8f49);
            r(-1, -5, 2, 2, 0xffcbd5e1);
            r(1, -5, 3, 1, 0xffcbd5e1);
        }
        Weapon::Shove => {
            r(-5, -1, 6, 3, 0xffd97757);
            r(1, -3, 4, 7, 0xffd97757);
            r(5, -1, 1, 1, WHITE);
            r(5, 2, 1, 1, WHITE);
        }
        Weapon::Cat => {
            r(-4, -2, 8, 6, ORANGE);
            r(-4, -4, 2, 2, ORANGE);
            r(2, -4, 2, 2, ORANGE);
            r(-2, 0, 1, 2, DARK);
            r(1, 0, 1, 2, DARK);
            r(0, -5, 1, 2, YELLOW);
        }
        Weapon::Bird => {
            r(-3, -3, 6, 6, YELLOW);
            r(3, -1, 2, 2, ORANGE);
            r(1, -2, 1, 1, DARK);
            r(-4, 0, 4, 2, 0xffca8a04);
        }
        Weapon::Triple | Weapon::Shard => {
            r(-4, 0, 4, 4, 0xff8b5cf6);
            r(1, 0, 4, 4, 0xff8b5cf6);
            r(-2, -4, 4, 4, 0xffa78bfa);
        }
        Weapon::Dynamite => {
            r(-3, -2, 2, 6, RED);
            r(-1, -2, 2, 6, 0xffb91c1c);
            r(1, -2, 2, 6, RED);
            r(-3, 0, 6, 1, WHITE);
            r(0, -4, 1, 2, HINT);
            r(1, -5, 2, 1, YELLOW);
        }
        Weapon::Ember | Weapon::Snow | Weapon::Rocket | Weapon::Paper | Weapon::Train | Weapon::Snake | Weapon::Boulder => {}
        Weapon::Strike | Weapon::Bomb => {
            r(-5, -4, 10, 2, WHITE);
            r(-1, -5, 5, 1, HINT);
            r(-4, 0, 2, 3, RED);
            r(-1, 1, 2, 3, RED);
            r(2, 0, 2, 3, RED);
        }
        Weapon::Teleport => {
            r(-4, -4, 8, 1, 0xff7dd3fc);
            r(-4, 4, 8, 1, 0xff7dd3fc);
            r(-1, -2, 2, 5, 0xffd97757);
            r(-5, -2, 1, 5, 0xff38bdf8);
            r(4, -2, 1, 5, 0xff38bdf8);
        }
        Weapon::Jet => {
            r(-4, -4, 3, 6, 0xff9ca3af);
            r(1, -4, 3, 6, 0xff9ca3af);
            r(-1, -2, 2, 2, RED);
            r(-3, 2, 1, 3, ORANGE);
            r(2, 2, 1, 3, ORANGE);
        }
        Weapon::Statue => {
            r(-3, -4, 6, 5, 0xffb6bcc6);
            r(-2, -3, 1, 2, DARK);
            r(1, -3, 1, 2, DARK);
            r(-5, 2, 10, 2, 0xff7b818c);
        }
        Weapon::Wall => {
            r(-3, -5, 6, 10, 0xff8b8fa3);
            r(-3, -2, 6, 1, 0xff4b5068);
            r(-3, 1, 6, 1, 0xff4b5068);
            r(0, -5, 1, 3, 0xff4b5068);
            r(-1, -1, 1, 2, 0xff4b5068);
            r(1, 2, 1, 3, 0xff4b5068);
        }
        Weapon::Drill => {
            r(-5, -2, 5, 4, YELLOW);
            r(-4, 2, 2, 3, 0xffca8a04);
            r(0, -2, 2, 4, 0xffcbd5e1);
            r(2, -1, 2, 2, 0xff9ca3af);
            r(4, -1, 1, 1, WHITE);
        }
        Weapon::Fan => {
            r(-1, -5, 2, 4, 0xff7dd3fc);
            r(-1, 0, 2, 4, 0xff7dd3fc);
            r(-5, -1, 4, 2, 0xffbae6fd);
            r(1, -1, 4, 2, 0xffbae6fd);
            r(-1, -1, 2, 2, WHITE);
            r(-2, 4, 4, 1, 0xff9ca3af);
        }
        Weapon::Shotgun => {
            r(-1, -2, 6, 1, 0xff9ca3af);
            r(-1, -1, 6, 1, 0xff6b7280);
            r(-3, -2, 2, 3, 0xff8a5a3c);
            r(-5, -1, 2, 3, 0xff8a5a3c);
            r(1, 0, 3, 1, 0xffc68a4e);
            r(-1, 1, 1, 1, 0xffcbd5e1);
        }
        Weapon::Umbrella => {
            r(-2, -5, 4, 1, RED);
            r(-4, -4, 8, 1, RED);
            r(-5, -3, 10, 2, RED);
            r(-2, -4, 4, 3, WHITE);
            r(0, -1, 1, 5, 0xffcbd5e1);
            r(-2, 3, 2, 1, 0xffcbd5e1);
        }
        Weapon::Undo => {
            // a setinha que volta
            r(-2, -4, 5, 2, 0xff4ade80);
            r(3, -3, 2, 5, 0xff4ade80);
            r(-1, 2, 5, 2, 0xff4ade80);
            r(-3, -5, 1, 4, 0xff4ade80);
            r(-4, -4, 1, 2, 0xff4ade80);
            r(-5, -3, 1, 1, 0xff4ade80);
        }
        Weapon::Sticky => {
            r(-3, -2, 6, 6, 0xfff472b6);
            r(-2, -3, 4, 8, 0xfff472b6);
            r(-4, 3, 3, 2, 0xffdb2777);
            r(2, 2, 3, 2, 0xffdb2777);
            r(-1, -1, 1, 1, WHITE);
            r(0, -5, 2, 2, YELLOW);
        }
        Weapon::Mole => {
            r(-4, -3, 7, 6, 0xff7a5540);
            r(-3, -4, 5, 1, 0xff7a5540);
            r(3, -1, 2, 2, 0xfff9a8d4);
            r(1, -2, 1, 1, DARK);
            r(-3, 3, 2, 2, 0xfff9a8d4);
            r(1, 3, 2, 2, 0xfff9a8d4);
        }
        Weapon::Mine => {
            r(-5, 1, 10, 3, 0xff64748b);
            r(-4, 0, 8, 1, 0xff94a3b8);
            r(-1, -2, 2, 2, RED);
            r(-4, -4, 1, 2, YELLOW);
            r(3, -4, 1, 2, YELLOW);
        }
        Weapon::Stink => {
            r(-4, 0, 8, 4, 0xff84a332);
            r(-3, -1, 5, 1, 0xff84a332);
            r(-2, 1, 1, 1, 0xff3f5a10);
            r(1, 2, 1, 1, 0xff3f5a10);
            r(-2, -4, 1, 2, 0xffa3e635);
            r(-1, -5, 1, 1, 0xffa3e635);
            r(2, -4, 1, 2, 0xffa3e635);
            r(3, -5, 1, 1, 0xffa3e635);
        }
        Weapon::Pigeon => {
            r(-4, -1, 6, 4, 0xff94a3b8);
            r(1, -4, 3, 4, 0xff64748b);
            r(4, -3, 1, 1, ORANGE);
            r(2, -3, 1, 1, RED);
            r(-5, -3, 4, 2, 0xffcbd5e1);
            r(2, 2, 3, 2, WHITE);
        }
        Weapon::Cooker => {
            r(-3, -2, 6, 6, 0xff94a3b8);
            r(-3, -2, 1, 6, 0xffe2e8f0);
            r(-4, -3, 8, 1, 0xff475569);
            r(-5, 0, 2, 1, HINT);
            r(3, 0, 2, 1, HINT);
            r(-1, -5, 2, 2, RED);
        }
        Weapon::Swap => {
            // dois Clawds e a setinha de um para o outro
            r(-5, 0, 4, 4, 0xffd97757);
            r(1, 0, 4, 4, 0xffd97757);
            r(-4, 1, 1, 1, DARK);
            r(3, 1, 1, 1, DARK);
            r(-3, -3, 6, 1, YELLOW);
            r(2, -5, 1, 5, YELLOW);
            r(3, -4, 1, 3, YELLOW);
        }
        Weapon::Rope => {
            r(-4, 0, 6, 1, 0xffd6a868);
            r(-4, 4, 6, 1, 0xffd6a868);
            r(-5, 1, 1, 3, 0xffd6a868);
            r(2, 1, 1, 3, 0xffd6a868);
            r(1, -2, 1, 2, 0xffd6a868);
            r(2, -4, 1, 2, 0xffd6a868);
            r(2, -5, 3, 1, 0xffcbd5e1);
            r(4, -4, 1, 2, 0xffcbd5e1);
        }
    }
}

/// Cadeado: ainda não dá para usar.
fn lock(c: &mut Canvas, cx: i32, cy: i32, u: i32) {
    c.fill(cx - 2 * u, cy - 3 * u, cx + 2 * u, cy, HINT);
    c.fill(cx - u, cy - 2 * u, cx + u, cy, DARK);
    c.fill(cx - 3 * u, cy, cx + 3 * u, cy + 4 * u, YELLOW);
    c.fill(cx - u / 2, cy + u, cx + (u / 2).max(1), cy + 3 * u, DARK);
}

/// Segundos que faltam na vez.
fn clock(war: &War) -> Option<u64> {
    if let Phase::Turn { until } = war.phase { Some(until.saturating_sub(war.now).div_ceil(1000)) } else { None }
}

/// Já atirou: quantos segundos ainda dá para fugir.
fn escape(war: &War) -> Option<u64> {
    let left = war.retreat.saturating_sub(war.now);
    (war.phase == Phase::Flying && left > 0).then(|| left.div_ceil(1000))
}

/// Barra de cima: os times, o relógio, recolher e fechar. Por ela se arrasta a janela.
fn top_bar(c: &mut Canvas, war: &War, info: &Info, cam: &Cam, text: &mut impl TextRaster) {
    let (s, w) = (cam.s, c.w as i32);
    let h = cam.top();
    let small = (4 * s).max(11);
    c.fill(0, 0, w, h, PANEL);
    c.fill(0, h - 1, w, h, PANEL_EDGE);
    let end = w - 38 * s;
    let mid = end / 2;
    let bar = mid - 14 * s;
    for (team, side) in info.sides.iter().enumerate() {
        let left = team == 0;
        let (x0, x1) = if left { (4 * s, 4 * s + bar) } else { (mid + 10 * s, mid + 10 * s + bar) };
        let name = text.mask(&side.name, small, bar);
        c.blit_mask(if left { x0 } else { x1 - name.w as i32 }, s / 2, &name, if war.acting().team == team { WHITE } else { HINT });
        let y = h - 4 * s;
        c.fill(x0, y, x1, y + 2 * s, DARK);
        let full = bar * war.team_hp(team) / (war.rules.hp() * war.rules.team() as i32);
        let (a, b) = if left { (x1 - full, x1) } else { (x0, x0 + full) };
        c.fill(a, y, b, y + 2 * s, side.color);
    }
    let (line, color) = match (clock(war), escape(war)) {
        (Some(n), _) => (n.to_string(), if n <= 5 { RED } else { YELLOW }),
        (None, Some(n)) => (n.to_string(), SKY),
        _ => ("·".to_string(), HINT),
    };
    let m = text.mask(&line, 7 * s, 40 * s);
    c.blit_mask(mid + 3 * s - m.w as i32 / 2, (h - m.h as i32) / 2, &m, color);
    // o alto-falante, com uma ondinha para cada volume (mudo: um risco)
    let (vx, vy) = (w - 34 * s, h / 2);
    let tone = if info.volume == 0 { 0xff7a7396 } else { HINT };
    c.fill(vx, vy - s, vx + 2 * s, vy + s, tone);
    for k in 0..3 {
        c.fill(vx + (1 + k) * s, vy - (1 + k) * s, vx + (2 + k) * s, vy + (1 + k) * s, tone);
    }
    for k in 0..info.volume as i32 {
        let x = vx + (5 + 3 * k / 2) * s;
        c.fill(x, vy - (1 + k) * s, x + (s / 2).max(1), vy + (1 + k) * s, tone);
    }
    if info.volume == 0 {
        for k in -2..2 {
            c.fill(vx + (7 + k) * s, vy + k * s, vx + (8 + k) * s, vy + (k + 1) * s, RED);
        }
    }
    // recolher e fechar
    let (fx, xx, y) = (w - 18 * s, w - 6 * s, h / 2);
    c.fill(fx - 2 * s, y + s, fx + 2 * s, y + 2 * s, HINT);
    for i in -4..=4 {
        let d = i * s / 2;
        let half = (s / 2).max(1);
        c.fill(xx + d - half, y + d - half, xx + d + half, y + d + half, HINT);
        c.fill(xx + d - half, y - d - half, xx + d + half, y - d + half, HINT);
    }
}

/// Barra de baixo: as armas de quem joga e o vento.
fn weapons(c: &mut Canvas, war: &War, cam: &Cam, text: &mut impl TextRaster) {
    let (s, w, h) = (cam.s, c.w as i32, c.h as i32);
    let team = war.acting().team;
    c.fill(0, h - LOW_BAR * s, w, h, PANEL);
    c.fill(0, h - LOW_BAR * s, w, h - LOW_BAR * s + 1, PANEL_EDGE);
    let slot = (SLOT_WIDE - 1) * s;
    let tiny = (3 * s).max(9);
    for (i, k) in WEAPONS.iter().enumerate() {
        let (x, y) = cam.slot(i);
        let gone = !war.has(team, *k);
        if *k == war.weapon && !gone {
            c.fill(x - 1, y - 1, x + slot + 1, y + slot + 1, YELLOW);
        }
        c.fill(x, y, x + slot, y + slot, SLOT);
        icon(c, *k, x + slot / 2, y + slot / 2 + s / 2, (s * 4 / 5).max(1));
        if gone {
            c.fill(x, y, x + slot, y + slot, 0xc00e0b18);
            if war.locked(*k) && war.ammo[team][i] > 0 {
                lock(c, x + slot / 2, y + slot / 2, (s * 2 / 3).max(1));
            }
            continue;
        }
        let n = text.mask(KEYS[i], tiny, slot);
        c.blit_mask(x + 1, y - s / 2, &n, HINT);
        let left = war.ammo[team][i];
        if left != ENDLESS {
            let n = text.mask(&format!("x{left}"), tiny, slot);
            c.blit_mask(x + slot - n.w as i32 - 1, y + slot - n.h as i32 + s / 2, &n, YELLOW);
        } else if k.timed() {
            let n = text.mask(&format!("{}s", war.fuse), tiny, slot);
            c.blit_mask(x + slot - n.w as i32 - 1, y + slot - n.h as i32 + s / 2, &n, if *k == war.weapon { YELLOW } else { HINT });
        }
    }
    // o nome da arma em cima, o vento embaixo
    let (top, y) = (h - 18 * s, h - 7 * s);
    let reach = 16 * s;
    let wx = w - reach - 4 * s;
    let from = cam.slot(SLOT_COLS - 1).0 + (SLOT_WIDE + 2) * s;
    let label = text.mask("Vento", tiny.max(10), 40 * s);
    let wind_x = wx - reach - label.w as i32 - 2 * s;
    let small = (4 * s).max(11);
    let label_of = match war.weapon {
        w if w.timed() => format!("{} · {} s", w.name(), war.fuse),
        Weapon::Shotgun if war.half_done() => "Espingarda · falta 1".to_string(),
        w => w.name().to_string(),
    };
    let name = text.mask(&label_of, small, (w - from - 3 * s).max(1));
    c.blit_mask(from, top - name.h as i32 / 2, &name, WHITE);
    if from < wind_x {
        c.blit_mask(wind_x, y - label.h as i32 / 2, &label, HINT);
    }
    let gust = if !war.world.windy() { 0 } else { (war.wind * reach as f32) as i32 };
    c.fill(wx - reach, y - 2 * s, wx + reach, y + 2 * s, DARK);
    c.fill(wx.min(wx + gust), y - 2 * s, wx.max(wx + gust), y + 2 * s, if war.wind.abs() > 0.66 { ORANGE } else { SKY });
    c.fill(wx - s / 2, y - 3 * s, wx + (s / 2).max(1), y + 3 * s, WHITE);
}

/// A notícia da última jogada, no alto (sem passar por baixo do minimapa).
fn feed(c: &mut Canvas, war: &War, cam: &Cam, text: &mut impl TextRaster) {
    let Some(n) = war.news.filter(|n| war.now < n.at + FEED_MS) else { return };
    let s = cam.s;
    let room = cam.mini().0 - 6 * s;
    let m = text.mask(&n.feed(war), (4 * s).max(11), room - 6 * s);
    let (w, h) = (m.w as i32 + 6 * s, m.h as i32 + 3 * s);
    // (com chefe, embaixo da vida dele)
    let (x, y) = (3 * s, cam.top() + if war.boss.is_some() { 23 } else { 3 } * s);
    c.fill(x, y, x + w, y + h, 0xd01b1730);
    c.blit_mask(x + 3 * s, y + (h - m.h as i32) / 2, &m, YELLOW);
}

/// Menu de armas: todas de uma vez, com o nome e como usar a que está embaixo do mouse.
fn menu(c: &mut Canvas, war: &War, info: &Info, cam: &Cam, text: &mut impl TextRaster) {
    let s = cam.s;
    let (x, y, w, h) = cam.menu();
    let team = info.me;
    c.fill(0, cam.top(), c.w as i32, c.h as i32 - LOW_BAR * s, 0x90000000);
    c.rounded(x, y, x + w, y + h, 3 * s, PANEL, PANEL_EDGE);
    let over = info.mouse.and_then(|(mx, my)| cam.menu_hit(mx, my));
    let tiny = (3 * s).max(9);
    let (cw, ch) = (MENU_CELL.0 * s - s, MENU_CELL.1 * s - s);
    for (i, k) in WEAPONS.into_iter().enumerate() {
        let (x, y) = cam.menu_cell(i);
        let gone = !war.has(team, k);
        if over == Some(k) || (over.is_none() && k == war.weapon && war.acting().team == team) {
            c.fill(x - 1, y - 1, x + cw + 1, y + ch + 1, if gone { PANEL_EDGE } else { YELLOW });
        }
        c.fill(x, y, x + cw, y + ch, SLOT);
        icon(c, k, x + cw / 2, y + ch / 2, s);
        if gone {
            c.fill(x, y, x + cw, y + ch, 0xc00e0b18);
        }
        if war.locked(k) && war.ammo[team][i] > 0 {
            lock(c, x + cw / 2, y + ch / 2, s);
        }
        let n = text.mask(KEYS[i], tiny, cw);
        c.blit_mask(x + s, y, &n, HINT);
        let left = war.ammo[team][i];
        if left != ENDLESS {
            let n = text.mask(&format!("x{left}"), tiny, cw);
            c.blit_mask(x + cw - n.w as i32 - s, y + ch - n.h as i32, &n, if left > 0 { YELLOW } else { HINT });
        }
    }
    let k = over.unwrap_or(war.weapon);
    let (tx, ty) = (x + MENU_PAD * s, y + h - (MENU_FOOT + 1) * s);
    let small = (4 * s).max(11);
    let name = text.mask(k.name(), small, w - 2 * MENU_PAD * s);
    c.blit_mask(tx, ty, &name, WHITE);
    let about = if war.ammo[team][k.code() as usize] == 0 && k.crate_only() {
        "só vem nas caixas de paraquedas"
    } else if war.locked(k) {
        "só a partir da segunda rodada"
    } else {
        k.about()
    };
    let about = text.mask(about, (7 * s / 2).max(10), w - 2 * MENU_PAD * s);
    c.blit_mask(tx, ty + 8 * s, &about, HINT);
}

/// Pergunta antes de sair ou de passar a vez.
fn ask(c: &mut Canvas, cam: &Cam, what: &str, how: &str, text: &mut impl TextRaster) {
    let (s, w) = (cam.s, c.w as i32);
    let room = w - 24 * s;
    let (a, b) = (text.mask(what, (6 * s).max(13), room), text.mask(how, (4 * s).max(11), room));
    let (bw, bh) = ((a.w.max(b.w) as i32 + 14 * s).min(w), (a.h + b.h) as i32 + 11 * s);
    let (x, y) = ((w - bw) / 2, cam.top() + (cam.vh * s - bh) / 2);
    c.fill(0, cam.top(), w, c.h as i32 - LOW_BAR * s, 0x90000000);
    c.rounded(x, y, x + bw, y + bh, 3 * s, PANEL, YELLOW);
    c.blit_mask((w - a.w as i32) / 2, y + 4 * s, &a, WHITE);
    c.blit_mask((w - b.w as i32) / 2, y + 7 * s + a.h as i32, &b, HINT);
}

/// O cantinho que mostra que a janela estica.
fn grip(c: &mut Canvas, s: i32) {
    let (w, h, d) = (c.w as i32, c.h as i32, (s / 2).max(1));
    for (i, j) in [(1, 1), (2, 1), (1, 2), (3, 1), (2, 2), (1, 3)] {
        c.fill(w - 2 * i * d - d, h - 2 * j * d - d, w - 2 * i * d, h - 2 * j * d, HINT);
    }
}

/// Os avisos grandes no meio.
fn banner(c: &mut Canvas, war: &War, info: &Info, cam: &Cam, text: &mut impl TextRaster) {
    let s = cam.s;
    let cx = c.w as i32 / 2;
    let small = (5 * s).max(12);
    let big = 10 * s;
    let y = cam.top() + if war.boss.is_some() { 36 } else { 26 } * s;
    if let Phase::Over { winner, .. } = war.phase {
        let (line, color) = match winner {
            Some(_) if war.boss.is_some() => ("Vocês derrubaram o chefe!".to_string(), YELLOW),
            None if war.boss.is_some() => ("O chefe venceu…".to_string(), RED),
            Some(w) => (format!("{} venceu!", info.sides[w].name), info.sides[w].color),
            None => ("Ninguém sobrou! Empate!".to_string(), WHITE),
        };
        outlined(c, text, &line, big, cx, y, color);
    } else if let Some(line) = info.notice {
        outlined(c, text, line, big, cx, y, YELLOW);
    } else if !info.focused && info.online {
        outlined(c, text, "Clique aqui para jogar", small, cx, y, YELLOW);
    } else if !info.focused {
        outlined(c, text, "Pausado", big, cx, y, YELLOW);
        outlined(c, text, "clique para continuar", small, cx, y + big * 3 / 2, WHITE);
    } else if war.boulder().is_some_and(|b| b.age < 2600) {
        // alguém acabou de pegar o ídolo
        outlined(c, text, "O templo acordou!", big, cx, y, if war.now / 180 % 2 == 0 { RED } else { ORANGE });
        outlined(c, text, "corra da pedra!", small, cx, y + big * 3 / 2, WHITE);
    } else if let Some((act, _)) = war.foe().and_then(|b| b.act).filter(|a| a.1 < 1500) {
        let line = if act == Act::Fall { "Caiu!".to_string() } else { format!("{}!", act.name()) };
        outlined(c, text, &line, big, cx, y, if (war.now / 180).is_multiple_of(2) { RED } else { ORANGE });
    } else if matches!(war.phase, Phase::Turn { .. }) && war.now < war.turn_at + BANNER_MS {
        let f = war.acting();
        let line = if f.team == info.me { format!("Sua vez, {}!", f.name) } else { format!("Vez de {}!", f.name) };
        outlined(c, text, &line, big, cx, y, info.sides[f.team].color);
        if war.tide() {
            outlined(c, text, war.map.tide_line(), small, cx, y + big * 3 / 2, SKY);
        } else if let Some(b) = war.foe() {
            // no começo, onde dói; depois, o que vem aí
            let line = if war.turn == 1 { b.kind.tip() } else { b.plan.warning() };
            outlined(c, text, line, small, cx, y + big * 3 / 2, if war.turn == 1 { WHITE } else { ORANGE });
        } else if let Some(line) = war.warning() {
            outlined(c, text, line, small, cx, y + big * 3 / 2, ORANGE);
        } else if war.turn <= 2 {
            let twist = war.rules.twist();
            let tip = if war.turn == 1 && twist != Twist::None { twist.about() } else { war.map.tip() };
            outlined(c, text, tip, small, cx, y + big * 3 / 2, WHITE);
        } else if war.tide_mark().is_some() {
            outlined(c, text, "suba! a linha mostra até onde vai alagar", small, cx, y + big * 3 / 2, ORANGE);
        }
    } else if escape(war).is_some() && war.acting().team == info.me {
        outlined(c, text, "corra!", small, cx, y, SKY);
    } else if war.weapon.targets() && war.acting().team == info.me && matches!(war.phase, Phase::Turn { .. }) {
        outlined(c, text, if matches!(war.weapon, Weapon::Wall | Weapon::Undo) { "clique perto do seu Clawd" } else { "clique no mapa" }, small, cx, c.h as i32 - (LOW_BAR + 10) * s, HINT);
    } else if war.weapon == Weapon::Swap && war.acting().team == info.me && matches!(war.phase, Phase::Turn { .. }) {
        outlined(c, text, "Espaço troca de Clawd", small, cx, c.h as i32 - (LOW_BAR + 10) * s, HINT);
    }
}

/// Recolhida: uma tirinha com de quem é a vez e o tempo.
pub fn pill(c: &mut Canvas, war: &War, info: &Info, s: i32, text: &mut impl TextRaster) {
    let line = match war.phase {
        Phase::Over { .. } => "A guerra acabou".to_string(),
        _ if war.acting().team == info.me => match clock(war) {
            Some(n) if info.online => format!("Sua vez · {n}s"),
            _ => "Sua vez · pausado".to_string(),
        },
        _ if info.online => format!("Vez de {}", info.sides[1 - info.me].name),
        _ => "Pausado".to_string(),
    };
    let m = text.mask(&line, (5 * s).max(12), 160 * s);
    let (w, h) = (m.w as i32 + 16 * s, 12 * s);
    c.resize(w as usize, h as usize);
    c.rounded(0, 0, w, h, 3 * s, PANEL, PANEL_EDGE);
    let mine = war.acting().team == info.me;
    c.fill(4 * s, h / 2 - 2 * s, 8 * s, h / 2 + 2 * s, if mine { YELLOW } else { info.sides[war.acting().team].color });
    c.blit_mask(11 * s, (h - m.h as i32) / 2, &m, WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::Mask;
    use crate::war::{Bot, Level};
    use crate::warmap::PLACES as MAPS;

    struct Blocks;
    impl TextRaster for Blocks {
        fn mask(&mut self, t: &str, px: i32, max_w: i32) -> Mask {
            let w = (t.chars().count() as i32 * px / 2).clamp(1, max_w.max(1)) as usize;
            Mask { w, h: px as usize, alpha: vec![255; w * px as usize] }
        }
    }

    const LAND: (i32, i32) = (warmap::W, warmap::H);

    fn sides() -> [Side; 2] {
        let side = |name: &str, color, kind| Side { name: name.into(), color, kind, skin: Skin::None };
        [side("Você", sprite::ORANGE, Kind::Clawd), side("Computador", sprite::PALETTE[0], Kind::Cat)]
    }

    fn info(sides: &[Side; 2]) -> Info<'_> {
        Info { sides, me: 0, online: false, notice: None, focused: true, target: Some((300.0, 100.0)), calm: false, volume: 2, menu: false, mouse: None, ask: None, replay: None, card: None }
    }

    /// Um jogo inteiro desenhado em cada mapa, do começo ao resultado; a câmera nunca sai do mapa.
    #[test]
    fn draws_a_whole_war_in_every_map() {
        for (n, map) in MAPS.into_iter().enumerate() {
            let mut war = War::new(map, 5);
            let mut cam = Cam::new(map.size(), n % 3, 1);
            let mut field = Field::new(&war, &cam);
            let mut bot = Bot::new(Level::Normal, 5);
            let (mut c, mut small) = (Canvas::new(1, 1), Canvas::new(1, 1));
            let sides = sides();
            for i in 0..90_000 {
                let input = bot.input(&war);
                war.step(input);
                if i % 240 == 0 {
                    let info = Info { online: i % 480 > 0, focused: i % 720 > 0, menu: i % 960 == 0, mouse: Some((60, 60)), ask: (i % 1200 == 0).then_some(("Sair da guerra?", "Esc de novo sai")), ..info(&sides) };
                    cam.follow(&war, 32.0);
                    field.repaint(&war);
                    war.dirty.clear();
                    field.draw(&mut c, &war, &info, &cam, &mut Blocks);
                    pill(&mut small, &war, &info, 1, &mut Blocks);
                    assert_eq!((c.w as i32, c.h as i32), cam.size());
                    // janela de verdade: nada transparente
                    assert!(c.px.iter().all(|p| p >> 24 == 255));
                }
                if war.finished().is_some() {
                    break;
                }
            }
            assert!(war.finished().is_some(), "{map:?}");
        }
    }

    /// Quantos quadros saem em um segundo com o relógio batendo a cada `tick` ms.
    fn frames(tick: f64, step: u64, cost: u64) -> usize {
        let (mut last, mut n) = (0, 0);
        for i in 0..(1000.0 / tick) as u64 {
            if let Some(at) = frame_due(5000 + (i as f64 * tick) as u64, last, step, cost) {
                (last, n) = (at, n + 1);
            }
        }
        n
    }

    #[test]
    fn sixty_frames_when_moving_thirty_when_calm() {
        // relógio comum do Windows, e o de um PC com outro programa pedindo mais precisão
        for tick in [15.625, 15.0, 16.0] {
            assert!((60..=67).contains(&frames(tick, FAST_MS, 3)), "{tick}: {}", frames(tick, FAST_MS, 3));
            assert!((29..=34).contains(&frames(tick, CALM_MS, 3)), "{tick}: {}", frames(tick, CALM_MS, 3));
        }
        // desenhar demora: cai sozinho, até um limite
        assert!((23..=26).contains(&frames(15.625, FAST_MS, 20)));
        assert!((9..=11).contains(&frames(15.625, FAST_MS, 500)));
        // travou um pouco: não sai correndo atrás
        assert_eq!(frame_due(9000, 5000, FAST_MS, 0), Some(9000));
        assert_eq!(frame_due(9000, 0, CALM_MS, 0), Some(9000));
        assert_eq!(frame_due(9010, 9000, FAST_MS, 0), None);
    }

    #[test]
    fn the_camera_takes_the_same_time_at_any_frame_rate() {
        let war = War::new(Map::Isles, 2);
        let run = |ms: f32| {
            let mut cam = Cam::new(LAND, 0, 2);
            cam.look(0.0, 0.0);
            (0..(320.0 / ms) as usize).for_each(|_| assert!(cam.follow(&war, ms)));
            (cam.x, cam.y)
        };
        let (slow, fast) = (run(32.0), run(16.0));
        assert!((slow.0 - fast.0).abs() < 0.5 && (slow.1 - fast.1).abs() < 0.5, "{slow:?} {fast:?}");
        let mut cam = Cam::new(LAND, 0, 2);
        assert!((0..2000).any(|_| !cam.follow(&war, 16.0)), "uma hora ela para");
    }

    #[test]
    fn smoke_does_not_depend_on_the_frame_rate() {
        let shot = |every: usize| {
            let mut war = War::new(Map::Isles, 2);
            let cam = Cam::new(LAND, 0, 1);
            let mut field = Field::new(&war, &cam);
            let mut c = Canvas::new(1, 1);
            let sides = sides();
            for _ in 0..120 {
                war.step(crate::war::Input::default());
            }
            assert!(!field.lively(&war), "todo mundo parado");
            let me = war.active;
            war.fighters[me].aim = 80.0;
            let fire = crate::war::Input { fire: true, ..Default::default() };
            (0..40).for_each(|_| war.step(fire));
            war.step(Default::default());
            assert_eq!(war.phase, Phase::Flying);
            assert!(field.lively(&war));
            for i in 0..24 {
                war.step(Default::default());
                if i % every == every - 1 {
                    field.draw(&mut c, &war, &info(&sides), &cam, &mut Blocks);
                }
            }
            field.juice.count()
        };
        let (slow, fast) = (shot(2), shot(1));
        assert!(slow > 5 && slow.abs_diff(fast) <= 1, "{slow} {fast}");
    }

    #[test]
    fn the_camera_follows_the_shot_and_your_drag_wins_on_the_turn() {
        let mut war = War::new(Map::Isles, 2);
        let mut cam = Cam::new(LAND, 0, 2);
        for _ in 0..80 {
            cam.follow(&war, 32.0);
        }
        let f = war.acting().clone();
        let mid = |cam: &Cam| cam.world(cam.vw, cam.top() + cam.vh);
        assert!((mid(&cam).0 - f.x).abs() < 120.0);
        cam.look(0.0, 0.0);
        cam.pan(1.0, 1.0);
        let at = cam.world(0, 0);
        cam.follow(&war, 32.0);
        assert_eq!(cam.world(0, 0), at, "você está olhando outro canto");
        war.phase = Phase::Flying;
        cam.follow(&war, 32.0);
        assert!(!cam.free);
    }

    #[test]
    fn clicks_land_on_the_right_thing() {
        for size in 0..SIZES.len() {
            let cam = Cam::new(LAND, size, 2);
            let (w, h) = cam.size();
            assert_eq!(cam.hit(20, 5), Spot::Bar);
            assert_eq!((cam.hit(w - 6, 8), cam.hit(w - 36, 8), cam.hit(w - 60, 8)), (Spot::Close, Spot::Fold, Spot::Volume));
            for (i, k) in WEAPONS.into_iter().enumerate() {
                let (x, y) = cam.slot(i);
                assert_eq!(cam.hit(x + 8, y + 8), Spot::Weapon(k));
                assert!(x + 22 < w - 40, "sobra lugar para o vento");
            }
            let (mx, my, mw, mh) = cam.mini();
            assert!(matches!(cam.hit(mx + mw / 2, my + mh / 2), Spot::Mini(x, _) if (x - 480.0).abs() < 10.0));
            assert!(matches!(cam.hit(10, h / 2), Spot::Field(..)));
        }
    }

    #[test]
    fn the_window_stretches_and_never_leaves_the_map() {
        for (land, w, h) in [LAND, (1600, 520)].into_iter().flat_map(|land| [(10, 10), (700, 500), (1501, 733), (9000, 9000)].map(|(w, h)| (land, w, h))) {
            let mut cam = Cam::new(land, 1, 2);
            cam.resize(w, h);
            let (gw, gh) = cam.size();
            // no pedido, a menos de um pixel do sprite, ou no limite
            assert!((0..2).contains(&(w - gw)) || cam.vw == VIEW_MIN.0 || cam.vw == cam.most().0);
            assert!((0..2).contains(&(h - gh)) || cam.vh == VIEW_MIN.1 || cam.vh == cam.most().1);
            for (x, y) in [(-1e4, -1e4), (1e4, 1e4)] {
                cam.look(x, y);
                let ((x0, y0), (x1, y1)) = (cam.world(0, cam.top()), cam.world(gw, cam.top() + cam.vh * cam.s));
                assert!(x0 >= 0.0 && x1 <= land.0 as f32 && y0 >= -SKY_ROOM as f32 && y1 <= land.1 as f32);
            }
        }
    }

    #[test]
    fn every_edge_and_corner_can_be_grabbed() {
        for s in 1..=8 {
            let cam = Cam::fit(LAND, s, 300 * s, 180 * s);
            let (w, h) = cam.size();
            for (x, dx) in [(0, -1), (w / 2, 0), (w - 1, 1)] {
                for (y, dy) in [(0, -1), (h / 2, 0), (h - 1, 1)] {
                    let want = if (dx, dy) == (0, 0) { None } else { Some(Spot::Edge(dx, dy)) };
                    assert_eq!(Some(cam.hit(x, y)).filter(|k| matches!(k, Spot::Edge(..))), want, "{s} {x} {y}");
                }
            }
        }
    }

    #[test]
    fn zoom_keeps_the_window_and_the_point_under_the_mouse() {
        let want = (1200, 800);
        let mut cam = Cam::fit(LAND, 2, want.0, want.1);
        cam.look(480.0, 200.0);
        let mouse = (500, 300);
        let before = cam.world(mouse.0, mouse.1);
        assert!(cam.zoom(true, want, mouse));
        let after = cam.world(mouse.0, mouse.1);
        assert!((before.0 - after.0).abs() < 1.5 && (before.1 - after.1).abs() < 1.5, "{before:?} {after:?}");
        assert!((want.0 - cam.size().0) < 3 && (want.1 - cam.size().1) < 3);
        while cam.zoom(true, want, mouse) {}
        assert!(cam.vw >= VIEW_MIN.0 && cam.vh >= VIEW_MIN.1 && cam.s > 3);
        while cam.zoom(false, want, mouse) {}
        assert_eq!(cam.s, 2);
        // monitores comuns: enche a largura sem passar do mapa
        for (w, h) in [(1366, 728), (1920, 1040), (2560, 1400), (3840, 2100)] {
            let full = Cam::new(LAND, 1, 2).fill(w, h);
            assert!(w - full.size().0 < full.s && full.size().1 <= h, "{w}: {:?}", full.size());
        }
    }

    /// Esticada, com zoom, no meio de um mortal: tudo pintado, e o minimapa no tamanho certo.
    #[test]
    fn draws_in_any_size() {
        let mut war = War::new(Map::Isles, 5);
        for _ in 0..120 {
            war.step(crate::war::Input::default());
        }
        let sides = sides();
        let (mut cam, mut c) = (Cam::new(LAND, 0, 2), Canvas::new(1, 1));
        let mut field = Field::new(&war, &cam);
        for i in 0..120u64 {
            war.step(crate::war::Input { jump: matches!(i, 0 | 6), ..Default::default() });
            cam = if i % 2 == 0 { Cam::fit(LAND, 2 + i as i32 % 3, 500 + 17 * i as i32, 300 + 11 * i as i32) } else { cam };
            field.rescale(&war, &cam);
            cam.follow(&war, 32.0);
            field.draw(&mut c, &war, &info(&sides), &cam, &mut Blocks);
            assert_eq!((c.w as i32, c.h as i32), cam.size());
            assert!(c.px.iter().all(|p| p >> 24 == 255));
        }
        assert!(war.acting().grounded);
    }

    /// Quanto leva cada quadro, janela por janela: com a maré alta, que é o pior caso.
    #[test]
    #[ignore = "medida: CARGO_PROFILE_TEST_OPT_LEVEL=s cargo test how_long -- --ignored --nocapture"]
    fn how_long_a_frame_takes() {
        let sides = sides();
        for (name, s, w, h) in [("M", 2, 620, 414), ("G", 2, 860, 546), ("Full HD", 2, 1920, 1080), ("4K", 4, 3840, 2160)] {
            let mut line = format!("{name:<8}");
            for map in [Map::Isles, Map::Snow, Map::Office, Map::Volcano, Map::Desktop] {
                let mut war = War::new(map, 5);
                war.world.sea -= 90.0;
                war.sea_goal = war.world.sea;
                let mut cam = Cam::fit(map.size(), s, w, h);
                let mut field = Field::new(&war, &cam);
                let mut c = Canvas::new(1, 1);
                let mut times: Vec<f32> = (0..40)
                    .map(|i| {
                        war.now += 30;
                        cam.look(480.0 + i as f32, 300.0);
                        let t = std::time::Instant::now();
                        field.draw(&mut c, &war, &info(&sides), &cam, &mut Blocks);
                        t.elapsed().as_secs_f32() * 1000.0
                    })
                    .collect();
                times.sort_by(f32::total_cmp);
                line += &format!(" {map:?} {:.1}/{:.1} ms", times[20], times[38]);
            }
            println!("{line}");
        }
    }

    #[test]
    fn the_weapon_menu_fits_and_every_weapon_is_clickable() {
        for size in 0..SIZES.len() {
            for s in 1..4 {
                let cam = Cam::new(LAND, size, s);
                let (x, y, w, h) = cam.menu();
                assert!(x >= 0 && y >= cam.top() && x + w <= cam.size().0 && y + h <= cam.size().1 - LOW_BAR * s, "{size} {s}");
                for (i, k) in WEAPONS.into_iter().enumerate() {
                    let (x, y) = cam.menu_cell(i);
                    assert_eq!(cam.menu_hit(x + 3, y + 3), Some(k));
                }
                assert_eq!(cam.menu_hit(1, y), None);
            }
        }
    }

    /// A explosão ilumina, treme e queima; com os efeitos reduzidos, não treme nem dá clarão.
    #[test]
    fn a_blast_shakes_and_burns_unless_effects_are_reduced() {
        let sides = sides();
        let run = |calm: bool| {
            let mut war = War::new(Map::Isles, 5);
            let cam = Cam::new(LAND, 1, 1);
            let mut field = Field::new(&war, &cam);
            let mut c = Canvas::new(1, 1);
            let info = Info { calm, ..info(&sides) };
            field.draw(&mut c, &war, &info, &cam, &mut Blocks);
            let me = war.acting().clone();
            war.forfeit(1);
            war.dig(me.x + 60.0, me.y + 10.0, 20.0);
            war.effects.push(crate::war::Effect { fx: Fx::Boom { r: 20.0 }, x: me.x + 60.0, y: me.y + 10.0, at: war.now });
            field.repaint(&war);
            war.dirty.clear();
            let (mut jolts, mut lights) = (0, 0);
            for _ in 0..40 {
                war.now += 30;
                war.effects.retain(|e| war.now < e.at + FX_MS);
                field.draw(&mut c, &war, &info, &cam, &mut Blocks);
                jolts += i32::from(field.juice.jolt() != (0, 0));
                lights += field.juice.lights(&war).len();
            }
            assert_eq!(field.juice.jolt(), (0, 0), "a tremida acaba");
            assert!(field.burnt.iter().any(|b| *b > 0));
            (jolts, lights)
        };
        let (jolts, lights) = run(false);
        assert!(jolts > 4 && lights > 4, "{jolts} {lights}");
        assert_eq!(run(true), (0, 0));
    }

    /// Quem ficou sem vida deixa uma lápide; quem caiu na água, não.
    #[test]
    fn graves_mark_the_fallen_and_sink_with_the_ground() {
        let mut war = War::new(Map::Isles, 5);
        let mut juice = juice::Juice::new(&war);
        (war.fighters[0].hp, war.fighters[0].alive) = (0, false);
        (war.fighters[1].alive, war.fighters[1].y) = (false, war.world.sea + 3.0);
        for _ in 0..60 {
            war.now += 30;
            juice.tick(&war, true);
        }
        assert_eq!(juice.buried(), 1);
        // o chão sumiu: cai na água
        let x = war.fighters[0].x;
        war.world.land.rect(x as i32 - 20, 0, 40, warmap::H, 0);
        for _ in 0..150 {
            war.now += 30;
            juice.tick(&war, true);
        }
        assert_eq!(juice.buried(), 0);
    }

    #[test]
    fn repainting_only_the_hole_matches_repainting_everything() {
        let mut war = War::new(Map::Office, 9);
        let cam = Cam::new(LAND, 0, 2);
        let mut field = Field::new(&war, &cam);
        let mut bot = Bot::new(Level::Hard, 9);
        while war.turn < 8 && !matches!(war.phase, Phase::Over { .. }) {
            let input = bot.input(&war);
            war.step(input);
            field.repaint(&war);
            war.dirty.clear();
        }
        assert!(!war.holes.is_empty());
        assert!(field.land.px == Field::new(&war, &cam).land.px && field.mini.px == Field::new(&war, &cam).mini.px);
    }
}
