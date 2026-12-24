//! A invasão: de vez em quando umas criaturinhas sobem pelas janelas e o Clawd luta com elas (e
//! você ajuda clicando). Vem em ondas curtas, e a cada três aparece o Rei Grude. Tudo inofensivo:
//! não mexe em janela nenhuma, e o que o Gatuno leva sempre volta.
//!
//! Aqui fica a regra do jogo, sem Windows: o `Invasion` conta as ondas, junta o que as criaturas
//! (`critter`, `king`) e o Clawd (`hero`) fazem e diz o que desenhar (`pieces`) e o que contar
//! para o app (`Event`). Quando pode começar fica em `when`; o desenho, em `draw`.

pub mod critter;
pub mod draw;
mod hero;
mod king;
#[cfg(test)]
mod tests;
pub mod when;

use crate::behavior::{self, Action};
use crate::geom::Rect;
use crate::rng::Rng;
use crate::sim::{Desktop, Sim};
use critter::{Critter, Mood};
use draw::{Piece, What};
use hero::Hero;

/// Quantas criaturas ao mesmo tempo, no máximo (cada uma é uma janelinha).
pub const MAX_ALIVE: usize = 6;
/// De quantas em quantas ondas vem o chefe.
pub const BOSS_EVERY: u32 = 3;
/// Depois disso não começa onda nova; e aqui as que sobraram cansam e vão embora.
const LAST_CALL_MS: u64 = 92_000;
const MAX_MS: u64 = 120_000;
/// O susto antes da primeira onda e o respiro entre uma e outra.
const WARN_MS: u64 = 1900;
const REST_MS: u64 = 1700;
/// Tonto no chão, com elas rindo; e a comemoração.
const BEATEN_MS: u64 = 4600;
const WIN_MS: u64 = 1800;
/// A fumacinha de quem some.
pub const PUFF_MS: u64 = 320;
/// O que o Gatuno deixou cair voando de volta para o Clawd.
const LOOSE_MS: u64 = 650;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Gosma de um olho só: escala a lateral das janelas e pula lá de cima.
    Grude,
    /// Morceguinho: fica rondando no alto e dá rasante.
    Zunzum,
    /// Corre de um lado para o outro na barra de tarefas, atropelando.
    Corisco,
    /// Mascarado: bate a carteira (ou o biscoito) e foge.
    Gatuno,
    /// O chefe.
    King,
}

impl Kind {
    pub const COMMON: [Kind; 4] = [Kind::Grude, Kind::Zunzum, Kind::Corisco, Kind::Gatuno];

    /// Tamanho em pixels do sprite.
    pub fn size(self) -> (f32, f32) {
        match self {
            Kind::Grude => (11.0, 9.0),
            Kind::Zunzum => (15.0, 9.0),
            Kind::Corisco => (12.0, 11.0),
            Kind::Gatuno => (11.0, 11.0),
            Kind::King => (26.0, 21.0),
        }
    }

    fn hp(self) -> i32 {
        match self {
            Kind::Grude | Kind::Gatuno => 2,
            Kind::Zunzum | Kind::Corisco => 1,
            Kind::King => 16,
        }
    }
}

/// O que o Gatuno leva. É tudo de mentira: a coleção do config nem é tocada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loot {
    /// Um biscoito que está na tela (o número é de quem chamou: o app usa a janela dele).
    Cookie(u64),
    /// Uma coisinha da coleção (posição em `toys::ITEMS`).
    Item(u8),
    /// Coleção vazia e nenhum biscoito na tela: um que o Clawd tinha guardado.
    Snack,
}

/// O que está em volta, a cada passo.
#[derive(Clone, Debug, Default)]
pub struct Around {
    /// Biscoitos parados na tela: número, meio e linha de baixo.
    pub cookies: Vec<(u64, f32, f32)>,
    /// O que ele tem na coleção (posições em `toys::ITEMS`).
    pub pocket: Vec<u8>,
    /// Você está digitando sem parar: ninguém novo aparece enquanto isso.
    pub typing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Começou a onda (e se é de chefe).
    Wave { n: u32, boss: bool },
    /// Acabou a onda: venceram.
    Cleared(u32),
    /// Bateu numa criatura (`click`: foi você, e quantos cliques certos seguidos).
    Struck { click: Option<u32> },
    Down(Kind),
    /// Bateram nele.
    Hurt,
    Stole(Loot),
    /// Devolveu (ou deixou cair, ou desistiu): onde estava.
    Back { loot: Loot, x: f32, y: f32 },
    /// O rei caiu no chão com tudo.
    Quake,
    /// Acabou: quantas ondas venceram e se ele caiu tonto.
    Over { waves: u32, beaten: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// O barulho estranho antes de começar.
    Warn { until: u64 },
    Wave,
    Rest { until: u64 },
    /// Tonto no chão: elas riem e vão embora.
    Beaten { until: u64 },
    Win { until: u64 },
    /// Só falta a fumacinha.
    Off { until: u64 },
}

/// Cuspe do rei.
#[derive(Clone, Copy, Debug)]
struct Shot {
    id: u32,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
}

/// Efeito solto: onde a onda do pisão passa, onde ele vai cair.
#[derive(Clone, Copy, Debug)]
struct Mark {
    id: u32,
    what: What,
    x: f32,
    y: f32,
    born: u64,
    until: u64,
}

/// O que o Gatuno largou, voando de volta.
#[derive(Clone, Copy, Debug)]
struct Loose {
    id: u32,
    loot: Loot,
    from: (f32, f32),
    born: u64,
}

/// O que uma criatura fez neste passo.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Cue {
    /// Encostou nele para bater.
    Bump { who: u32, damage: f32 },
    Steal { who: u32, loot: Loot },
    /// Sumiu com o que levava.
    Escape { who: u32 },
    /// O rei: avisa onde vai cair, cai, cospe, chama ajuda.
    Target { x: f32, y: f32, until: u64 },
    Quake { x: f32, y: f32 },
    Spit { x: f32, y: f32, to: f32 },
    Call { x: f32 },
}

/// O que as criaturas sabem do Clawd.
#[derive(Clone, Copy, Debug)]
struct Prey {
    x: f32,
    feet: f32,
    w: f32,
    h: f32,
    /// Dá para bater nele agora.
    open: bool,
}

impl Prey {
    fn of(sim: &Sim, open: bool) -> Prey {
        let (w, h) = sim.size();
        // o corpo, sem a sobra do desenho
        Prey { x: sim.center(), feet: sim.feet, w: w * 0.6, h: h * 0.62, open }
    }

    fn body(&self) -> Rect {
        Rect::new(self.x - self.w / 2.0, self.feet - self.h, self.x + self.w / 2.0, self.feet)
    }
}

fn touching(a: &Rect, b: &Rect) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

pub struct Invasion {
    pub critters: Vec<Critter>,
    hero: Hero,
    shots: Vec<Shot>,
    marks: Vec<Mark>,
    loose: Vec<Loose>,
    phase: Phase,
    /// A onda de agora e quantas já venceu.
    wave: u32,
    cleared: u32,
    /// Quem ainda vem nesta onda, e quando.
    queue: Vec<(u64, Kind)>,
    events: Vec<Event>,
    rng: Rng,
    next_id: u32,
    started: u64,
    now: u64,
    scale: f32,
    /// Cliques certos seguidos (para o som subir) e o último.
    combo: (u32, u64),
    beaten: bool,
}

impl Invasion {
    pub fn start(sim: &mut Sim, seed: u64, now: u64) -> Invasion {
        sim.set_script(true, Action::Guard, now);
        sim.hp = Some(1.0);
        if !behavior::airborne(sim.action()) {
            sim.act(Action::Look, now);
        }
        sim.chat("ué… que barulho é esse?", now);
        Invasion {
            critters: Vec::new(),
            hero: Hero::new(now),
            shots: Vec::new(),
            marks: Vec::new(),
            loose: Vec::new(),
            phase: Phase::Warn { until: now + WARN_MS },
            wave: 0,
            cleared: 0,
            queue: Vec::new(),
            events: Vec::new(),
            rng: Rng::new(seed),
            next_id: 1,
            started: now,
            now,
            scale: sim.scale,
            combo: (0, 0),
            beaten: false,
        }
    }

    /// Acabou de vez: dá para fechar as janelinhas.
    pub fn done(&self) -> bool {
        matches!(self.phase, Phase::Off { until } if self.now >= until)
    }

    /// Já está indo embora (acabou ou foi interrompida).
    pub fn leaving(&self) -> bool {
        matches!(self.phase, Phase::Off { .. })
    }

    fn id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    /// Um passo de tudo. O `sim` já deu o passo dele.
    pub fn tick(&mut self, sim: &mut Sim, d: &impl Desktop, around: &Around, now: u64) -> Vec<Event> {
        let dt = (now.saturating_sub(self.now) as f32).min(60.0);
        self.now = now;
        self.scale = sim.scale;
        if self.leaving() {
            self.critters.retain(|c| now < c.since + PUFF_MS);
            return std::mem::take(&mut self.events);
        }
        self.flow(sim, d, around, now);
        if self.leaving() {
            return std::mem::take(&mut self.events);
        }
        self.creatures(sim, d, around, now, dt);
        self.fly_shots(sim, d, now, dt);
        if matches!(self.phase, Phase::Wave | Phase::Rest { .. }) {
            let king = self.critters.iter().any(|c| c.kind == Kind::King);
            self.hero.tick(sim, &mut self.critters, &self.marks, king, d, &mut self.rng, now, &mut self.events);
        }
        self.bury(now);
        self.bring_back(sim, now);
        self.marks.retain(|m| now < m.until);
        sim.hp = (self.hero.hp > 0.0).then_some(self.hero.hp / hero::MAX_HP);
        std::mem::take(&mut self.events)
    }

    /// Ondas, respiros e o fim.
    fn flow(&mut self, sim: &mut Sim, d: &impl Desktop, around: &Around, now: u64) {
        let age = now.saturating_sub(self.started);
        match self.phase {
            Phase::Warn { until } | Phase::Rest { until } => {
                if age >= LAST_CALL_MS {
                    self.win(sim, now);
                } else if now >= until && !around.typing {
                    self.next_wave(sim, now);
                }
            }
            Phase::Wave => {
                if self.hero.hp <= 0.0 {
                    self.fall_down(sim, now);
                    return;
                }
                if age >= MAX_MS {
                    // cansaram de apanhar: o que faltou desta onda não conta
                    sim.chat("isso! corram!", now);
                    self.win(sim, now);
                    return;
                }
                let alive = self.critters.iter().filter(|c| c.alive()).count();
                if let Some(i) = self.queue.iter().position(|q| now >= q.0) {
                    if !around.typing && alive < MAX_ALIVE {
                        let (_, kind) = self.queue.remove(i);
                        self.spawn(kind, None, sim, d, now);
                    }
                } else if self.queue.is_empty() && alive == 0 {
                    self.cleared = self.wave;
                    self.events.push(Event::Cleared(self.wave));
                    self.hero.breathe();
                    self.phase = Phase::Rest { until: now + REST_MS };
                    if sim.settled() {
                        sim.act(if self.rng.chance(0.5) { Action::Celebrate } else { Action::Taunt }, now);
                    }
                    let line = if is_boss(self.wave) { "o rei caiu!! 👑" } else { ["fácil!", "mais alguém?", "e não voltem!", "ufa…"][(self.rng.next() * 3.99) as usize] };
                    sim.chat(line, now);
                }
            }
            Phase::Beaten { until } => {
                if !sim.dragging() && !behavior::airborne(sim.action()) && sim.action() != Action::Dizzy && now + 900 < until {
                    sim.act(Action::Dizzy, now);
                }
                if now >= until {
                    self.finish(sim, now);
                    sim.chat("da próxima vocês vão ver…", now);
                }
            }
            Phase::Win { until } => {
                if now >= until {
                    self.finish(sim, now);
                }
            }
            Phase::Off { .. } => {}
        }
    }

    fn next_wave(&mut self, sim: &mut Sim, now: u64) {
        self.wave += 1;
        let n = self.wave;
        let boss = is_boss(n);
        self.queue = lineup(n, &mut self.rng).into_iter().map(|(at, k)| (now + at, k)).collect();
        self.phase = Phase::Wave;
        self.events.push(Event::Wave { n, boss });
        let line = match n {
            _ if boss => "é o Rei Grude!! 👑".to_string(),
            1 => "invasão!! 👾 me ajuda clicando!".to_string(),
            _ => format!("onda {n}!"),
        };
        sim.chat(&line, now);
    }

    /// Mais uma criatura, no monitor onde o Clawd está (`at`: chamada pelo rei, ali perto).
    fn spawn(&mut self, kind: Kind, at: Option<f32>, sim: &Sim, d: &impl Desktop, now: u64) {
        let (_, h) = sim.size();
        let area = d.work_area(sim.center(), sim.feet - h / 2.0);
        let id = self.id();
        let mut c = Critter::enter(id, kind, &area, sim.center(), at, self.scale, &mut self.rng, now);
        if kind == Kind::King {
            // cada volta do rei é um pouco mais dura
            c.max += 6 * (self.wave / BOSS_EVERY).saturating_sub(1) as i32;
            c.hp = c.max;
        }
        self.critters.push(c);
    }

    fn creatures(&mut self, sim: &mut Sim, d: &impl Desktop, around: &Around, now: u64, dt: f32) {
        let prey = Prey::of(sim, self.hero.open(sim, now) && matches!(self.phase, Phase::Wave | Phase::Rest { .. }));
        let mut cues = Vec::new();
        for c in self.critters.iter_mut() {
            c.step(&critter::Scene { d, prey, around, now, dt, s: self.scale }, &mut self.rng, &mut cues);
        }
        for cue in cues {
            match cue {
                Cue::Bump { who, damage } => {
                    let Some(x) = self.critters.iter().find(|c| c.id == who).map(|c| c.x) else { continue };
                    self.hero.take(sim, damage, x, &mut self.rng, now, &mut self.events);
                }
                Cue::Steal { who, loot } => {
                    // outro já levou este mesmo: fica com um biscoito guardado
                    let taken = |l: &Loot| self.critters.iter().any(|c| c.loot == Some(*l)) || self.loose.iter().any(|x| x.loot == *l);
                    let loot = if taken(&loot) { Loot::Snack } else { loot };
                    if let Some(c) = self.critters.iter_mut().find(|c| c.id == who) {
                        c.loot = Some(loot);
                        self.events.push(Event::Stole(loot));
                        sim.chat(
                            match loot {
                                Loot::Item(_) => "ei! isso é da minha coleção!",
                                _ => "meu biscoito!! 🍪",
                            },
                            now,
                        );
                    }
                }
                Cue::Escape { who } => {
                    if let Some(c) = self.critters.iter_mut().find(|c| c.id == who) {
                        c.vanish(now);
                        if let Some(loot) = c.loot.take() {
                            // na pressa, deixou cair
                            let (from, id) = ((c.x, c.y), self.next_id + 1);
                            self.next_id = id;
                            self.loose.push(Loose { id, loot, from, born: now });
                            sim.chat("deixou cair, bobão!", now);
                        }
                    }
                }
                Cue::Target { x, y, until } => {
                    let id = self.id();
                    self.marks.push(Mark { id, what: What::Shadow, x, y, born: now, until });
                }
                Cue::Quake { x, y } => {
                    let id = self.id();
                    self.marks.push(Mark { id, what: What::Ring, x, y, born: now, until: now + king::RING_MS });
                    self.events.push(Event::Quake);
                    let near = (prey.x - x).abs() < king::REACH * self.scale && (prey.feet - y).abs() < 3.0 * self.scale;
                    if near && prey.open {
                        self.hero.take(sim, king::STOMP, x, &mut self.rng, now, &mut self.events);
                    }
                }
                Cue::Spit { x, y, to } => {
                    let g = critter::gravity(self.scale);
                    let t = 620.0 + (to - x).abs() * 0.5;
                    let id = self.id();
                    self.shots.push(Shot { id, x, y, vx: (to - x) / t, vy: (prey.feet - y) / t - g * t / 2.0 });
                }
                Cue::Call { x } => {
                    if self.critters.iter().filter(|c| c.alive()).count() < MAX_ALIVE {
                        let kind = Kind::COMMON[(self.rng.next() * 2.99) as usize];
                        self.spawn(kind, Some(x), sim, d, now);
                    }
                }
            }
        }
    }

    fn fly_shots(&mut self, sim: &mut Sim, d: &impl Desktop, now: u64, dt: f32) {
        let s = self.scale;
        let g = critter::gravity(s);
        let prey = Prey::of(sim, self.hero.open(sim, now) && self.phase == Phase::Wave);
        let (body, r) = (prey.body(), 2.0 * s);
        let mut hit = Vec::new();
        self.shots.retain_mut(|b| {
            b.vy += g * dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            let here = Rect::new(b.x - r, b.y - 2.0 * r, b.x + r, b.y);
            if prey.open && touching(&here, &body) {
                hit.push(b.x - b.vx);
                return false;
            }
            b.y < d.work_area(b.x, b.y - 2.0).bottom
        });
        for x in hit {
            self.hero.take(sim, king::SPIT, x, &mut self.rng, now, &mut self.events);
        }
    }

    /// Quem apanhou demais vira fumaça; o que ele levava volta voando.
    fn bury(&mut self, now: u64) {
        let mut dropped = Vec::new();
        for c in self.critters.iter_mut().filter(|c| c.hp <= 0 && c.mood != Mood::Puff) {
            self.events.push(Event::Down(c.kind));
            c.vanish(now);
            if c.kind == Kind::King {
                // sem o rei, os outros somem de medo
                self.queue.clear();
            }
        }
        let fled = self.events.contains(&Event::Down(Kind::King));
        for c in self.critters.iter_mut().filter(|c| c.alive() && fled) {
            c.vanish(now);
        }
        // quem sumiu por outro motivo (fugiu rindo, acabou o tempo) também larga o que levava
        for c in self.critters.iter_mut().filter(|c| !c.alive()) {
            dropped.extend(c.loot.take().map(|loot| (loot, (c.x, c.y))));
        }
        for (loot, from) in dropped {
            let id = self.id();
            self.loose.push(Loose { id, loot, from, born: now });
        }
        self.critters.retain(|c| c.mood != Mood::Puff || now < c.since + PUFF_MS);
    }

    fn bring_back(&mut self, sim: &mut Sim, now: u64) {
        let (x, y) = (sim.center(), sim.feet);
        let mut back = Vec::new();
        self.loose.retain(|l| {
            // o biscoito cai ali mesmo; o resto volta para o bolso dele
            let home = matches!(l.loot, Loot::Cookie(_)) || now >= l.born + LOOSE_MS;
            if home {
                back.push(*l);
            }
            !home
        });
        for l in back {
            let (x, y) = if matches!(l.loot, Loot::Cookie(_)) { l.from } else { (x, y) };
            self.events.push(Event::Back { loot: l.loot, x, y });
            if !matches!(self.phase, Phase::Beaten { .. }) {
                sim.chat("devolve isso aqui!", now);
            }
        }
    }

    /// Tudo que estava com elas volta, sem espera.
    fn give_back(&mut self) {
        for c in self.critters.iter_mut() {
            if let Some(loot) = c.loot.take() {
                self.events.push(Event::Back { loot, x: c.x, y: c.y });
            }
        }
        for l in std::mem::take(&mut self.loose) {
            self.events.push(Event::Back { loot: l.loot, x: l.from.0, y: l.from.1 });
        }
    }

    /// Apanhou demais: cai tonto e elas riem.
    fn fall_down(&mut self, sim: &mut Sim, now: u64) {
        self.beaten = true;
        self.queue.clear();
        self.shots.clear();
        self.phase = Phase::Beaten { until: now + BEATEN_MS };
        for (i, c) in self.critters.iter_mut().enumerate() {
            c.laugh(now + 120 * i as u64);
        }
        sim.chat("ai… tá tudo rodando… 💫", now);
        if !behavior::airborne(sim.action()) {
            let away = if self.hero.hit_from <= sim.center() { 1.0 } else { -1.0 };
            sim.knock(away * 0.12 * sim.scale, -0.22 * sim.scale, now);
        }
    }

    fn win(&mut self, sim: &mut Sim, now: u64) {
        self.queue.clear();
        self.shots.clear();
        for c in self.critters.iter_mut().filter(|c| c.alive()) {
            c.vanish(now);
        }
        self.phase = Phase::Win { until: now + WIN_MS };
        if !behavior::airborne(sim.action()) {
            sim.act(Action::Celebrate, now);
        }
        let line = match self.cleared {
            0 => "desistiram? 🤔".to_string(),
            1 => "segurei 1 onda! 🛡️".to_string(),
            n => format!("segurei {n} ondas! 🛡️"),
        };
        sim.chat(&line, now);
    }

    fn finish(&mut self, sim: &mut Sim, now: u64) {
        self.leave(sim, now);
        self.events.push(Event::Over { waves: self.cleared, beaten: self.beaten });
    }

    /// Todo mundo some e o Clawd volta à vida dele.
    fn leave(&mut self, sim: &mut Sim, now: u64) {
        self.now = self.now.max(now);
        self.give_back();
        self.queue.clear();
        self.shots.clear();
        self.marks.clear();
        for c in self.critters.iter_mut().filter(|c| c.alive()) {
            c.vanish(now);
        }
        self.phase = Phase::Off { until: now + PUFF_MS };
        // num duelo quem manda nele é o duelo: não encosta
        if !sim.puppet() {
            sim.set_script(false, Action::Idle, now);
        }
    }

    /// Interrompida (você parou, reunião, lembrete…): vão embora na hora. Devolve o que falta
    /// contar, porque depois disso o app pode jogar tudo fora sem dar mais nenhum passo.
    pub fn call_off(&mut self, sim: &mut Sim, now: u64) -> Vec<Event> {
        if !self.leaving() {
            self.finish(sim, now);
        }
        std::mem::take(&mut self.events)
    }

    /// Você clicou na pecinha `id`. Devolve se era uma criatura que ainda apanha.
    pub fn click(&mut self, id: u32, sim: &mut Sim, now: u64) -> bool {
        if !matches!(self.phase, Phase::Wave | Phase::Rest { .. }) {
            return false;
        }
        let s = self.scale;
        let from = sim.center();
        let Some(c) = self.critters.iter_mut().find(|c| c.id == id && c.alive()) else { return false };
        if !c.strike(1, if c.x >= from { 1.0 } else { -1.0 }, s, now) {
            return true;
        }
        self.combo = (if now < self.combo.1 + 2500 { self.combo.0 + 1 } else { 1 }, now);
        self.events.push(Event::Struck { click: Some(self.combo.0) });
        if self.combo.0.is_multiple_of(5) && self.rng.chance(0.6) {
            sim.chat(["valeu!", "boa mira!", "que dupla!"][(self.rng.next() * 2.99) as usize], now);
        }
        true
    }

    /// Tudo que tem que aparecer agora, de baixo para cima.
    pub fn pieces(&self) -> Vec<Piece> {
        let (s, now) = (self.scale, self.now);
        let mut out = Vec::new();
        for m in &self.marks {
            out.push(Piece::at(m.id, m.what, m.x, m.y, now.saturating_sub(m.born), s));
        }
        for c in &self.critters {
            out.extend(c.pieces(now, s));
        }
        for b in &self.shots {
            out.push(Piece::at(b.id, What::Goo, b.x, b.y, now, s));
        }
        for l in &self.loose {
            // sobe num arco até ele
            let q = (now.saturating_sub(l.born) as f32 / LOOSE_MS as f32).min(1.0);
            let (hx, hy) = self.hero.at;
            let x = l.from.0 + (hx - l.from.0) * q;
            let y = l.from.1 + (hy - 6.0 * s - l.from.1) * q - (q * std::f32::consts::PI).sin() * 22.0 * s;
            out.push(Piece::at(l.id, What::Loot(l.loot), x, y, now, s));
        }
        out
    }
}

fn is_boss(n: u32) -> bool {
    n > 0 && n.is_multiple_of(BOSS_EVERY)
}

/// Quem vem na onda `n`, e quanto depois do começo cada um aparece.
fn lineup(n: u32, rng: &mut Rng) -> Vec<(u64, Kind)> {
    let mut kinds = match n {
        // as duas primeiras apresentam todo mundo
        1 => vec![Kind::Grude, Kind::Corisco],
        2 => vec![Kind::Gatuno, Kind::Zunzum, Kind::Grude],
        _ if is_boss(n) => vec![Kind::King],
        _ => Vec::new(),
    };
    let want = if is_boss(n) { 1 + (n / BOSS_EVERY) as usize } else { (2 + n as usize / 2).min(MAX_ALIVE) };
    while kinds.len() < want.min(MAX_ALIVE) {
        let k = Kind::COMMON[(rng.next() * 3.99) as usize];
        // dois ladrões de uma vez é confusão demais
        if k != Kind::Gatuno || !kinds.contains(&k) {
            kinds.push(k);
        }
    }
    let gap = if is_boss(n) { 4200 } else { 900 };
    kinds.into_iter().enumerate().map(|(i, k)| (i as u64 * gap + (rng.next() * 400.0) as u64, k)).collect()
}
