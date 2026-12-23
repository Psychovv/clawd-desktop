//! Quem cresce no fundo do mapa contando as vezes até a visita passar: o palhaço do Parque
//! e a cobra da Selva.
//! É só desenho: nasce do que os dois PCs já sabem (o turno e a visita) e não passa pela rede.

use super::{ghost, snake, Cam};
use crate::canvas::Canvas;
use crate::war::War;
use crate::warmap::Map;

/// De quanto em quanto tempo ele se mexe (ms).
const BEAT: u64 = 90;

/// Algarismos e letras de 5 × 7, uma linha por byte.
fn glyph(c: char) -> [u8; 7] {
    match c {
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        _ => [0; 7],
    }
}

/// Escreve com o meio em (x, y), com contorno escuro.
pub(super) fn write(c: &mut Canvas, line: &str, x: i32, y: i32, px: i32, color: u32) {
    let left = x - (line.chars().count() as i32 * 6 - 1) * px / 2;
    let top = y - 7 * px / 2;
    for (grow, color) in [(1.max(px / 2), 0xff14081a), (0, color)] {
        for (n, ch) in line.chars().enumerate() {
            for (row, bits) in glyph(ch).into_iter().enumerate() {
                for b in (0..5).filter(|b| bits >> (4 - b) & 1 == 1) {
                    let (x0, y0) = (left + (n as i32 * 6 + b) * px, top + row as i32 * px);
                    c.fill(x0 - grow, y0 - grow, x0 + px + grow, y0 + px + grow, color);
                }
            }
        }
    }
}

/// O que muda no desenho dele de um quadro para o outro.
#[derive(Clone, Copy, PartialEq, Default)]
pub(super) struct Pose {
    /// O raio da cara, em pixels.
    pub r: i32,
    /// Quantas vezes faltam (0: a visita está passando, ou já passou).
    pub left: u32,
    /// Chegou a hora: o palhaço ri, e a cobra dá o bote.
    pub wild: bool,
    pub beat: u64,
    /// Para onde olha, de -2 a 2.
    pub look: i32,
    pub blink: bool,
}

/// O que é de cada um.
struct Cast {
    /// Tamanho quando faltam 1, 2, 3, 4 e 5 vezes; e na hora.
    grows: [f32; 5],
    wild: f32,
    /// O raio da cara com tamanho 1, em partes da altura da janela.
    face: f32,
    /// O quadro em volta da cara, em caras: esquerda, direita, cima e baixo.
    room: [f32; 4],
    /// Por quanto tempo fica depois que a visita sai (ms).
    stay: u64,
    /// Está de pé atrás de um morro.
    rises: bool,
    paint: fn(&Pose, f32) -> Canvas,
}

const CLOWN: Cast = Cast { grows: [0.92, 0.68, 0.5, 0.35, 0.24], wild: 1.08, face: 0.285, room: ghost::ROOM, stay: u64::MAX, rises: false, paint: ghost::clown };
/// (ela dá o bote e mergulha atrás do morro: é a mesma que passa)
const SNAKE: Cast = Cast { grows: [0.87, 0.70, 0.55, 0.42, 0.31], wild: 1.0, face: 0.2, room: snake::ROOM, stay: 1300, rises: true, paint: snake::hood };

pub(super) struct Omen {
    cast: &'static Cast,
    size: f32,
    /// A última vez em que a visita passou: até a próxima, ele some.
    fled: u32,
    pose: Pose,
    pic: Option<Canvas>,
    bob: f32,
}

impl Omen {
    pub fn new(map: Map) -> Option<Omen> {
        let cast = match map {
            Map::Park => &CLOWN,
            Map::Jungle => &SNAKE,
            _ => return None,
        };
        Some(Omen { cast, size: 0.0, fled: 0, pose: Pose::default(), pic: None, bob: 0.0 })
    }

    pub fn tick(&mut self, war: &War, cam: &Cam, dt: f32) {
        let Some(left) = war.visit_in() else { return };
        let wild = war.visitor().is_some_and(|v| v.age < self.cast.stay);
        if war.visitor().is_some() {
            self.fled = war.turn;
        }
        let gone = self.fled == war.turn && !wild;
        let goal = if wild {
            self.cast.wild
        } else if gone {
            0.0
        } else {
            self.cast.grows[left as usize - 1]
        };
        // da primeira vez que aparece, já está do tamanho certo
        let first = self.pic.is_none() && self.size == 0.0;
        self.size = if first { goal } else { self.size + (goal - self.size) * (dt * if gone { 3.0 } else { 2.2 }).min(1.0) };
        let t = war.now as f32 / 1000.0;
        self.bob = if wild { (t * 21.0).sin() * 0.05 } else { (t * 1.3).sin() * 0.025 };
        let r = (self.size * self.cast.face * cam.vh.min(420) as f32) as i32;
        if r < 6 {
            self.pic = None;
            self.size = self.size.max(0.001);
            return;
        }
        // quieto, só mexe os olhos
        let away = (war.acting().x - cam.x) / cam.vw as f32 - 0.5;
        let look = if wild { 0 } else { (away * 5.0).round().clamp(-2.0, 2.0) as i32 };
        let blink = !wild && war.now % 4300 < 160;
        let pose = Pose { r, left: if wild || gone { 0 } else { left }, wild, beat: if wild { war.now / BEAT } else { 0 }, look, blink };
        if pose != self.pose || self.pic.is_none() {
            self.pose = pose;
            self.pic = Some((self.cast.paint)(&pose, self.size));
        }
    }

    /// A visita desta vez já passou?
    pub fn gone(&self, war: &War) -> bool {
        self.fled == war.turn && war.visitor().is_none()
    }

    /// O desenho e o canto dele na janela.
    pub fn shown(&self, cam: &Cam) -> Option<(&Canvas, i32, i32)> {
        let pic = self.pic.as_ref()?;
        let r = self.pose.r as f32;
        // vai um pouquinho com a câmera, que ele está longe
        let x = cam.vw as f32 * 0.5 - (cam.x + cam.vw as f32 / 2.0 - cam.land.0 as f32 / 2.0) * 0.05;
        let low = (cam.land.1 - cam.vh) as f32 - cam.y;
        // chega e vai embora por trás do cenário
        let sink = (1.0 - self.size / self.cast.grows[4]).max(0.0);
        let y = cam.vh as f32 * (0.42 - 0.07 * self.size.min(1.0) + 0.35 * sink) + low.max(0.0) * 0.06 + self.bob * r;
        // quem se ergue do morro não pode aparecer cortado embaixo (o morro desce quando a câmera sobe)
        let y = if self.cast.rises { y.max((cam.vh - 72) as f32 + low * 0.315 - self.cast.room[3] * r + 260.0 * sink) } else { y };
        Some((pic, (x - self.cast.room[0] * r) as i32, (y - self.cast.room[2] * r) as i32))
    }
}
