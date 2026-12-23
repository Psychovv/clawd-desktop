//! O gravador: guarda como cada vez começou e o que foi apertado (ou o que chegou pela rede), para
//! repetir o melhor lance no fim, e soma os números do resumo.

use super::{Fx, Input, Phase, War, Weapon, STEP_MS};

/// Quanto aparece antes do tiro e depois do último estrago (ms do jogo).
const BEFORE_MS: u64 = 1300;
const AFTER_MS: u64 = 1300;
/// Eliminar alguém vale isto a mais na escolha do melhor lance.
const KILL: i32 = 25;

/// Um instante gravado: as teclas de quem jogou ou, para quem recebe a partida, o jogo que chegou.
#[derive(Clone)]
enum Frame {
    Keys(Input),
    State(Box<str>),
}

/// O que alguém fez numa vez.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feat {
    /// Quem (posição em `War::fighters`) e com o quê.
    pub who: usize,
    pub weapon: Weapon,
    /// Dano no outro time e no próprio.
    pub dealt: i32,
    pub own: i32,
    pub kills: i32,
}

impl Feat {
    fn worth(&self) -> i32 {
        self.dealt + KILL * self.kills - self.own
    }
}

/// Os números da partida.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    /// De cada time: dano no outro, eliminados, tiros e quantos acertaram.
    pub dealt: [i32; 2],
    pub kills: [i32; 2],
    pub shots: [u32; 2],
    pub hits: [u32; 2],
    pub best: Option<Feat>,
    /// O maior estrago no próprio time.
    pub worst: Option<Feat>,
}

/// Um lance guardado.
#[derive(Clone)]
struct Take {
    start: War,
    frames: Vec<Frame>,
    /// Do tiro até o último estrago (posições em `frames`).
    shot: usize,
    last: usize,
}

#[derive(Default)]
pub struct Reel {
    now: Option<Take>,
    turn: u32,
    weapon: Option<Weapon>,
    /// Quem usou (o Escolher o Clawd troca no meio da vez).
    who: usize,
    /// O mapa começou a aprontar: o que vem agora não é obra de quem jogou.
    wild: bool,
    settled: bool,
    seen: u64,
    best: Option<Take>,
    pub stats: Stats,
}

impl Reel {
    /// Antes de cada passo de quem roda o jogo, com as teclas dele.
    pub fn keys(&mut self, war: &War, input: Input) {
        self.look(war);
        self.push(Frame::Keys(input));
    }

    /// Quem recebe a partida: `war` já é o jogo com o que chegou.
    pub fn state(&mut self, war: &War, text: String) {
        let turn = self.turn;
        self.look(war);
        // (o começo da vez já está em `start`)
        if turn == self.turn {
            self.push(Frame::State(text.into()));
        }
    }

    fn push(&mut self, frame: Frame) {
        if let Some(t) = self.now.as_mut().filter(|t| t.frames.len() < 12_000) {
            t.frames.push(frame);
        }
    }

    /// Vê o que mudou. Chamar também quando a guerra acaba.
    pub fn look(&mut self, war: &War) {
        let over = matches!(war.phase, Phase::Over { .. });
        if let Some(t) = self.now.as_mut() {
            let at = t.frames.len();
            if self.weapon.is_none() && (war.phase == Phase::Flying || war.half_done()) {
                (self.weapon, self.who) = (Some(war.weapon), war.active);
                t.shot = at;
                t.last = at;
            }
            self.wild |= self.settled && war.phase == Phase::Flying;
            self.settled |= matches!(war.phase, Phase::Settle { .. });
            let loud = |fx: Fx| matches!(fx, Fx::Boom { .. } | Fx::Damage(_) | Fx::Splash);
            if self.weapon.is_some() && !self.wild && war.effects.iter().any(|e| e.at > self.seen && loud(e.fx)) {
                t.last = at;
            }
        }
        self.seen = war.now;
        if over || war.turn != self.turn {
            self.wrap(war);
        }
        if !over && war.turn != self.turn {
            self.turn = war.turn;
            (self.weapon, self.wild, self.settled) = (None, false, false);
            self.now = Some(Take { start: war.clone(), frames: Vec::new(), shot: 0, last: 0 });
        }
    }

    /// A vez acabou: faz as contas e guarda, se foi a melhor.
    fn wrap(&mut self, war: &War) {
        let Some(take) = self.now.take() else { return };
        let who = if self.weapon.is_some() { self.who } else { take.start.active };
        let team = take.start.acting().team;
        let mut feat = Feat { who, weapon: self.weapon.unwrap_or(Weapon::Bazooka), dealt: 0, own: 0, kills: 0 };
        for (a, b) in take.start.fighters.iter().zip(&war.fighters).filter(|(a, _)| a.alive) {
            // a maré levou quem estava parado: não é obra de ninguém
            if !b.alive && a.y >= war.world.sea - 4.0 && (a.x - b.x).abs() < 1.0 {
                continue;
            }
            let lost = (a.hp - b.hp).max(0);
            if a.team == team {
                feat.own += lost;
            } else {
                feat.dealt += lost;
                feat.kills += i32::from(!b.alive);
            }
        }
        let s = &mut self.stats;
        s.dealt[team] += feat.dealt;
        s.kills[team] += feat.kills;
        if self.weapon.is_some_and(|w| !matches!(w, Weapon::Teleport | Weapon::Mine)) {
            s.shots[team] += 1;
            s.hits[team] += u32::from(feat.dealt > 0);
        }
        if feat.own > s.worst.map_or(0, |w| w.own) {
            s.worst = Some(feat);
        }
        if self.weapon.is_some() && feat.dealt > 0 && s.best.is_none_or(|b| feat.worth() > b.worth()) {
            s.best = Some(feat);
            self.best = Some(take);
        }
    }

    /// O melhor lance, pronto para passar de novo.
    pub fn play(&self) -> Option<Play> {
        let take = self.best.clone()?;
        let span = |f: &Frame| if matches!(f, Frame::Keys(_)) { STEP_MS } else { 32 };
        let each = take.frames.first().map(span)?;
        let from = take.shot.saturating_sub((BEFORE_MS / each) as usize);
        let end = (take.last + (AFTER_MS / each) as usize).min(take.frames.len());
        let mut play = Play { war: take.start, frames: take.frames, at: 0, end, clock: 0.0 };
        while play.at < from {
            play.advance();
        }
        play.war.effects.clear();
        play.war.dirty.clear();
        play.clock = play.war.now as f32;
        Some(play)
    }
}

/// O lance passando de novo.
pub struct Play {
    pub war: War,
    frames: Vec<Frame>,
    at: usize,
    end: usize,
    /// Relógio do replay, na velocidade dele.
    clock: f32,
}

impl Play {
    fn advance(&mut self) {
        match &self.frames[self.at] {
            Frame::Keys(k) => self.war.step(*k),
            Frame::State(text) => {
                if let Ok(v) = serde_json::from_str(text) {
                    let _ = crate::warnet::apply(&mut self.war, &v);
                }
            }
        }
        self.at += 1;
    }

    /// Passaram `ms` do jogo. `false`: acabou.
    pub fn run(&mut self, ms: f32) -> bool {
        self.clock += ms;
        while self.at < self.end && (self.war.now as f32) < self.clock {
            self.advance();
        }
        self.at < self.end
    }

    #[cfg(test)]
    pub fn whole(&mut self) {
        while self.at < self.end {
            self.advance();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::war::{Bot, Level};
    use crate::warmap::Map;

    fn frozen(war: &War) -> Vec<(i32, i32, i32, bool)> {
        war.fighters.iter().map(|f| (f.x as i32, f.y as i32, f.hp, f.alive)).collect()
    }

    /// Uma partida inteira, dos dois lados: o resumo fecha com o que aconteceu, e o replay repete o
    /// melhor lance igualzinho.
    #[test]
    fn the_best_move_comes_back_the_same_on_both_sides() {
        for (map, seed) in [(Map::Isles, 7), (Map::Office, 12)] {
            let (mut host, mut guest) = (War::new(map, seed), War::new(map, seed));
            let (mut a, mut b) = (Reel::default(), Reel::default());
            let mut bot = Bot::new(Level::Normal, seed);
            // (o jogo no fim do melhor lance, para comparar)
            let mut after = Vec::new();
            while !matches!(host.phase, Phase::Over { .. }) {
                for _ in 0..2 {
                    let input = bot.input(&host);
                    let old = a.stats.best;
                    let was = frozen(&host);
                    a.keys(&host, input);
                    if a.stats.best != old {
                        after = was;
                    }
                    host.step(input);
                }
                let text = crate::warnet::state_json(&host, guest.holes.len()).to_string();
                crate::warnet::apply(&mut guest, &serde_json::from_str(&text).unwrap()).unwrap();
                b.state(&guest, text);
            }
            a.look(&host);
            b.look(&guest);
            assert_eq!(a.stats.shots, b.stats.shots);
            assert_eq!(a.stats.dealt, b.stats.dealt);
            assert_eq!((a.stats.best, a.stats.worst), (b.stats.best, b.stats.worst));
            let s = &a.stats;
            let winner = if host.alive(0) > 0 { 0 } else { 1 };
            // (mais de 300 só com vida de caixa)
            assert!(s.kills[winner] <= 3 && s.dealt[winner] <= 400 && s.dealt[winner] > 100, "{s:?}");
            assert!(s.hits.iter().zip(&s.shots).all(|(h, n)| h <= n) && s.shots[0] > 2);
            let best = s.best.unwrap();
            for reel in [&a, &b] {
                let mut play = reel.play().unwrap();
                let before: i32 = play.war.fighters.iter().filter(|f| f.team != play.war.fighters[best.who].team).map(|f| f.hp).sum();
                assert_eq!(play.war.active, best.who);
                assert!(play.war.shells.is_empty(), "começa antes do tiro");
                assert!(play.run(100.0));
                play.whole();
                let end: i32 = play.war.fighters.iter().filter(|f| f.team != play.war.fighters[best.who].team).map(|f| f.hp).sum();
                assert!(before - end > 0 && before - end <= best.dealt, "{before} {end} {best:?}");
                if !after.is_empty() && best.kills == 0 {
                    assert_eq!(before - end, best.dealt);
                }
            }
        }
    }

    #[test]
    fn nothing_happened_nothing_to_show() {
        let mut war = War::new(Map::Moon, 3);
        let mut reel = Reel::default();
        for _ in 0..200 {
            reel.keys(&war, Input::default());
            war.step(Input::default());
        }
        war.forfeit(1);
        reel.look(&war);
        assert!(reel.play().is_none() && reel.stats == Stats::default());
    }
}
