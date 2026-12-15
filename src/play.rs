//! Brincadeiras entre dois Clawds (quando se encontram no modo online): pega-pega pelas telas,
//! pedra-papel-tesoura e pula-sela. Como a batalha, o `Play` comanda os dois enquanto dura;
//! entre um passo e outro eles ficam parados normais (`set_script`).

use crate::behavior::{self, Action};
use crate::rng::Rng;
use crate::sim::{self, Desktop, Sim};

/// Quanto dura o pega-pega.
const TAG_MS: u64 = 30_000;
/// Quem foi pego conta antes de sair correndo atrás.
const COUNT_MS: u64 = 1300;
/// Até quanto tempo esperar os dois ficarem em posição.
const APPROACH_MS: u64 = 7000;
/// Segurança: nenhuma brincadeira passa disso.
const MAX_MS: u64 = 60_000;
const LEAPS: u32 = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Game {
    /// Pega-pega: um corre atrás, o outro foge (para outros monitores, para cima das janelas…).
    Tag,
    /// Pedra, papel e tesoura (melhor de três).
    Rps,
    /// Pula-sela: um agacha e o outro pula por cima, revezando, pelo chão afora.
    Leapfrog,
}

impl Game {
    pub const ALL: [Game; 3] = [Game::Tag, Game::Rps, Game::Leapfrog];
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// Indo um até o outro.
    Approach { until: u64 },
    /// Pega-pega: quem está com ele conta.
    Count { until: u64 },
    Chase,
    /// Pedra-papel-tesoura: as mãos balançando, e o resultado.
    Shake { until: u64 },
    /// Uma pausa entre um passo e outro (pula-sela: o pulo em andamento; pedra-papel-tesoura:
    /// antes da próxima rodada).
    Hop { until: u64 },
    /// Acabou: comemoram e liberam.
    Done { until: u64 },
}

pub struct Play {
    pub game: Game,
    phase: Phase,
    rng: Rng,
    started: u64,
    /// Pega-pega: quem está com ele. Pula-sela: quem pula agora.
    it: usize,
    /// Pedra-papel-tesoura: vitórias de cada um e rodadas jogadas.
    pub score: [u32; 2],
    rounds: u32,
    /// Pula-sela: pulos dados e para que lado vão.
    leaps: u32,
    dir: f32,
    /// Pega-pega: quantas vezes alguém foi pego.
    pub tags: u32,
    /// Pega-pega: quantas vezes alguém fugiu pulando (para outro monitor ou uma janela).
    pub hops: u32,
    next: u64,
}

fn pair<'a>(a: &'a mut Sim, b: &'a mut Sim, i: usize) -> (&'a mut Sim, &'a mut Sim) {
    if i == 0 {
        (a, b)
    } else {
        (b, a)
    }
}

fn width(a: &Sim, b: &Sim) -> f32 {
    (a.size().0 + b.size().0) / 2.0
}

/// Distância de meio a meio, em larguras de Clawd. Em chãos diferentes: infinita.
fn gap(a: &Sim, b: &Sim, d: &impl Desktop) -> f32 {
    if !sim::same_floor(a, b, d) {
        return f32::INFINITY;
    }
    (a.center() - b.center()).abs() / width(a, b)
}

fn face(a: &mut Sim, b: &mut Sim) {
    let a_left = a.center() <= b.center();
    a.facing = if a_left { 1 } else { -1 };
    b.facing = -a.facing;
}

impl Play {
    /// Começa a brincadeira: `a` é quem chamou.
    pub fn start(game: Game, a: &mut Sim, b: &mut Sim, d: &impl Desktop, names: (&str, &str), seed: u64, now: u64) -> Play {
        for s in [&mut *a, &mut *b] {
            s.set_script(true, Action::Idle, now);
        }
        let mut play = Play {
            game,
            phase: Phase::Approach { until: now + APPROACH_MS },
            rng: Rng::new(seed),
            started: now,
            it: 0,
            score: [0; 2],
            rounds: 0,
            leaps: 0,
            dir: 1.0,
            tags: 0,
            hops: 0,
            next: 0,
        };
        match game {
            Game::Tag => {
                // quem chamou está com ele: o outro sai correndo
                a.chat(&format!("pega-pega! tá comigo, {}!", names.1), now);
                b.chat("não me pega!", now);
                play.hops += b.escape(a, d, now) as u32;
                a.act(Action::Taunt, now);
                play.phase = Phase::Count { until: now + COUNT_MS + 600 };
            }
            Game::Rps | Game::Leapfrog => {
                let (w, _) = a.size();
                let mid = (a.center() + b.center()) / 2.0;
                let a_left = a.center() <= b.center();
                let half = if game == Game::Rps { w * 0.6 } else { w * 0.55 };
                let (ca, cb) = if a_left { (mid - half, mid + half) } else { (mid + half, mid - half) };
                let (fa, fb) = if a_left { (1, -1) } else { (-1, 1) };
                let line = if game == Game::Rps { format!("pedra, papel e tesoura, {}?", names.1) } else { format!("pula-sela, {}?", names.1) };
                a.approach(d, ca - w / 2.0, fa, Action::Idle, Some(line), now);
                b.approach(d, cb - b.size().0 / 2.0, fb, Action::Idle, Some("bora!".into()), now);
            }
        }
        play
    }

    /// Para (um sumiu, alguém pegou com o mouse, começou uma batalha…).
    pub fn stop(a: &mut Sim, b: &mut Sim, now: u64) {
        a.set_script(false, Action::Idle, now);
        b.set_script(false, Action::Idle, now);
    }

    /// Um quadro. Devolve `true` quando acabou (e os dois já voltaram ao normal).
    pub fn tick(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) -> bool {
        if a.is_away() || b.is_away() || a.dragging() || b.dragging() || now >= self.started + MAX_MS {
            Self::stop(a, b, now);
            return true;
        }
        match self.phase {
            Phase::Done { until } => {
                if now >= until {
                    Self::stop(a, b, now);
                    return true;
                }
            }
            Phase::Approach { until } => {
                let ready = a.settled() && b.settled() && gap(a, b, d) < 1.6;
                if ready || now >= until {
                    if gap(a, b, d) > 2.5 {
                        // não deu para chegar perto (chãos diferentes…): fica para outra vez
                        Self::stop(a, b, now);
                        return true;
                    }
                    face(a, b);
                    match self.game {
                        Game::Rps => self.shake(a, b, now),
                        _ => self.leap_start(a, b, d, now),
                    }
                }
            }
            Phase::Count { until } => {
                if now >= until {
                    let (it, _) = pair(a, b, self.it);
                    it.chat(if self.rng.chance(0.5) { "lá vou eu!" } else { "3… 2… 1… já!" }, now);
                    self.phase = Phase::Chase;
                    self.next = now;
                }
            }
            Phase::Chase => self.chase(a, b, d, now),
            Phase::Shake { until } => {
                if now >= until {
                    self.reveal(a, b, now);
                }
            }
            Phase::Hop { until } => {
                if now >= until && a.settled() && b.settled() {
                    self.leap_next(a, b, d, now);
                }
            }
        }
        false
    }

    fn done(&mut self, now: u64, ms: u64) {
        self.phase = Phase::Done { until: now + ms };
    }

    /* ---------- Pega-pega ---------- */

    fn chase(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) {
        let caught = gap(a, b, d) <= 1.1;
        let (it, run) = pair(a, b, self.it);
        if now >= self.started + TAG_MS && it.settled() && run.settled() {
            it.act(Action::Celebrate, now);
            run.act(Action::Celebrate, now);
            it.chat("cansei! hahaha", now);
            run.chat("foi divertido!", now);
            self.done(now, 2200);
            return;
        }
        if caught && !behavior::airborne(it.action()) && !behavior::airborne(run.action()) {
            // pegou! agora é o outro que corre atrás
            it.chat("tá com você!", now);
            run.act(Action::Taunt, now);
            run.chat(if self.rng.chance(0.5) { "ahh, não!" } else { "agora você vai ver!" }, now);
            self.hops += it.escape(run, d, now) as u32;
            self.it = 1 - self.it;
            self.tags += 1;
            self.phase = Phase::Count { until: now + COUNT_MS };
            return;
        }
        if now < self.next || !it.settled() {
            return;
        }
        // quem foge, parado e com o outro chegando perto, foge de novo
        let near = gap(it, run, d) < 3.0;
        if run.settled() && near && self.rng.chance(0.6) {
            self.hops += run.escape(it, d, now) as u32;
            if self.rng.chance(0.4) {
                run.chat("não me pega!", now);
            }
        }
        it.chase(run, d, now);
        if self.rng.chance(0.25) {
            it.chat("vou te pegar!", now);
        }
        self.next = now + 250;
    }

    /* ---------- Pedra, papel e tesoura ---------- */

    fn shake(&mut self, a: &mut Sim, b: &mut Sim, now: u64) {
        const HANDS: [Action; 3] = [Action::Rock, Action::Paper, Action::Scissors];
        let pick = |rng: &mut Rng| HANDS[((rng.next() * 3.0) as usize).min(2)];
        a.act(pick(&mut self.rng), now);
        b.act(pick(&mut self.rng), now);
        if self.rounds == 0 {
            a.chat("pedra, papel, tesoura!", now);
        } else if self.rng.chance(0.5) {
            b.chat("jo-ken-pô!", now);
        }
        self.rounds += 1;
        // as mãos aparecem depois do balanço; o resultado sai um pouco depois
        self.phase = Phase::Shake { until: now + behavior::RPS_SHAKE_MS + 700 };
    }

    fn reveal(&mut self, a: &mut Sim, b: &mut Sim, now: u64) {
        match behavior::rps_winner(a.action(), b.action()) {
            None => {
                a.chat("empate! de novo!", now);
            }
            Some(first) => {
                let w = if first { 0 } else { 1 };
                self.score[w] += 1;
                let (win, lose) = pair(a, b, w);
                win.chat(if self.score[w] >= 2 { "ganhei!!" } else { "ponto meu!" }, now);
                if self.score[w] >= 2 {
                    win.act(Action::Celebrate, now);
                    lose.act(Action::Look, now);
                    lose.chat("revanche depois!", now);
                    self.done(now, 2200);
                    return;
                }
            }
        }
        if self.rounds >= 5 {
            a.act(Action::Wave, now);
            b.act(Action::Wave, now);
            a.chat("ninguém ganha hoje!", now);
            self.done(now, 1800);
            return;
        }
        self.phase = Phase::Hop { until: now + 900 };
    }

    /* ---------- Pula-sela ---------- */

    /// Vão para o lado com mais espaço; quem está atrás pula primeiro.
    fn leap_start(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) {
        let work = d.work_area(a.center(), a.feet - 1.0);
        let mid = (a.center() + b.center()) / 2.0;
        self.dir = if work.right - mid >= mid - work.left { 1.0 } else { -1.0 };
        // atrás = do lado oposto ao que vão
        self.it = if (a.center() - b.center()) * self.dir < 0.0 { 0 } else { 1 };
        self.leaps = 0;
        self.leap_next(a, b, d, now);
    }

    fn leap_next(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) {
        if self.game == Game::Rps {
            self.shake(a, b, now);
            return;
        }
        if self.leaps >= LEAPS || gap(a, b, d) > 2.0 {
            a.act(Action::Celebrate, now);
            b.act(Action::Celebrate, now);
            a.chat(if self.leaps >= LEAPS { "eeeba!" } else { "ops, cansei" }, now);
            self.done(now, 2000);
            return;
        }
        let (jumper, base) = pair(a, b, self.it);
        let w = width(jumper, base);
        // sem espaço do outro lado: virando para voltar
        let work = d.work_area(base.center(), base.feet - 1.0);
        let land = base.center() + self.dir * w * 0.95;
        if land - w / 2.0 < work.left || land + w / 2.0 > work.right {
            self.dir = -self.dir;
            self.it = 1 - self.it;
            let (jumper, base) = pair(a, b, self.it);
            jumper.chat("volta!", now);
            jumper.facing = self.dir as i8;
            base.facing = self.dir as i8;
            self.phase = Phase::Hop { until: now + 400 };
            return;
        }
        base.facing = self.dir as i8;
        base.act(Action::Duck, now);
        jumper.leapfrog(base, now);
        self.leaps += 1;
        self.it = 1 - self.it;
        self.phase = Phase::Hop { until: now + 650 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;
    use crate::sim::Win;

    struct Desk {
        wins: Vec<Win>,
    }

    const LEFT: Rect = Rect::new(0.0, 0.0, 1920.0, 1040.0);
    const RIGHT: Rect = Rect::new(1920.0, 0.0, 3840.0, 1040.0);

    impl Desktop for Desk {
        fn work_area(&self, x: f32, _y: f32) -> Rect {
            if x >= 1920.0 {
                RIGHT
            } else {
                LEFT
            }
        }
        fn windows(&self) -> &[Win] {
            &self.wins
        }
        fn window_rect(&self, id: u64) -> Option<Rect> {
            self.wins.iter().find(|w| w.id == id).map(|w| w.rect)
        }
        fn is_spot_clear(&self, id: u64, x: f32, y: f32) -> bool {
            for w in &self.wins {
                if w.rect.contains(x, y) {
                    return w.id == id;
                }
            }
            true
        }
        fn cursor(&self) -> (f32, f32) {
            (1800.0, 100.0)
        }
        fn idle_ms(&self) -> u64 {
            0
        }
        fn monitors(&self) -> Vec<Rect> {
            vec![LEFT, RIGHT]
        }
    }

    fn desk() -> Desk {
        Desk { wins: vec![Win { id: 1, rect: Rect::new(200.0, 500.0, 900.0, 900.0), host: 0 }, Win { id: 2, rect: Rect::new(2300.0, 400.0, 3200.0, 800.0), host: 0 }] }
    }

    fn pair_on_floor(d: &Desk, xa: f32, xb: f32) -> (Sim, Sim, u64) {
        let mut a = Sim::new(d, 3.0, 4, 0);
        let mut b = Sim::new(d, 3.0, 9, 0);
        let mut t = 0;
        for _ in 0..100 {
            t += 20;
            a.tick(d, t);
            b.tick(d, t);
        }
        a.come_down(t);
        b.come_down(t);
        for _ in 0..100 {
            t += 20;
            a.tick(d, t);
            b.tick(d, t);
        }
        a.x = xa;
        b.x = xb;
        (a, b, t)
    }

    /// Roda até acabar; devolve o tempo, as ações vistas e os monitores por onde passaram.
    fn run(play: &mut Play, a: &mut Sim, b: &mut Sim, d: &Desk, mut t: u64) -> (u64, Vec<Action>, Vec<Rect>) {
        let (mut seen, mut screens) = (Vec::new(), Vec::new());
        let stop = t + 90_000;
        loop {
            t += 16;
            a.tick(d, t);
            b.tick(d, t);
            sim::together(a, b, d, t);
            for s in [&*a, &*b] {
                if !seen.contains(&s.action()) {
                    seen.push(s.action());
                }
                let m = d.work_area(s.center(), s.feet - 1.0);
                if !screens.contains(&m) {
                    screens.push(m);
                }
                assert!(s.x >= -1.0 && s.x + s.size().0 <= 3841.0 && s.feet <= 1040.5, "saiu da tela");
            }
            if play.tick(a, b, d, t) {
                return (t, seen, screens);
            }
            assert!(t < stop, "não acabou");
        }
    }

    #[test]
    fn tag_runs_around_the_screens_and_ends() {
        let (mut total_tags, mut total_hops, mut two_screens) = (0, 0, 0);
        for seed in 1..12 {
            let d = desk();
            let (mut a, mut b, t) = pair_on_floor(&d, 500.0, 900.0);
            let mut play = Play::start(Game::Tag, &mut a, &mut b, &d, ("Vini", "Ana"), seed, t);
            let (t_end, seen, screens) = run(&mut play, &mut a, &mut b, &d, t);
            assert!((t_end - t) >= TAG_MS && (t_end - t) < MAX_MS + 100, "semente {seed}: {} ms", t_end - t);
            assert!(seen.contains(&Action::Run), "semente {seed}: {seen:?}");
            assert!(!a.fighting() && !b.fighting());
            total_tags += play.tags;
            total_hops += play.hops;
            two_screens += (screens.len() == 2) as u32;
        }
        assert!(total_tags >= 11, "pegou {total_tags} vezes");
        assert!(total_hops >= 5, "pulou {total_hops} vezes");
        assert!(two_screens >= 4, "passou pelos dois monitores em {two_screens} de 11");
    }

    #[test]
    fn rock_paper_scissors_has_a_winner_or_gives_up() {
        let mut wins = 0;
        for seed in 1..20 {
            let d = desk();
            let (mut a, mut b, t) = pair_on_floor(&d, 500.0, 1000.0);
            let mut play = Play::start(Game::Rps, &mut a, &mut b, &d, ("Vini", "Ana"), seed, t);
            let (t_end, seen, _) = run(&mut play, &mut a, &mut b, &d, t);
            assert!(seen.iter().any(|a| matches!(a, Action::Rock | Action::Paper | Action::Scissors)), "{seen:?}");
            assert!(play.rounds >= 2 && play.rounds <= 5);
            assert!(t_end - t < 30_000);
            wins += (play.score.iter().max() == Some(&2)) as u32;
        }
        assert!(wins >= 15, "{wins} de 19 com vencedor");
    }

    #[test]
    fn leapfrog_takes_turns_jumping_over_each_other() {
        let d = desk();
        // perto da parede direita: tem que virar e voltar
        let (mut a, mut b, t) = pair_on_floor(&d, 1500.0, 1700.0);
        let mut play = Play::start(Game::Leapfrog, &mut a, &mut b, &d, ("Vini", "Ana"), 3, t);
        let (start_a, start_b) = (a.x, b.x);
        let (_, seen, _) = run(&mut play, &mut a, &mut b, &d, t);
        assert!(seen.contains(&Action::Vault) && seen.contains(&Action::Duck), "{seen:?}");
        assert_eq!(play.leaps, LEAPS);
        // andaram pelo chão
        assert!((a.x - start_a).abs() > 100.0 || (b.x - start_b).abs() > 100.0);
    }

    #[test]
    fn grabbing_one_stops_the_game() {
        let d = desk();
        let (mut a, mut b, t) = pair_on_floor(&d, 500.0, 900.0);
        let mut play = Play::start(Game::Tag, &mut a, &mut b, &d, ("Vini", "Ana"), 1, t);
        b.grab((b.x + 5.0, b.feet - 5.0), t);
        assert!(play.tick(&mut a, &mut b, &d, t + 16));
        assert!(!a.fighting() && !b.fighting());
    }
}
