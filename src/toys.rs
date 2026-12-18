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
}

impl Kind {
    /// Tamanho em pixels do sprite.
    pub fn size(self) -> (f32, f32) {
        match self {
            Kind::Cookie => (6.0, 6.0),
            Kind::Hoop => (18.0, 22.0),
        }
    }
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
        if self.kind != Kind::Cookie || self.gone || !sim.can_fetch() {
            return None;
        }
        let (sw, sh) = sim.size();
        let (cx, cy) = self.center();
        let near_x = (cx - sim.center()).abs() < sw * 0.75;
        let near_y = cy > sim.feet - sh * 1.1 && cy < sim.feet + 4.0;
        if near_x && near_y && (self.resting || self.dragging()) {
            self.gone = true;
            self.drag = None;
            sim.face_toward(cx);
            sim.eat(now);
            return Some(Event::Ate);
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
    fn toys_draw_something() {
        for kind in [Kind::Cookie, Kind::Hoop] {
            let mut c = Canvas::new(1, 1);
            Toy::new(kind, 0.0, 100.0, 3.0, 0).draw(&mut c);
            assert!(c.px.iter().any(|p| p >> 24 > 0), "{kind:?}");
        }
    }
}
