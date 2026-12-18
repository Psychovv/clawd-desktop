//! Brinquedos soltos pela tela, cada um na sua janelinha: o biscoito (arrasta até ele e ele
//! come) e a cesta de basquete (arremesse o Clawd lá dentro). Aqui ficam a física, o desenho e
//! o que o Clawd faz com eles; o app só cria as janelas e passa o mouse.

use crate::canvas::Canvas;
use crate::geom::{clamp, Rect};
use crate::sim::{Desktop, Sim};

/// Pixels de tela por ms de queda, por pixel do sprite (igual à do Clawd).
const GRAVITY: f32 = crate::behavior::GRAVITY / 3.0;
const THROW_MAX: f32 = 1.4;
const BOUNCE: f32 = 0.45;
/// Biscoito esquecido some depois disso.
const COOKIE_LIFE_MS: u64 = 15 * 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Cookie,
    Hoop,
    /// Coisinha achada pela tela (posição em `ITEMS`).
    Item(u8),
    /// Bola das brincadeiras entre Clawds (quem mexe nela é a brincadeira).
    Ball,
}

impl Kind {
    /// Tamanho em pixels do sprite.
    pub fn size(self) -> (f32, f32) {
        match self {
            Kind::Cookie => (6.0, 6.0),
            Kind::Hoop => (18.0, 22.0),
            Kind::Item(_) | Kind::Ball => (5.0, 5.0),
        }
    }
}

/// O que dá para achar pela tela: nome, emoji e raridade (quanto maior, mais comum).
pub const ITEMS: [(&str, &str, f32); 10] = [
    ("moeda", "🪙", 10.0),
    ("folha", "🍃", 10.0),
    ("pedrinha", "🪨", 9.0),
    ("concha", "🐚", 6.0),
    ("botão", "🔘", 6.0),
    ("pena", "🪶", 5.0),
    ("estrela", "⭐", 3.0),
    ("chave", "🔑", 3.0),
    ("trevo de 4 folhas", "🍀", 1.0),
    ("diamante", "💎", 0.5),
];

/// Sorteia uma coisinha pela raridade (`roll` de 0 a 1).
pub fn pick_item(roll: f32) -> u8 {
    let total: f32 = ITEMS.iter().map(|i| i.2).sum();
    let mut left = roll.clamp(0.0, 0.999) * total;
    for (i, item) in ITEMS.iter().enumerate() {
        left -= item.2;
        if left < 0.0 {
            return i as u8;
        }
    }
    0
}

#[derive(Clone, Debug)]
struct Drag {
    offset: (f32, f32),
    down_at: (f32, f32),
    moved: bool,
    trail: Vec<(u64, f32, f32)>,
}

/// O que aconteceu num passo (para o app falar, salvar e tocar som).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Ele comeu o biscoito.
    Ate,
    /// Achou e guardou uma coisinha (posição em `ITEMS`).
    Found(u8),
    /// O gatinho derrubou uma coisa de cima da janela.
    Knocked,
    /// Cesta! Quantas seguidas e se é recorde novo.
    Basket { streak: u32, record: bool },
}

#[derive(Clone, Debug)]
pub struct Toy {
    pub kind: Kind,
    /// Canto esquerdo e linha de baixo, em pixels de tela.
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    pub scale: f32,
    drag: Option<Drag>,
    /// Parado no chão ou em cima de uma janela.
    pub resting: bool,
    /// Acabou (comido, vencido): o app fecha a janela.
    pub gone: bool,
    born: u64,
    now: u64,
    /// Cesta: arremesso valendo, se já fez cesta nele, sequência, recorde e quando piscar.
    armed: bool,
    scored: bool,
    pub streak: u32,
    pub best: u32,
    flash_until: u64,
    /// Onde estava o centro do Clawd no passo anterior (para ver se passou pelo aro).
    last: Option<(f32, f32)>,
    /// Quando o gatinho derrubou (coisinha).
    knocked_at: u64,
}

impl Toy {
    pub fn new(kind: Kind, x: f32, y: f32, scale: f32, now: u64) -> Toy {
        Toy {
            kind,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            scale,
            drag: None,
            resting: kind == Kind::Hoop,
            gone: false,
            born: now,
            now,
            armed: false,
            scored: false,
            streak: 0,
            best: 0,
            flash_until: 0,
            last: None,
            knocked_at: 0,
        }
    }

    pub fn size(&self) -> (f32, f32) {
        let (w, h) = self.kind.size();
        (w * self.scale, h * self.scale)
    }

    pub fn center(&self) -> (f32, f32) {
        let (w, h) = self.size();
        (self.x + w / 2.0, self.y - h / 2.0)
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn grab(&mut self, cursor: (f32, f32)) {
        self.drag = Some(Drag { offset: (cursor.0 - self.x, cursor.1 - self.y), down_at: cursor, moved: false, trail: Vec::new() });
        self.resting = false;
    }

    /// Soltou o botão: joga com a velocidade do mouse (a cesta fica onde foi solta).
    pub fn release(&mut self, now: u64) {
        let Some(drag) = self.drag.take() else { return };
        if self.kind == Kind::Hoop {
            self.resting = true;
            return;
        }
        let recent: Vec<&(u64, f32, f32)> = drag.trail.iter().filter(|p| now.saturating_sub(p.0) <= 100).collect();
        if let (Some(a), Some(b)) = (recent.first(), recent.last()) {
            let dt = (b.0 - a.0) as f32;
            if dt >= 10.0 && drag.moved {
                let max = THROW_MAX * self.scale;
                let (vx, vy) = ((b.1 - a.1) / dt, (b.2 - a.2) / dt);
                let speed = (vx * vx + vy * vy).sqrt();
                let k = if speed > max { max / speed } else { 1.0 };
                self.vx = vx * k;
                self.vy = vy * k;
            }
        }
    }

    /// Física: segue o mouse, cai, quica no chão e para em cima das janelas.
    pub fn step(&mut self, d: &impl Desktop, now: u64) {
        if self.kind == Kind::Ball {
            // a brincadeira põe a bola no lugar a cada passo
            self.now = now;
            return;
        }
        let dt = (now.saturating_sub(self.now) as f32).min(100.0);
        self.now = now;
        if self.kind == Kind::Cookie && now.saturating_sub(self.born) > COOKIE_LIFE_MS && self.drag.is_none() {
            self.gone = true;
        }
        let (w, h) = self.size();
        if let Some(drag) = &mut self.drag {
            let c = d.cursor();
            if (c.0 - drag.down_at.0).abs() + (c.1 - drag.down_at.1).abs() > 4.0 {
                drag.moved = true;
            }
            drag.trail.push((now, c.0, c.1));
            drag.trail.retain(|p| now.saturating_sub(p.0) <= 150);
            self.x = c.0 - drag.offset.0;
            self.y = c.1 - drag.offset.1;
            return;
        }
        let screen = d.monitors().iter().fold(Rect::new(f32::MAX, f32::MAX, f32::MIN, f32::MIN), |a, m| {
            Rect::new(a.left.min(m.left), a.top.min(m.top), a.right.max(m.right), a.bottom.max(m.bottom))
        });
        if self.kind == Kind::Hoop {
            // fica onde foi posta, mas sempre dentro da tela
            self.x = clamp(self.x, screen.left, screen.right - w);
            self.y = clamp(self.y, screen.top + h, screen.bottom);
            return;
        }
        let work = d.work_area(self.x + w / 2.0, self.y - h / 2.0);
        if self.resting {
            // a janela embaixo saiu: cai de novo
            let on_floor = (self.y - work.bottom).abs() < 1.0;
            if !on_floor && !self.on_window(d) {
                self.resting = false;
            } else {
                return;
            }
        }
        let prev = self.y;
        self.vx *= 1.0 - 0.0006 * dt;
        self.x += self.vx * dt;
        if self.x < screen.left || self.x + w > screen.right {
            self.x = clamp(self.x, screen.left, screen.right - w);
            self.vx = -self.vx * 0.5;
        }
        self.vy += GRAVITY * self.scale * dt;
        self.y += self.vy * dt;
        if self.y - h < screen.top {
            self.y = screen.top + h;
            self.vy = self.vy.abs() * 0.5;
        }
        // pousa em cima de uma janela (vindo de cima)
        if self.vy > 0.0 {
            let cx = self.x + w / 2.0;
            let hit = d.windows().iter().find(|win| {
                prev <= win.rect.top + 0.5 && self.y >= win.rect.top && cx > win.rect.left && cx < win.rect.right && d.is_spot_clear(win.id, cx, win.rect.top + 2.0)
            });
            if let Some(win) = hit {
                self.y = win.rect.top;
                self.land();
                return;
            }
        }
        let floor = d.work_area(self.x + w / 2.0, prev - 1.0).bottom;
        if self.y >= floor {
            self.y = floor;
            if self.vy > 0.25 * self.scale {
                self.vy = -self.vy * BOUNCE;
                self.vx *= 0.7;
            } else {
                self.land();
            }
        }
    }

    fn land(&mut self) {
        self.vy = 0.0;
        self.vx = 0.0;
        self.resting = true;
    }

    fn on_window(&self, d: &impl Desktop) -> bool {
        let (w, _) = self.size();
        let cx = self.x + w / 2.0;
        d.windows().iter().any(|win| (win.rect.top - self.y).abs() < 1.0 && cx > win.rect.left && cx < win.rect.right && d.is_spot_clear(win.id, cx, win.rect.top + 2.0))
    }

    /* ---------- Biscoito ---------- */

    /// O Clawd vê o biscoito: vai buscar (andando ou pulando) e come. Arrastado perto da boca
    /// dele, ele come da sua mão.
    pub fn feed(&mut self, sim: &mut Sim, d: &impl Desktop, now: u64) -> Option<Event> {
        let item = match self.kind {
            Kind::Cookie => None,
            Kind::Item(i) => Some(i),
            Kind::Hoop | Kind::Ball => return None,
        };
        if self.gone || !sim.can_fetch() {
            return None;
        }
        let (sw, sh) = sim.size();
        let (cx, cy) = self.center();
        let near_x = (cx - sim.center()).abs() < sw * 0.75;
        let near_y = cy > sim.feet - sh * 1.1 && cy < sim.feet + 4.0;
        if near_x && near_y && (self.resting || self.dragging()) {
            sim.face_toward(cx);
            if let Some(i) = item {
                // gatinho em cima da janela: derruba lá embaixo antes de pegar
                if sim.kind == crate::sprite::Kind::Cat && sim.perched() && self.resting {
                    let dir = if cx >= sim.center() { 1.0 } else { -1.0 };
                    self.vx = dir * 0.5 * self.scale;
                    self.vy = -0.4 * self.scale;
                    self.resting = false;
                    self.knocked_at = now;
                    sim.swat(now);
                    return Some(Event::Knocked);
                }
                self.gone = true;
                self.drag = None;
                sim.pick_up(now);
                return Some(Event::Found(i));
            }
            self.gone = true;
            self.drag = None;
            sim.eat(now);
            return Some(Event::Ate);
        }
        // acabou de derrubar: espera cair antes de ir atrás
        if now.saturating_sub(self.knocked_at) < 1500 {
            return None;
        }
        if !self.resting {
            sim.look_toward(cx, cy);
            return None;
        }
        // parado num lugar: vai até lá (no mesmo chão corre; em outro, pula)
        let side = if cx > sim.center() { -1.0 } else { 1.0 };
        let x = cx + side * sw * 0.45 - sw / 2.0;
        sim.fetch(d, x, self.y, now);
        None
    }

    /* ---------- Cesta ---------- */

    /// Aro da cesta (esquerda, direita e altura), em pixels de tela.
    fn rim(&self) -> (f32, f32, f32) {
        let s = self.scale;
        let (_, h) = self.size();
        let top = self.y - h;
        (self.x + 2.0 * s, self.x + 16.0 * s, top + 11.0 * s)
    }

    /// Arremessou o Clawd: o arremesso vale ponto até ele pousar.
    pub fn thrown(&mut self) {
        if self.kind == Kind::Hoop {
            self.armed = true;
            self.scored = false;
        }
    }

    /// Confere se o Clawd passou pelo aro de cima para baixo. Pousou sem fazer cesta: zera a
    /// sequência.
    pub fn check_basket(&mut self, sim: &Sim) -> Option<Event> {
        if self.kind != Kind::Hoop {
            return None;
        }
        let (_, sh) = sim.size();
        let c = (sim.center(), sim.feet - sh / 2.0);
        let last = self.last.replace(c);
        if !self.armed {
            return None;
        }
        if !sim.flying() {
            self.armed = false;
            if !self.scored {
                self.streak = 0;
            }
            return None;
        }
        let prev = last?;
        let (l, r, y) = self.rim();
        if self.scored || !(prev.1 < y && c.1 >= y) {
            return None;
        }
        // onde cruzou a linha do aro
        let k = (y - prev.1) / (c.1 - prev.1).max(0.001);
        let x = prev.0 + (c.0 - prev.0) * k;
        if x < l || x > r {
            return None;
        }
        self.scored = true;
        self.streak += 1;
        self.flash_until = self.now + 900;
        let record = self.streak > self.best;
        self.best = self.best.max(self.streak);
        Some(Event::Basket { streak: self.streak, record })
    }

    /* ---------- Desenho ---------- */

    /// Desenha o brinquedo num quadro do tamanho dele.
    pub fn draw(&self, canvas: &mut Canvas) {
        let (w, h) = self.size();
        let (cw, ch) = (w.ceil() as usize, h.ceil() as usize);
        if canvas.w != cw || canvas.h != ch {
            canvas.resize(cw, ch);
        } else {
            canvas.clear();
        }
        let s = self.scale;
        let mut px = |x: f32, y: f32, w: f32, h: f32, c: u32| {
            canvas.fill((x * s).round() as i32, (y * s).round() as i32, ((x + w) * s).round() as i32, ((y + h) * s).round() as i32, c);
        };
        match self.kind {
            Kind::Ball => {
                let (white, black) = (0xfff8fafc, 0xff1f2937);
                px(1.0, 0.0, 3.0, 5.0, black);
                px(0.0, 1.0, 5.0, 3.0, black);
                px(1.0, 1.0, 3.0, 3.0, white);
                px(1.5, 0.5, 2.0, 4.0, white);
                px(0.5, 1.5, 4.0, 2.0, white);
                px(2.0, 2.0, 1.0, 1.0, black);
                px(1.0, 1.0, 0.6, 0.6, black);
                px(3.4, 3.4, 0.6, 0.6, black);
            }
            Kind::Cookie => {
                let (dough, edge, chip) = (0xffd9a05b, 0xffb87a35, 0xff5b3a1e);
                px(1.0, 0.0, 4.0, 6.0, edge);
                px(0.0, 1.0, 6.0, 4.0, edge);
                px(1.0, 1.0, 4.0, 4.0, dough);
                px(1.5, 0.5, 3.0, 5.0, dough);
                px(0.5, 1.5, 5.0, 3.0, dough);
                for (x, y) in [(1.5, 1.5), (3.5, 2.0), (2.0, 3.5), (4.0, 4.0)] {
                    px(x, y, 1.0, 1.0, chip);
                }
            }
            Kind::Item(i) => {
                let sparkle = (self.now / 400 + i as u64).is_multiple_of(5);
                match i {
                    0 => {
                        px(1.0, 0.5, 3.0, 4.0, 0xffeab308);
                        px(0.5, 1.0, 4.0, 3.0, 0xffeab308);
                        px(1.5, 1.5, 2.0, 2.0, 0xfffacc15);
                        px(2.2, 1.8, 0.6, 1.4, 0xffa16207);
                    }
                    1 => {
                        px(1.0, 1.0, 3.0, 2.0, 0xff4ade80);
                        px(2.0, 0.0, 2.0, 1.0, 0xff4ade80);
                        px(0.5, 2.5, 2.0, 1.0, 0xff22c55e);
                        px(1.0, 2.0, 2.5, 0.5, 0xff166534);
                        px(0.0, 3.5, 1.0, 1.0, 0xff166534);
                    }
                    2 => {
                        px(0.5, 2.0, 4.0, 2.5, 0xff9ca3af);
                        px(1.0, 1.5, 3.0, 1.0, 0xff9ca3af);
                        px(1.5, 2.0, 1.0, 0.6, 0xffd1d5db);
                        px(0.5, 4.0, 4.0, 0.5, 0xff6b7280);
                    }
                    3 => {
                        px(0.5, 1.5, 4.0, 3.0, 0xfffda4af);
                        px(1.5, 1.0, 2.0, 0.6, 0xfffda4af);
                        for x in [1.2, 2.2, 3.2] {
                            px(x, 1.5, 0.4, 3.0, 0xfffb7185);
                        }
                        px(2.0, 4.5, 1.0, 0.5, 0xfffb7185);
                    }
                    4 => {
                        px(0.5, 0.5, 4.0, 4.0, 0xff3b82f6);
                        px(1.0, 0.0, 3.0, 5.0, 0xff3b82f6);
                        for (x, y) in [(1.5, 1.5), (2.8, 1.5), (1.5, 2.8), (2.8, 2.8)] {
                            px(x, y, 0.7, 0.7, 0xff1e3a8a);
                        }
                    }
                    5 => {
                        px(2.2, 0.0, 0.6, 5.0, 0xffe5e7eb);
                        px(1.0, 0.5, 1.2, 3.0, 0xfff8fafc);
                        px(2.8, 0.5, 1.2, 3.0, 0xfff8fafc);
                        px(1.5, 0.0, 2.0, 0.6, 0xfff8fafc);
                    }
                    6 => {
                        let gold = 0xfffacc15;
                        px(2.0, 0.0, 1.0, 5.0, gold);
                        px(0.0, 1.5, 5.0, 1.2, gold);
                        px(1.0, 1.0, 3.0, 3.0, gold);
                        px(0.5, 3.8, 1.2, 1.0, gold);
                        px(3.3, 3.8, 1.2, 1.0, gold);
                    }
                    7 => {
                        let c = 0xffd4a017;
                        px(0.0, 0.5, 2.5, 2.5, c);
                        px(0.7, 1.2, 1.1, 1.1, 0x00000000);
                        px(2.5, 1.4, 2.5, 0.8, c);
                        px(3.8, 2.2, 0.6, 1.0, c);
                        px(4.4, 2.2, 0.6, 0.7, c);
                    }
                    8 => {
                        let g = 0xff16a34a;
                        for (x, y) in [(0.5, 0.5), (2.5, 0.5), (0.5, 2.0), (2.5, 2.0)] {
                            px(x, y, 2.0, 1.6, g);
                        }
                        px(2.2, 3.5, 0.6, 1.5, 0xff15803d);
                    }
                    _ => {
                        let (a, b) = (0xff67e8f9, 0xffcffafe);
                        px(0.5, 1.0, 4.0, 1.0, a);
                        px(1.0, 0.0, 3.0, 1.0, b);
                        px(1.0, 2.0, 3.0, 1.0, a);
                        px(1.5, 3.0, 2.0, 1.0, a);
                        px(2.0, 4.0, 1.0, 1.0, a);
                    }
                }
                if sparkle {
                    px(4.0, 0.0, 1.0, 1.0, 0xffffffff);
                }
            }
            Kind::Hoop => {
                let flash = self.now < self.flash_until && ((self.flash_until - self.now) / 150).is_multiple_of(2);
                let (board, frame, square) = (0xfff8fafc, 0xff94a3b8, if flash { 0xfffacc15 } else { 0xffef4444 });
                let (rim, net) = (0xfff97316, 0xffe2e8f0);
                // tabela com o quadradinho
                px(0.0, 0.0, 18.0, 10.0, frame);
                px(0.5, 0.5, 17.0, 9.0, board);
                px(6.0, 4.0, 6.0, 0.6, square);
                px(6.0, 4.0, 0.6, 5.0, square);
                px(11.4, 4.0, 0.6, 5.0, square);
                // placar: a sequência
                digits(&mut px, self.streak, 9.0, 1.2);
                // aro
                px(2.0, 10.4, 14.0, 1.2, rim);
                px(8.0, 9.5, 2.0, 1.0, frame);
                // rede em zigue-zague
                for i in 0..6 {
                    let y = 11.6 + i as f32 * 1.6;
                    let inset = i as f32 * 0.6;
                    let wiggle = if i % 2 == 0 { 0.0 } else { 0.6 };
                    for k in 0..4 {
                        let x = 2.6 + inset + wiggle + k as f32 * ((12.8 - 2.0 * inset) / 3.5);
                        px(x, y, 0.6, 1.0, net);
                    }
                }
                px(4.0, 21.0, 10.0, 0.6, net);
            }
        }
    }
}

/// Numerozinho de pixel (3×5), centralizado em `cx`.
fn digits(px: &mut impl FnMut(f32, f32, f32, f32, u32), n: u32, cx: f32, y: f32) {
    const FONT: [u16; 10] = [0x7b6f, 0x2c97, 0x73e7, 0x73cf, 0x5bc9, 0x79cf, 0x79ef, 0x7249, 0x7bef, 0x7bcf];
    let text = n.min(99).to_string();
    let scale = 0.5;
    let w = text.len() as f32 * 4.0 * scale - scale;
    let mut x = cx - w / 2.0;
    for ch in text.bytes() {
        let bits = FONT[(ch - b'0') as usize];
        for row in 0..5 {
            for col in 0..3 {
                if bits >> (14 - (row * 3 + col)) & 1 == 1 {
                    px(x + col as f32 * scale, y + row as f32 * scale, scale, scale, 0xff1f2937);
                }
            }
        }
        x += 4.0 * scale;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::behavior::Action;
    use crate::sim::Win;

    struct Desk {
        wins: Vec<Win>,
        cursor: (f32, f32),
    }

    impl Desktop for Desk {
        fn work_area(&self, _x: f32, _y: f32) -> Rect {
            Rect::new(0.0, 0.0, 1920.0, 1040.0)
        }
        fn windows(&self) -> &[Win] {
            &self.wins
        }
        fn window_rect(&self, id: u64) -> Option<Rect> {
            self.wins.iter().find(|w| w.id == id).map(|w| w.rect)
        }
        fn is_spot_clear(&self, _id: u64, _x: f32, _y: f32) -> bool {
            true
        }
        fn cursor(&self) -> (f32, f32) {
            self.cursor
        }
        fn idle_ms(&self) -> u64 {
            0
        }
        fn monitors(&self) -> Vec<Rect> {
            vec![Rect::new(0.0, 0.0, 1920.0, 1040.0)]
        }
    }

    fn desk() -> Desk {
        Desk { wins: Vec::new(), cursor: (0.0, 0.0) }
    }

    #[test]
    fn a_cookie_falls_bounces_and_rests_on_the_floor() {
        let d = desk();
        let mut c = Toy::new(Kind::Cookie, 500.0, 100.0, 3.0, 0);
        let mut t = 0;
        while !c.resting && t < 10_000 {
            t += 16;
            c.step(&d, t);
        }
        assert!(c.resting && c.y == 1040.0, "y={}", c.y);
    }

    #[test]
    fn a_cookie_lands_on_top_of_a_window() {
        let mut d = desk();
        d.wins.push(Win { id: 7, rect: Rect::new(400.0, 600.0, 900.0, 900.0), host: 0 });
        let mut c = Toy::new(Kind::Cookie, 500.0, 100.0, 3.0, 0);
        let mut t = 0;
        while !c.resting && t < 10_000 {
            t += 16;
            c.step(&d, t);
        }
        assert_eq!(c.y, 600.0);
        // a janela fecha: cai até o chão
        d.wins.clear();
        while t < 20_000 {
            t += 16;
            c.step(&d, t);
        }
        assert_eq!(c.y, 1040.0);
    }

    #[test]
    fn he_walks_to_the_cookie_and_eats_it() {
        let d = desk();
        let mut sim = Sim::new(&d, 3.0, 4, 0);
        let start = sim.center();
        let mut c = Toy::new(Kind::Cookie, if start > 960.0 { start - 400.0 } else { start + 400.0 }, 1040.0, 3.0, 0);
        c.resting = true;
        let mut t = 0;
        let mut ate = false;
        sim.life.needs.food = 0.2;
        while t < 30_000 && !ate {
            t += 16;
            sim.tick(&d, t);
            c.step(&d, t);
            ate = c.feed(&mut sim, &d, t) == Some(Event::Ate);
        }
        assert!(ate && c.gone, "não comeu");
        assert_eq!(sim.action(), Action::Eat);
        assert!(sim.life.needs.food > 0.6);
    }

    #[test]
    fn throwing_him_through_the_hoop_scores() {
        let d = desk();
        let mut sim = Sim::new(&d, 3.0, 4, 0);
        let mut hoop = Toy::new(Kind::Hoop, 800.0, 500.0, 3.0, 0);
        let (l, r, rim) = hoop.rim();
        // solta ele bem em cima do aro, caindo
        let (w, h) = sim.size();
        sim.x = (l + r) / 2.0 - w / 2.0;
        sim.feet = rim - 60.0 + h / 2.0;
        sim.toss(0.0, 0.2, 0);
        hoop.thrown();
        let mut t = 0;
        let mut got = None;
        while t < 3000 {
            t += 16;
            sim.tick(&d, t);
            hoop.step(&d, t);
            if let Some(e) = hoop.check_basket(&sim) {
                got = Some(e);
            }
        }
        assert_eq!(got, Some(Event::Basket { streak: 1, record: true }));
        // pousou: o próximo arremesso que não entra zera a sequência
        assert_eq!(hoop.streak, 1);
        sim.x = 100.0;
        sim.feet = 300.0;
        sim.toss(0.0, 0.0, t);
        hoop.thrown();
        let end = t + 3000;
        while t < end {
            t += 16;
            sim.tick(&d, t);
            hoop.check_basket(&sim);
        }
        assert_eq!(hoop.streak, 0);
        assert_eq!(hoop.best, 1);
    }

    #[test]
    fn rare_things_are_rare() {
        let mut n = [0u32; ITEMS.len()];
        for i in 0..10_000 {
            n[pick_item(i as f32 / 10_000.0) as usize] += 1;
        }
        assert!(n[0] > n[8] * 5 && n[8] > n[9], "{n:?}");
        assert!(n.iter().all(|&c| c > 0));
    }

    #[test]
    fn he_picks_up_things_he_finds_and_the_cat_knocks_them_off_windows() {
        let mut d = desk();
        let mut sim = Sim::new(&d, 3.0, 4, 0);
        let mut leaf = Toy::new(Kind::Item(1), sim.center() + 200.0, 1040.0, 3.0, 0);
        leaf.resting = true;
        let mut t = 0;
        let mut found = None;
        while t < 20_000 && found.is_none() {
            t += 16;
            sim.tick(&d, t);
            leaf.step(&d, t);
            if let Some(Event::Found(i)) = leaf.feed(&mut sim, &d, t) {
                found = Some(i);
            }
        }
        assert_eq!(found, Some(1));

        // o gatinho em cima da janela, com uma coisinha do lado: derruba
        d.wins.push(Win { id: 5, rect: Rect::new(300.0, 600.0, 1000.0, 900.0), host: 0 });
        let mut cat = Sim::new(&d, 3.0, 8, 0);
        cat.kind = crate::sprite::Kind::Cat;
        let mut t = 0;
        while t < 5000 && !cat.perched() {
            t += 16;
            if !cat.perched() && cat.action() != Action::Leap {
                cat.hop_to(&d, 500.0, 600.0, t);
            }
            cat.tick(&d, t);
        }
        assert!(cat.perched());
        let mut coin = Toy::new(Kind::Item(0), cat.center() + 4.0, 600.0, 3.0, t);
        coin.resting = true;
        let mut knocked = false;
        for _ in 0..200 {
            t += 16;
            cat.tick(&d, t);
            coin.step(&d, t);
            knocked |= coin.feed(&mut cat, &d, t) == Some(Event::Knocked);
            if knocked {
                break;
            }
        }
        assert!(knocked, "derrubou");
        for _ in 0..300 {
            t += 16;
            coin.step(&d, t);
        }
        assert_eq!(coin.y, 1040.0, "caiu até o chão");
    }

    #[test]
    fn toys_draw_something() {
        for kind in [Kind::Cookie, Kind::Hoop, Kind::Ball].into_iter().chain((0..ITEMS.len() as u8).map(Kind::Item)) {
            let mut c = Canvas::new(1, 1);
            Toy::new(kind, 0.0, 100.0, 3.0, 0).draw(&mut c);
            assert!(c.px.iter().any(|p| p >> 24 > 0), "{kind:?}");
        }
    }
}
