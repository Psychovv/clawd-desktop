//! As criaturas: onde cada uma está, em que está apoiada e o que tenta fazer. As janelas são o
//! chão delas também: se uma some, minimiza ou sai do lugar, quem estava ali cai.

use super::draw::{Piece, What};
use super::{touching, Around, Cue, Kind, Loot, Prey};
use crate::behavior;
use crate::geom::{clamp, Rect};
use crate::rng::Rng;
use crate::sim::{Desktop, Win};

/// Surgindo de dentro da barra de tarefas.
const RISE_MS: u64 = 450;
/// O aviso antes do bote e do rasante.
pub(super) const AIM_MS: u64 = 520;
/// Uma criatura que ficou perdida por aí desiste depois disso.
const LIFE_MS: u64 = 45_000;
/// Velocidades, em pixels do sprite por ms.
const CRAWL: f32 = 0.032;
const CLIMB: f32 = 0.036;
const DASH: f32 = 0.11;
const SNEAK: f32 = 0.06;
const BOLT: f32 = 0.088;
const FLAP: f32 = 0.075;
const DIVE: f32 = 0.17;

/// Queda, em pixels de tela por ms² (a mesma do Clawd).
pub fn gravity(s: f32) -> f32 {
    behavior::GRAVITY * s / 3.0
}

/// Onde ela está apoiada.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum On {
    Air,
    Floor,
    /// Em cima da janela.
    Top(u64, Rect),
    /// Na lateral dela: -1 a esquerda, 1 a direita.
    Side(u64, Rect, i8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Rise,
    Walk,
    Climb,
    /// Parou e avisou: vem bote.
    Aim,
    /// No ar por conta própria (bote ou pulo).
    Jump,
    Fly,
    Dive,
    /// Tonta (ou sem fôlego): a hora de bater nela.
    Daze,
    /// O Gatuno fugindo com o que pegou.
    Bolt,
    Laugh,
    /// Virou fumaça.
    Puff,
}

/// O que elas enxergam num passo.
pub(super) struct Scene<'a, D: Desktop> {
    pub d: &'a D,
    pub prey: Prey,
    pub around: &'a Around,
    pub now: u64,
    pub dt: f32,
    pub s: f32,
}

#[derive(Clone, Debug)]
pub struct Critter {
    pub id: u32,
    pub kind: Kind,
    /// Meio e linha de baixo, em pixels de tela.
    pub x: f32,
    pub y: f32,
    pub(super) vx: f32,
    pub(super) vy: f32,
    pub facing: i8,
    pub hp: i32,
    pub max: i32,
    pub on: On,
    pub mood: Mood,
    pub since: u64,
    /// Quando acaba o que está fazendo (0: quando chegar).
    pub(super) until: u64,
    pub(super) hurt_at: u64,
    /// Antes disso outra pancada não conta (senão um golpe só vale por dez).
    pub(super) sore_until: u64,
    pub loot: Option<Loot>,
    born: u64,
    /// A lateral que ela quer subir: janela e lado.
    climb: Option<(u64, i8)>,
    /// Para onde vai (o ponto do rasante, do pulo do rei).
    pub(super) goal: (f32, f32),
    /// Quantas vezes já fez a coisa dela (para variar).
    pub(super) turns: u32,
}

impl Critter {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn enter(id: u32, kind: Kind, area: &Rect, clawd: f32, at: Option<f32>, s: f32, rng: &mut Rng, now: u64) -> Critter {
        let half = kind.size().0 * s / 2.0;
        let (lo, hi) = (area.left + half + 2.0, area.right - half - 2.0);
        // aparece longe dele, do lado em que tem mais espaço (ou perto do rei, se foi ele que chamou)
        let mid = (area.left + area.right) / 2.0;
        let right = if (clawd - mid).abs() < area.width() * 0.15 { rng.chance(0.5) } else { clawd < mid };
        let near = rng.next() * area.width() * 0.25;
        let x = at.map_or(if right { hi - near } else { lo + near }, |x| x + if rng.chance(0.5) { 24.0 } else { -24.0 } * s);
        let x = clamp(x, lo, hi);
        let (y, mood, on) = match kind {
            Kind::Zunzum => (area.top + 2.0 * s, Mood::Fly, On::Air),
            Kind::King => (area.top, Mood::Jump, On::Air),
            _ => (area.bottom, Mood::Rise, On::Floor),
        };
        let x = if kind == Kind::King { clamp(clawd + if right { 60.0 } else { -60.0 } * s, lo, hi) } else { x };
        Critter {
            id,
            kind,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            facing: if clawd > x { 1 } else { -1 },
            hp: kind.hp(),
            max: kind.hp(),
            on,
            mood,
            since: now,
            until: if mood == Mood::Rise { now + RISE_MS } else if mood == Mood::Fly { now + 2600 } else { 0 },
            hurt_at: 0,
            sore_until: 0,
            loot: None,
            born: now,
            climb: None,
            goal: (x, y),
            turns: 0,
        }
    }

    /// Ainda na briga (não virou fumaça).
    pub fn alive(&self) -> bool {
        self.mood != Mood::Puff
    }

    pub(super) fn turn_to(&mut self, mood: Mood, ms: u64, now: u64) {
        self.mood = mood;
        self.since = now;
        self.until = if ms == 0 { 0 } else { now + ms };
    }

    pub(super) fn over(&self, now: u64) -> bool {
        self.until > 0 && now >= self.until
    }

    pub(super) fn vanish(&mut self, now: u64) {
        self.turn_to(Mood::Puff, 0, now);
    }

    pub(super) fn laugh(&mut self, now: u64) {
        if self.alive() {
            self.turn_to(Mood::Laugh, 0, now);
        }
    }

    /// Tamanho na tela agora (escalando, ela fica deitada).
    fn size(&self, s: f32) -> (f32, f32) {
        let (w, h) = self.kind.size();
        if matches!(self.on, On::Side(..)) { (h * s, w * s) } else { (w * s, h * s) }
    }

    pub fn body(&self, s: f32) -> Rect {
        let (w, h) = self.size(s);
        Rect::new(self.x - w / 2.0, self.y - h, self.x + w / 2.0, self.y)
    }

    /// Levou `damage`, empurrada para `dir`. Falso se ainda está piscando da última.
    pub(super) fn strike(&mut self, damage: i32, dir: f32, s: f32, now: u64) -> bool {
        if !self.alive() || self.hp <= 0 || now < self.sore_until {
            return false;
        }
        self.hp -= damage;
        self.hurt_at = now;
        self.sore_until = now + if self.kind == Kind::King { 110 } else { 260 };
        if self.kind == Kind::King || self.hp <= 0 {
            return true;
        }
        // quem não caiu larga o que fazia e sai quicando
        self.on = On::Air;
        self.climb = None;
        self.vx = dir * 0.05 * s;
        self.vy = -0.09 * s;
        self.turn_to(if self.kind == Kind::Zunzum { Mood::Daze } else { Mood::Jump }, if self.kind == Kind::Zunzum { 500 } else { 0 }, now);
        true
    }

    pub(super) fn step<D: Desktop>(&mut self, w: &Scene<D>, rng: &mut Rng, cues: &mut Vec<Cue>) {
        if !self.alive() || self.hp <= 0 {
            return;
        }
        if self.kind != Kind::King && w.now.saturating_sub(self.born) > LIFE_MS && self.mood != Mood::Laugh {
            // cansou de esperar: some (e deixa o que levava)
            cues.push(Cue::Escape { who: self.id });
            return;
        }
        self.lean(w);
        if self.mood == Mood::Laugh {
            self.leave_laughing(w);
        } else if self.kind == Kind::King {
            self.king(w, rng, cues);
        } else {
            match self.kind {
                Kind::Zunzum => self.zunzum(w, rng, cues),
                Kind::Corisco => self.corisco(w, cues),
                Kind::Gatuno => self.gatuno(w, cues),
                _ => self.grude(w, rng, cues),
            }
        }
        // nunca fora da tela (monitor desligado, resolução nova)
        let half = self.size(w.s).0 / 2.0;
        let area = w.d.work_area(self.x, self.y - 2.0);
        self.x = clamp(self.x, area.left + half, area.right - half);
    }

    /// O apoio dela ainda está lá? No chão segue a barra de tarefas; na janela que sumiu, cai.
    fn lean<D: Desktop>(&mut self, w: &Scene<D>) {
        match self.on {
            On::Air => {}
            On::Floor => {
                let floor = w.d.work_area(self.x, self.y - 2.0).bottom;
                if self.y < floor - 1.0 {
                    self.drop_off(w.now);
                } else {
                    self.y = floor;
                }
            }
            On::Top(id, rect) => {
                let inside = self.x > rect.left && self.x < rect.right;
                if w.d.window_rect(id) != Some(rect) || !inside || !w.d.is_spot_clear(id, self.x, rect.top + 2.0) {
                    self.drop_off(w.now);
                }
            }
            On::Side(id, rect, _) => {
                if w.d.window_rect(id) != Some(rect) {
                    self.drop_off(w.now);
                }
            }
        }
    }

    fn drop_off(&mut self, now: u64) {
        self.on = On::Air;
        self.climb = None;
        self.vx = 0.0;
        self.vy = 0.0;
        if self.mood != Mood::Laugh {
            self.turn_to(Mood::Jump, 0, now);
        }
    }

    /// Voando pela física: devolve se pousou.
    pub(super) fn fall<D: Desktop>(&mut self, w: &Scene<D>) -> bool {
        let half = self.kind.size().0 * w.s / 2.0;
        let prev = self.y;
        self.vy += gravity(w.s) * w.dt;
        self.x += self.vx * w.dt;
        self.y += self.vy * w.dt;
        let area = w.d.work_area(self.x, prev - 2.0);
        if self.x - half < area.left || self.x + half > area.right {
            self.x = clamp(self.x, area.left + half, area.right - half);
            self.vx = -self.vx * 0.4;
        }
        if self.vy > 0.0 {
            let x = self.x;
            let under = |win: &&Win| prev <= win.rect.top + 0.5 && self.y >= win.rect.top && x > win.rect.left && x < win.rect.right;
            // o rei é pesado demais: só o chão segura
            if let Some(win) = w.d.windows().iter().filter(under).find(|win| self.kind != Kind::King && w.d.is_spot_clear(win.id, x, win.rect.top + 2.0)) {
                self.y = win.rect.top;
                self.on = On::Top(win.id, win.rect);
                return true;
            }
        }
        if self.y >= area.bottom {
            self.y = area.bottom;
            self.on = On::Floor;
            return true;
        }
        false
    }

    /// Anda até `x` sem cair da janela. Devolve se chegou (ou não dá para ir mais).
    pub(super) fn walk(&mut self, x: f32, speed: f32, area: &Rect, s: f32, dt: f32) -> bool {
        let half = self.kind.size().0 * s / 2.0;
        let (lo, hi) = match self.on {
            On::Top(_, r) => (r.left.max(area.left) + half, r.right.min(area.right) - half),
            _ => (area.left + half, area.right - half),
        };
        let to = clamp(x, lo, hi);
        let step = speed * s * dt;
        if (to - self.x).abs() <= step {
            self.x = to;
            return true;
        }
        self.facing = if to > self.x { 1 } else { -1 };
        self.x += step * self.facing as f32;
        false
    }

    /// Bote: um arco que cai bem em `(x, y)`.
    pub(super) fn spring(&mut self, x: f32, y: f32, s: f32, now: u64) {
        let g = gravity(s);
        // sobe pelo menos um tanto acima do mais alto dos dois
        let up = (self.y - y).max(0.0) + 10.0 * s;
        let down = up - (self.y - y);
        let t = (2.0 * up / g).sqrt() + (2.0 * down.max(0.0) / g).sqrt();
        self.vy = -(2.0 * g * up).sqrt();
        self.vx = (x - self.x) / t.max(1.0);
        self.facing = if x >= self.x { 1 } else { -1 };
        self.on = On::Air;
        self.turn_to(Mood::Jump, 0, now);
    }

    fn hits<D: Desktop>(&self, w: &Scene<D>) -> bool {
        w.prey.open && touching(&self.body(w.s), &w.prey.body())
    }

    fn bounce_off<D: Desktop>(&mut self, w: &Scene<D>) {
        self.vx = if self.x < w.prey.x { -0.05 } else { 0.05 } * w.s;
        self.vy = -0.07 * w.s;
    }

    /* ---------- Grude ---------- */

    fn grude<D: Desktop>(&mut self, w: &Scene<D>, rng: &mut Rng, cues: &mut Vec<Cue>) {
        let (now, s) = (w.now, w.s);
        let area = w.d.work_area(self.x, self.y - 2.0);
        match self.mood {
            Mood::Rise | Mood::Daze => {
                if self.on == On::Air && self.fall(w) {
                    self.vx = 0.0;
                }
                if self.over(now) {
                    self.climb = if self.on == On::Floor { self.pick_side(w, &area, rng) } else { None };
                    self.turns += 1;
                    self.turn_to(Mood::Walk, 6000, now);
                }
            }
            Mood::Walk => {
                if let Some((id, side)) = self.climb {
                    let Some(rect) = w.d.window_rect(id).filter(|r| usable(r, &area, s)) else {
                        self.climb = None;
                        return;
                    };
                    let edge = wall(&rect, side, s);
                    if self.walk(edge, CRAWL, &area, s, w.dt) {
                        if rect.bottom >= self.y - 4.0 * s {
                            self.on = On::Side(id, rect, side);
                            self.turn_to(Mood::Climb, 0, now);
                        } else {
                            // a janela começa lá em cima: salta até a beirada e gruda
                            self.vy = -(2.0 * gravity(s) * (self.y - rect.bottom + 9.0 * s)).sqrt();
                            self.vx = 0.0;
                            self.on = On::Air;
                            self.turn_to(Mood::Jump, 0, now);
                        }
                    }
                    return;
                }
                let there = self.walk(w.prey.x, CRAWL, &area, s, w.dt);
                let near = (w.prey.x - self.x).abs() < 34.0 * s;
                // de cima da janela ele cai em qualquer lugar; do chão só alcança perto
                let high = matches!(self.on, On::Top(..));
                let level = w.prey.feet > self.y - 26.0 * s;
                if (near && (level || high)) || (high && (there || now > self.since + 1800)) {
                    self.facing = if w.prey.x >= self.x { 1 } else { -1 };
                    self.turn_to(Mood::Aim, AIM_MS, now);
                } else if there || self.over(now) {
                    // ele está lá em cima e não dá para alcançar daqui: procura por onde subir
                    self.turn_to(Mood::Daze, 300, now);
                }
            }
            Mood::Climb => {
                let On::Side(id, rect, side) = self.on else {
                    self.turn_to(Mood::Jump, 0, now);
                    return;
                };
                self.y -= CLIMB * s * w.dt;
                if self.y <= rect.top + 2.0 * s {
                    self.y = rect.top;
                    self.x = if side < 0 { rect.left + 7.0 * s } else { rect.right - 7.0 * s };
                    self.on = On::Top(id, rect);
                    self.climb = None;
                    self.turn_to(Mood::Walk, 6000, now);
                }
            }
            Mood::Aim => {
                if self.over(now) {
                    let (x, y) = (w.prey.x, w.prey.feet - 3.0 * s);
                    // de longe demais, cai no meio do caminho
                    let x = clamp(x, self.x - 80.0 * s, self.x + 80.0 * s);
                    self.spring(x, y, s, now);
                }
            }
            _ => {
                if let Some((id, side)) = self.climb {
                    // saltando para a lateral: encostou, grudou
                    if let Some(rect) = w.d.window_rect(id) {
                        if self.y <= rect.bottom && self.y > rect.top {
                            self.x = wall(&rect, side, s);
                            self.on = On::Side(id, rect, side);
                            self.turn_to(Mood::Climb, 0, now);
                            return;
                        }
                    }
                }
                if self.climb.is_none() && self.hits(w) && self.vy > -0.05 * s {
                    cues.push(Cue::Bump { who: self.id, damage: 12.0 });
                    self.bounce_off(w);
                }
                if self.fall(w) {
                    self.climb = None;
                    self.turn_to(Mood::Daze, 750, now);
                }
            }
        }
    }

    /// Uma lateral para subir: de preferência a da janela onde o Clawd está.
    fn pick_side<D: Desktop>(&self, w: &Scene<D>, area: &Rect, rng: &mut Rng) -> Option<(u64, i8)> {
        let mut best: Option<(f32, u64, i8)> = None;
        for win in w.d.windows().iter().filter(|win| usable(&win.rect, area, w.s)) {
            let r = win.rect;
            for side in [-1i8, 1] {
                let x = wall(&r, side, w.s);
                let inner = if side < 0 { r.left + 7.0 * w.s } else { r.right - 7.0 * w.s };
                if x < area.left + 6.0 * w.s || x > area.right - 6.0 * w.s || !w.d.is_spot_clear(win.id, inner, r.top + 2.0) {
                    continue;
                }
                let his = (w.prey.feet - r.top).abs() < 2.0 && w.prey.x > r.left && w.prey.x < r.right;
                let cost = (x - self.x).abs() * (0.6 + 0.8 * rng.next()) - if his { 4000.0 } else { 0.0 };
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, win.id, side));
                }
            }
        }
        // depois de já ter subido uma vez, às vezes vai a pé mesmo
        let (cost, id, side) = best?;
        (cost < 0.0 || self.turns == 0 || rng.chance(0.5)).then_some((id, side))
    }

    /* ---------- Zunzum ---------- */

    fn zunzum<D: Desktop>(&mut self, w: &Scene<D>, rng: &mut Rng, cues: &mut Vec<Cue>) {
        let (now, s) = (w.now, w.s);
        let t = (now + self.id as u64 * 700) as f32;
        match self.mood {
            Mood::Aim => {
                self.vx *= 0.9;
                self.vy *= 0.9;
                self.x += self.vx * w.dt + (t / 28.0).sin() * 0.25 * s;
                if self.over(now) {
                    // mira onde ele está agora: quem sair do lugar escapa
                    self.goal = (w.prey.x, w.prey.feet - 2.0 * s);
                    self.turn_to(Mood::Dive, 1100, now);
                }
            }
            Mood::Dive => {
                let (dx, dy) = (self.goal.0 - self.x, self.goal.1 - self.y);
                let dist = (dx * dx + dy * dy).sqrt().max(0.001);
                let step = DIVE * s * w.dt;
                if self.hits(w) {
                    cues.push(Cue::Bump { who: self.id, damage: 10.0 });
                    self.turn_to(Mood::Fly, 2400, now);
                    self.vy = -0.08 * s;
                } else if dist <= step || self.over(now) {
                    // errou: fica ali embaixo, tonto, pertinho do chão
                    self.vx = 0.0;
                    self.vy = 0.0;
                    self.turn_to(Mood::Daze, 1300, now);
                } else {
                    self.facing = if dx >= 0.0 { 1 } else { -1 };
                    self.x += dx / dist * step;
                    self.y += dy / dist * step;
                }
            }
            Mood::Daze => {
                self.x += self.vx * w.dt;
                self.y += self.vy * w.dt + (t / 160.0).sin() * 0.06 * s;
                self.vx *= 0.94;
                self.vy *= 0.94;
                if self.over(now) {
                    self.turn_to(Mood::Fly, 1800 + (rng.next() * 1400.0) as u64, now);
                }
            }
            _ => {
                // ronda por cima dele, num oito meio torto
                let to = (w.prey.x + (t / 830.0).sin() * 34.0 * s, w.prey.feet - (31.0 + (t / 510.0).sin() * 6.0) * s);
                let (dx, dy) = (to.0 - self.x, to.1 - self.y);
                let dist = (dx * dx + dy * dy).sqrt().max(1.0);
                let want = (dist * 0.004).min(FLAP * s);
                self.vx += (dx / dist * want - self.vx) * 0.12;
                self.vy += (dy / dist * want - self.vy) * 0.12;
                self.x += self.vx * w.dt;
                self.y += self.vy * w.dt;
                if self.vx.abs() > 0.01 * s {
                    self.facing = if self.vx > 0.0 { 1 } else { -1 };
                }
                if self.over(now) && dist < 60.0 * s {
                    self.facing = if w.prey.x >= self.x { 1 } else { -1 };
                    self.turn_to(Mood::Aim, AIM_MS, now);
                }
            }
        }
        // voa, mas dentro do monitor
        let area = w.d.work_area(self.x, self.y - 2.0);
        self.y = clamp(self.y, area.top + 2.0 * s, area.bottom);
    }

    /* ---------- Corisco ---------- */

    fn corisco<D: Desktop>(&mut self, w: &Scene<D>, cues: &mut Vec<Cue>) {
        let (now, s) = (w.now, w.s);
        match self.mood {
            Mood::Rise | Mood::Daze => {
                if self.on == On::Air {
                    self.fall(w);
                }
                if self.over(now) {
                    self.facing = if w.prey.x >= self.x { 1 } else { -1 };
                    self.turn_to(Mood::Aim, AIM_MS, now);
                }
            }
            Mood::Aim => {
                // pés girando no lugar, igual desenho animado
                if self.over(now) {
                    self.turn_to(Mood::Walk, 0, now);
                }
            }
            Mood::Walk => {
                let area = w.d.work_area(self.x, self.y - 2.0);
                let to = if self.facing > 0 { area.right } else { area.left };
                let there = self.walk(to, DASH, &area, s, w.dt);
                if self.hits(w) {
                    cues.push(Cue::Bump { who: self.id, damage: 10.0 });
                }
                // na borda (ou bem depois de passar por ele) freia e fica sem fôlego
                let past = (self.x - w.prey.x) * self.facing as f32 > 95.0 * s;
                if there || past {
                    self.turn_to(Mood::Daze, 1000, now);
                }
            }
            _ => {
                if self.fall(w) {
                    self.turn_to(Mood::Daze, 700, now);
                }
            }
        }
    }

    /* ---------- Gatuno ---------- */

    fn gatuno<D: Desktop>(&mut self, w: &Scene<D>, cues: &mut Vec<Cue>) {
        let (now, s) = (w.now, w.s);
        let area = w.d.work_area(self.x, self.y - 2.0);
        match self.mood {
            Mood::Rise | Mood::Daze => {
                if self.on == On::Air {
                    self.fall(w);
                }
                if self.over(now) {
                    self.turn_to(if self.loot.is_some() { Mood::Bolt } else { Mood::Walk }, 0, now);
                }
            }
            Mood::Walk => {
                // biscoito dando sopa no mesmo chão vale mais que a carteira
                let snack = w.around.cookies.iter().filter(|c| (c.2 - self.y).abs() < 2.0 && c.1 > area.left && c.1 < area.right).min_by(|a, b| (a.1 - self.x).abs().total_cmp(&(b.1 - self.x).abs()));
                if let Some(&(key, x, _)) = snack {
                    if self.walk(x, SNEAK, &area, s, w.dt) {
                        cues.push(Cue::Steal { who: self.id, loot: Loot::Cookie(key) });
                        self.turn_to(Mood::Bolt, 0, now);
                    }
                    return;
                }
                if self.hits(w) {
                    let pocket = &w.around.pocket;
                    let loot = if pocket.is_empty() { Loot::Snack } else { Loot::Item(pocket[self.id as usize % pocket.len()]) };
                    cues.push(Cue::Steal { who: self.id, loot });
                    self.turn_to(Mood::Bolt, 0, now);
                    return;
                }
                let there = self.walk(w.prey.x, SNEAK, &area, s, w.dt);
                let above = self.y - w.prey.feet;
                if above.abs() > 3.0 * s && (there || (w.prey.x - self.x).abs() < 30.0 * s) && now > self.since + 900 {
                    // ele está em outro andar: vai atrás num pulo
                    self.spring(w.prey.x, w.prey.feet, s, now);
                }
            }
            Mood::Bolt => {
                let to = if w.prey.x > self.x { area.left } else { area.right };
                // encurralado na borda: some num buraco
                if self.walk(to, BOLT, &area, s, w.dt) && matches!(self.on, On::Floor) {
                    cues.push(Cue::Escape { who: self.id });
                } else if matches!(self.on, On::Top(..)) && now > self.since + 500 {
                    self.spring(self.x + self.facing as f32 * 40.0 * s, area.bottom, s, now);
                    // já começa abaixo da borda, para não pousar nela de novo
                    self.climb = None;
                }
            }
            _ => {
                if self.fall(w) {
                    self.turn_to(if self.loot.is_some() { Mood::Bolt } else { Mood::Walk }, 0, now);
                }
            }
        }
    }

    /// Ganharam: riem um pouco, no lugar, e vão embora dando risada.
    fn leave_laughing<D: Desktop>(&mut self, w: &Scene<D>) {
        let flies = self.kind == Kind::Zunzum;
        if self.on == On::Air && !flies {
            self.fall(w);
            return;
        }
        if w.now < self.since + 2100 {
            self.facing = if w.prey.x >= self.x { 1 } else { -1 };
            return;
        }
        let area = w.d.work_area(self.x, self.y - 2.0);
        self.facing = if self.x < w.prey.x { -1 } else { 1 };
        if flies {
            self.x += self.facing as f32 * FLAP * w.s * w.dt;
            self.y -= 0.06 * w.s * w.dt;
            return;
        }
        let to = if self.facing > 0 { area.right } else { area.left };
        if let On::Side(..) = self.on {
            self.on = On::Air;
            return;
        }
        if self.walk(to, SNEAK, &area, w.s, w.dt) {
            match self.on {
                // da beirada da janela, pula para o chão
                On::Top(..) => {
                    self.x += self.facing as f32 * 8.0 * w.s;
                    self.vx = self.facing as f32 * 0.04 * w.s;
                    self.vy = -0.05 * w.s;
                    self.on = On::Air;
                }
                _ => self.vanish(w.now),
            }
        }
    }

    /// O corpo dela e o que vai junto (o "!", o que roubou, a vida do rei). Só o corpo clica.
    pub(super) fn pieces(&self, now: u64, s: f32) -> Vec<Piece> {
        let t = now.saturating_sub(self.since);
        let mut out = Vec::with_capacity(2);
        if self.mood == Mood::Puff {
            out.push(Piece::at(self.id, What::Puff, self.x, self.y - self.kind.size().1 * s / 2.0 + 6.0 * s, t, s));
            return out;
        }
        let mut body = Piece::at(self.id, What::Body(self.kind, self.mood), self.x, self.y, t, s);
        body.solid = true;
        body.flip = self.facing < 0;
        body.hurt = self.hurt_at > 0 && now < self.hurt_at + if self.kind == Kind::King { 80 } else { 130 };
        body.wall = if let On::Side(_, _, side) = self.on { side } else { 0 };
        body.angry = self.kind == Kind::King && self.hp * 2 <= self.max;
        body.clock = now + self.id as u64 * 170;
        if body.wall != 0 {
            // de lado, os pés ficam encostados na janela
            let (w, h) = self.kind.size();
            body.x = self.x - h * s / 2.0;
            body.y = self.y - w * s;
        }
        let top = self.y - self.size(s).1;
        out.push(body);
        // o resto usa números de outra faixa, para não ser confundido com ela
        let extra = self.id | 1 << 30;
        if self.mood == Mood::Aim {
            out.push(Piece::at(extra, What::Bang, self.x, top - 1.0 * s, t, s));
        } else if let Some(loot) = self.loot {
            out.push(Piece::at(extra, What::Loot(loot), self.x, top + 2.0 * s, now, s));
        } else if self.mood == Mood::Laugh {
            out.push(Piece::at(extra, What::Haha, self.x, top - 1.0 * s, t, s));
        }
        if self.kind == Kind::King && self.on != On::Air || self.kind == Kind::King && self.hurt_at > 0 {
            out.push(Piece::at(self.id | 1 << 29, What::Life((self.hp.max(0) as f32 / self.max as f32 * 100.0) as u8), self.x, top - 3.0 * s, now, s));
        }
        out
    }
}

/// Dá para subir nela: tem lugar em cima, não é fina demais e a lateral está dentro do monitor.
fn usable(r: &Rect, area: &Rect, s: f32) -> bool {
    r.top > area.top + 14.0 * s && r.top < area.bottom - 14.0 * s && r.width() > 40.0 * s && r.right > area.left && r.left < area.right
}

/// Meio dela quando está grudada na lateral.
fn wall(r: &Rect, side: i8, s: f32) -> f32 {
    let half = Kind::Grude.size().1 * s / 2.0;
    if side < 0 { r.left - half } else { r.right + half }
}
