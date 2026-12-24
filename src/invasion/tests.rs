use super::critter::On;
use super::when::{Signs, Surprise};
use super::*;
use crate::sim::Win;
use std::cell::Cell;

/// Desktop de mentira: um ou dois monitores e janelas que dá para mexer no meio.
struct Desk {
    mons: Vec<Rect>,
    wins: Vec<Win>,
    cursor: Cell<(f32, f32)>,
}

impl Desktop for Desk {
    fn work_area(&self, x: f32, _: f32) -> Rect {
        let far = |m: &Rect| (m.left - x).max(x - m.right).max(0.0);
        *self.mons.iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap()
    }
    fn windows(&self) -> &[Win] {
        &self.wins
    }
    fn window_rect(&self, id: u64) -> Option<Rect> {
        self.wins.iter().find(|w| w.id == id).map(|w| w.rect)
    }
    fn is_spot_clear(&self, id: u64, x: f32, y: f32) -> bool {
        self.wins.iter().find(|w| w.rect.contains(x, y)).is_none_or(|w| w.id == id)
    }
    fn cursor(&self) -> (f32, f32) {
        self.cursor.get()
    }
    fn idle_ms(&self) -> u64 {
        0
    }
    fn monitors(&self) -> Vec<Rect> {
        self.mons.clone()
    }
}

const S: f32 = 3.0;

fn desk() -> Desk {
    let win = |id, l, t, r, b| Win { id, rect: Rect::new(l, t, r, b), host: 0 };
    Desk { mons: vec![Rect::new(0.0, 0.0, 1920.0, 1040.0)], wins: vec![win(7, 420.0, 560.0, 1100.0, 1040.0), win(8, 1250.0, 640.0, 1700.0, 900.0)], cursor: Cell::new((1800.0, 60.0)) }
}

struct Game {
    d: Desk,
    sim: Sim,
    inv: Invasion,
    around: Around,
    t: u64,
    log: Vec<(u64, Event)>,
}

impl Game {
    fn new(d: Desk, seed: u64) -> Game {
        Game::sized(d, seed, S)
    }

    fn sized(d: Desk, seed: u64, scale: f32) -> Game {
        let mut sim = Sim::new(&d, scale, seed, 0);
        let mut t = 0;
        for _ in 0..60 {
            t += 16;
            sim.tick(&d, t);
        }
        let inv = Invasion::start(&mut sim, seed, t);
        Game { d, sim, inv, around: Around::default(), t, log: Vec::new() }
    }

    fn step(&mut self) {
        self.t += 16;
        self.sim.tick(&self.d, self.t);
        let got = self.inv.tick(&mut self.sim, &self.d, &self.around, self.t);
        self.log.extend(got.into_iter().map(|e| (self.t, e)));
        assert!(self.inv.critters.len() <= MAX_ALIVE, "criatura demais: {}", self.inv.critters.len());
        for p in self.inv.pieces() {
            assert!(p.x.is_finite() && p.y.is_finite(), "{p:?}");
        }
    }

    /// Roda até `stop` dizer que chega (ou `ms` passarem). Devolve se chegou.
    fn until(&mut self, ms: u64, mut stop: impl FnMut(&Game) -> bool) -> bool {
        let end = self.t + ms;
        while self.t < end {
            self.step();
            if stop(self) {
                return true;
            }
        }
        false
    }

    /// Só essa criatura, sem onda nenhuma chegando, com o Clawd parado longe se `quiet`.
    fn only(&mut self, kind: Kind, at: Option<f32>) -> u32 {
        self.inv.critters.clear();
        self.inv.queue = vec![(u64::MAX, Kind::Grude)];
        self.inv.phase = Phase::Wave;
        self.inv.wave = self.inv.wave.max(1);
        self.inv.spawn(kind, at, &self.sim, &self.d, self.t);
        let c = self.inv.critters.last_mut().unwrap();
        c.id
    }

    fn get(&self, id: u32) -> Option<&Critter> {
        self.inv.critters.iter().find(|c| c.id == id)
    }

    /// Clawd fora da briga: no colo do mouse, longe de tudo.
    fn hold(&mut self, x: f32, y: f32) {
        self.sim.grab((self.sim.center(), self.sim.feet), self.t);
        self.d.cursor.set((x, y));
    }

    fn count(&self, f: impl Fn(&Event) -> bool) -> usize {
        self.log.iter().filter(|(_, e)| f(e)).count()
    }
}

/// Tudo que levaram voltou, uma vez cada.
fn all_back(log: &[(u64, Event)]) {
    let took: Vec<Loot> = log.iter().filter_map(|(_, e)| if let Event::Stole(l) = e { Some(*l) } else { None }).collect();
    let mut back: Vec<Loot> = log.iter().filter_map(|(_, e)| if let Event::Back { loot, .. } = e { Some(*loot) } else { None }).collect();
    for l in &took {
        let i = back.iter().position(|b| b == l).unwrap_or_else(|| panic!("{l:?} não voltou"));
        back.remove(i);
    }
    assert!(back.is_empty(), "voltou o que ninguém levou: {back:?}");
}

/// Quanto cada um aguenta: `cargo test invasion_balance -- --ignored --nocapture`.
#[test]
#[ignore]
fn invasion_balance() {
    for clicks in [0u64, 900, 350] {
        let (mut waves, mut secs, mut beaten) = (Vec::new(), Vec::new(), 0);
        for seed in 1..=40 {
            let mut g = Game::new(desk(), seed);
            let start = g.t;
            let mut next = g.t;
            while !g.inv.done() && g.t < start + 200_000 {
                g.step();
                if clicks > 0 && g.t >= next {
                    next = g.t + clicks;
                    let id = g.inv.critters.iter().find(|c| c.alive() && c.mood != Mood::Rise).map(|c| c.id);
                    if let Some(id) = id {
                        g.inv.click(id, &mut g.sim, g.t);
                    }
                }
            }
            if let Some((t, Event::Over { waves: w, beaten: b })) = g.log.iter().rev().find(|(_, e)| matches!(e, Event::Over { .. })) {
                waves.push(*w);
                secs.push((*t - start) / 1000);
                beaten += *b as u32;
            }
        }
        waves.sort();
        secs.sort();
        println!("clique a cada {clicks} ms: ondas {waves:?}\n  segundos {secs:?}\n  tonto {beaten} de 40");
    }
}

/* ---------- Ondas ---------- */

#[test]
fn the_whole_invasion_is_short_and_ends_by_itself() {
    for seed in 1..=12 {
        let mut g = Game::new(desk(), seed);
        let start = g.t;
        assert!(g.until(150_000, |g| g.inv.done()), "semente {seed}: não acabou");
        // vencendo, de um minuto e meio a dois; se cair tonto, acaba antes
        let beaten = g.count(|e| matches!(e, Event::Over { beaten: true, .. })) > 0;
        let least = if beaten { 40_000 } else { 90_000 };
        assert!((least..=125_000).contains(&(g.t - start)), "semente {seed}: durou {} ms", g.t - start);
        assert_eq!(g.count(|e| matches!(e, Event::Over { .. })), 1);
        let (_, Event::Over { waves, .. }) = g.log.last().unwrap() else { panic!("o fim não foi o último: {:?}", g.log.last()) };
        assert_eq!(*waves, g.inv.cleared);
        assert!(*waves >= 1, "semente {seed}: sozinho não venceu nenhuma onda");
        all_back(&g.log);
        assert!(g.inv.pieces().is_empty(), "sobrou desenho na tela");
        assert!(!g.sim.fighting() && g.sim.hp.is_none(), "o Clawd ficou preso na luta");
    }
}

#[test]
fn waves_come_in_order_and_the_king_every_third() {
    let mut g = Game::new(desk(), 3);
    g.until(150_000, |g| g.inv.done());
    let waves: Vec<(u32, bool)> = g.log.iter().filter_map(|(_, e)| if let Event::Wave { n, boss } = e { Some((*n, *boss)) } else { None }).collect();
    assert!(waves.len() >= 3, "{waves:?}");
    for (i, (n, boss)) in waves.iter().enumerate() {
        assert_eq!(*n, i as u32 + 1);
        assert_eq!(*boss, n % 3 == 0, "onda {n}");
    }
    let mut rng = Rng::new(5);
    for n in 1..60 {
        let who = lineup(n, &mut rng);
        assert!(!who.is_empty() && who.len() <= MAX_ALIVE, "onda {n}: {who:?}");
        assert_eq!(who.iter().filter(|w| w.1 == Kind::King).count(), is_boss(n) as usize);
        assert!(who.iter().filter(|w| w.1 == Kind::Gatuno).count() <= 1, "dois ladrões na onda {n}");
    }
}

#[test]
fn the_same_seed_plays_the_same_invasion() {
    let play = |seed| {
        let mut g = Game::new(desk(), seed);
        g.until(150_000, |g| g.inv.done());
        format!("{:?}", g.log)
    };
    assert_eq!(play(9), play(9));
    assert_ne!(play(9), play(10));
}

#[test]
fn nobody_new_shows_up_while_you_type() {
    let mut g = Game::new(desk(), 4);
    g.around.typing = true;
    assert!(!g.until(20_000, |g| !g.inv.critters.is_empty()), "apareceu com você digitando");
    g.around.typing = false;
    assert!(g.until(4_000, |g| !g.inv.critters.is_empty()));
}

#[test]
fn a_beating_leaves_him_dizzy_and_they_run_laughing() {
    let mut g = Game::new(desk(), 6);
    g.until(8_000, |g| g.inv.critters.len() > 1);
    let (from, t) = (g.sim.center() + 20.0, g.t);
    g.inv.hero.safe_until = 0;
    g.inv.hero.take(&mut g.sim, 500.0, from, &mut Rng::new(1), t, &mut g.inv.events);
    assert!(g.until(500, |g| matches!(g.inv.phase, Phase::Beaten { .. })));
    assert!(g.until(1500, |g| g.inv.critters.iter().any(|c| c.mood == Mood::Laugh)));
    assert!(g.until(3000, |g| g.sim.action() == Action::Dizzy), "não ficou tonto");
    assert!(g.until(8_000, |g| g.inv.done()));
    assert_eq!(g.log.last().unwrap().1, Event::Over { waves: 0, beaten: true });
    // e fica inteiro: ninguém morre aqui
    assert!(g.sim.hp.is_none() && !g.sim.fighting());
}

/* ---------- Cada criatura ---------- */

#[test]
fn the_slime_climbs_a_window_and_jumps_from_the_top() {
    let mut g = Game::new(desk(), 2);
    g.hold(1850.0, 300.0);
    let id = g.only(Kind::Grude, Some(300.0));
    assert!(g.until(20_000, |g| matches!(g.get(id).unwrap().on, On::Side(..))), "não escalou");
    let On::Side(win, rect, side) = g.get(id).unwrap().on else { unreachable!() };
    // grudada por fora da janela
    let c = g.get(id).unwrap();
    assert!(if side < 0 { c.x <= rect.left } else { c.x >= rect.right }, "{} {rect:?}", c.x);
    assert!(g.until(20_000, |g| matches!(g.get(id).unwrap().on, On::Top(w, _) if w == win)), "não chegou no topo");
    assert_eq!(g.get(id).unwrap().y, rect.top);
    // e avisa antes de pular
    assert!(g.until(10_000, |g| g.get(id).unwrap().mood == Mood::Aim));
    assert!(g.inv.pieces().iter().any(|p| p.what == What::Bang && !p.solid), "sem aviso");
    assert!(g.until(2_000, |g| g.get(id).unwrap().on == On::Air));
}

#[test]
fn a_window_that_goes_away_drops_whoever_was_on_it() {
    // fecha, minimiza (some da lista) ou é arrastada, com ela em cima ou na lateral
    for (seed, on_top, moved) in [(2, true, false), (2, false, false), (2, true, true), (2, false, true)] {
        let mut g = Game::new(desk(), seed);
        g.hold(1850.0, 300.0);
        let id = g.only(Kind::Grude, Some(300.0));
        let there = |g: &Game| match g.get(id).unwrap().on {
            On::Top(w, _) if on_top => Some(w),
            On::Side(w, r, _) if !on_top && g.get(id).unwrap().y < r.bottom - 60.0 => Some(w),
            _ => None,
        };
        assert!(g.until(40_000, |g| there(g).is_some()));
        let win = there(&g).unwrap();
        if moved {
            g.d.wins.iter_mut().find(|w| w.id == win).unwrap().rect.left += 40.0;
        } else {
            g.d.wins.clear();
        }
        g.step();
        assert_eq!(g.get(id).unwrap().on, On::Air, "ficou pendurada no nada");
        if !moved {
            assert!(g.until(3_000, |g| g.get(id).unwrap().on == On::Floor));
            assert_eq!(g.get(id).unwrap().y, 1040.0);
        }
    }
}

#[test]
fn the_bat_hovers_warns_and_dives() {
    let mut g = Game::new(desk(), 2);
    g.hold(960.0, 700.0);
    let id = g.only(Kind::Zunzum, None);
    assert!(g.until(15_000, |g| g.get(id).unwrap().mood == Mood::Aim));
    assert!(g.get(id).unwrap().y < g.sim.feet - 40.0, "avisou já embaixo");
    assert!(g.until(2_000, |g| g.get(id).unwrap().mood == Mood::Dive));
    // no colo do mouse ninguém bate nele: erra, fica tonto e volta a voar
    assert!(g.until(3_000, |g| g.get(id).unwrap().mood == Mood::Daze));
    assert!(g.until(4_000, |g| g.get(id).unwrap().mood == Mood::Fly));
    assert_eq!(g.count(|e| *e == Event::Hurt), 0);
}

#[test]
fn the_runner_crosses_the_taskbar_and_stops_to_breathe() {
    let mut g = Game::new(desk(), 2);
    g.hold(960.0, 200.0);
    let id = g.only(Kind::Corisco, Some(200.0));
    assert!(g.until(4_000, |g| g.get(id).unwrap().mood == Mood::Walk));
    let x = g.get(id).unwrap().x;
    assert!(g.until(6_000, |g| g.get(id).unwrap().mood == Mood::Daze), "não parou");
    let c = g.get(id).unwrap();
    assert!((c.x - x).abs() > 500.0 && c.on == On::Floor, "correu só {}", (c.x - x).abs());
}

#[test]
fn a_bump_hurts_but_not_twice_in_a_row() {
    let mut g = Game::new(desk(), 2);
    g.only(Kind::Corisco, Some(200.0));
    let (x, t) = (g.sim.center() + 10.0, g.t);
    g.inv.hero.safe_until = 0;
    g.sim.act(Action::Idle, t);
    for i in 0..5 {
        g.inv.hero.take(&mut g.sim, 8.0, x, &mut Rng::new(1), t + i * 100, &mut g.inv.events);
    }
    assert_eq!(g.inv.hero.hp, hero::MAX_HP - 8.0);
    assert_eq!(g.sim.action(), Action::Hurt);
}

/* ---------- O ladrão ---------- */

#[test]
fn the_thief_takes_a_cookie_and_it_comes_back_when_he_falls() {
    let mut g = Game::new(desk(), 2);
    g.hold(1700.0, 200.0);
    g.around.cookies = vec![(77, 600.0, 1040.0)];
    g.around.pocket = vec![4];
    let id = g.only(Kind::Gatuno, Some(300.0));
    assert!(g.until(15_000, |g| g.count(|e| *e == Event::Stole(Loot::Cookie(77))) == 1), "não pegou o biscoito");
    g.around.cookies.clear();
    let c = g.get(id).unwrap();
    assert_eq!((c.loot, c.mood), (Some(Loot::Cookie(77)), Mood::Bolt));
    assert!(g.inv.pieces().iter().any(|p| matches!(p.what, What::Loot(Loot::Cookie(77))) && !p.solid), "não dá para ver o que ele levou");
    // dois cliques e ele larga ali mesmo
    let t = g.t;
    assert!(g.inv.click(id, &mut g.sim, t));
    assert!(g.until(3_000, |g| g.t > t + 600));
    let (t, x) = (g.t, g.get(id).unwrap().x);
    assert!(g.inv.click(id, &mut g.sim, t));
    g.step();
    let back = g.log.iter().find_map(|(_, e)| if let Event::Back { loot, x, .. } = e { Some((*loot, *x)) } else { None });
    let (loot, at) = back.expect("não devolveu");
    assert_eq!(loot, Loot::Cookie(77));
    assert!((at - x).abs() < 20.0);
    all_back(&g.log);
}

#[test]
fn a_thief_that_gets_away_drops_it_anyway() {
    for pocket in [vec![], vec![4u8]] {
        let mut g = Game::new(desk(), 2);
        let id = g.only(Kind::Gatuno, Some(200.0));
        g.around.pocket = pocket.clone();
        // parado no chão, sem brigar: ele bate a carteira e foge
        g.inv.hero.next_at = u64::MAX;
        assert!(g.until(20_000, |g| g.count(|e| matches!(e, Event::Stole(_))) == 1));
        let want = if pocket.is_empty() { Loot::Snack } else { Loot::Item(4) };
        assert_eq!(g.get(id).unwrap().loot, Some(want));
        assert!(g.until(25_000, |g| g.count(|e| matches!(e, Event::Back { .. })) == 1), "sumiu com a coisa");
        all_back(&g.log);
    }
}

#[test]
fn whatever_ends_it_gives_everything_back() {
    // interrompida, tempo esgotado e nocaute, sempre com o ladrão carregado
    for end in 0..3 {
        let mut g = Game::new(desk(), 2);
        g.hold(1700.0, 200.0);
        g.around.cookies = vec![(77, 600.0, 1040.0)];
        g.only(Kind::Gatuno, Some(300.0));
        assert!(g.until(15_000, |g| g.count(|e| matches!(e, Event::Stole(_))) == 1));
        g.around.cookies.clear();
        let t = g.t;
        match end {
            0 => {
                let got = g.inv.call_off(&mut g.sim, t);
                g.log.extend(got.into_iter().map(|e| (t, e)));
            }
            1 => g.inv.win(&mut g.sim, t),
            _ => g.inv.hero.hp = 0.0,
        }
        assert!(g.until(12_000, |g| g.inv.done()), "fim {end}: não acabou");
        assert_eq!(g.count(|e| matches!(e, Event::Back { loot: Loot::Cookie(77), .. })), 1, "fim {end}");
        all_back(&g.log);
    }
}

/* ---------- O rei ---------- */

#[test]
fn the_king_warns_before_both_attacks() {
    let mut g = Game::new(desk(), 2);
    g.hold(900.0, 1030.0);
    let id = g.only(Kind::King, None);
    assert!(g.until(20_000, |g| g.inv.marks.iter().any(|m| m.what == What::Shadow)), "não avisou o pisão");
    let mark = *g.inv.marks.iter().find(|m| m.what == What::Shadow).unwrap();
    let warned = g.t;
    // a primeira entrada também treme: conta só o tremor depois do aviso
    g.log.clear();
    assert!(g.until(5_000, |g| g.count(|e| *e == Event::Quake) == 1));
    assert!(g.t - warned > 900, "caiu {} ms depois do aviso", g.t - warned);
    assert!((g.get(id).unwrap().x - mark.x).abs() < 12.0, "avisou num lugar e caiu em outro");
    assert!(g.until(20_000, |g| !g.inv.shots.is_empty()), "não cuspiu");
    assert_eq!(g.inv.shots.len(), 3);
    assert!(g.until(4_000, |g| g.inv.shots.is_empty()), "o cuspe não caiu");
}

#[test]
fn the_king_has_a_life_bar_and_the_rest_flees_with_him() {
    let mut g = Game::new(desk(), 2);
    g.hold(1700.0, 200.0);
    let king = g.only(Kind::King, None);
    assert!(g.until(4_000, |g| g.inv.pieces().iter().any(|p| matches!(p.what, What::Life(100)) && !p.solid)));
    let (sim, d, t) = (&g.sim, &g.d, g.t);
    g.inv.spawn(Kind::Grude, Some(300.0), sim, d, t);
    let mut clicks = 0;
    while g.get(king).is_some_and(|c| c.alive()) {
        let t = g.t;
        g.inv.click(king, &mut g.sim, t);
        clicks += 1;
        for _ in 0..9 {
            g.step();
        }
        assert!(clicks < 60, "não morre nunca");
    }
    assert!(clicks >= 10, "chefe fraco demais: {clicks} cliques");
    assert_eq!(g.count(|e| *e == Event::Down(Kind::King)), 1);
    assert!(g.until(4_000, |g| g.count(|e| matches!(e, Event::Cleared(_))) == 1), "ficou gente sem o rei");
}

/* ---------- Clique ---------- */

#[test]
fn clicking_counts_only_on_a_living_creature() {
    let mut g = Game::new(desk(), 2);
    g.hold(1700.0, 200.0);
    let id = g.only(Kind::Grude, Some(300.0));
    let t = g.t;
    assert!(!g.inv.click(9999, &mut g.sim, t));
    assert!(g.inv.click(id, &mut g.sim, t));
    // clique duplo no mesmo instante vale um
    assert!(g.inv.click(id, &mut g.sim, t + 30));
    assert_eq!(g.get(id).unwrap().hp, 1);
    for _ in 0..40 {
        g.step();
    }
    let t = g.t;
    assert!(g.inv.click(id, &mut g.sim, t));
    g.step();
    assert_eq!(g.count(|e| *e == Event::Down(Kind::Grude)), 1);
    assert_eq!(g.log.iter().filter_map(|(_, e)| if let Event::Struck { click } = e { *click } else { None }).collect::<Vec<_>>(), [1, 2]);
    // na fumaça não vale mais
    let t = g.t;
    assert!(!g.inv.click(id, &mut g.sim, t));
}

#[test]
fn only_bodies_take_clicks_and_every_piece_has_its_own_id() {
    for seed in 1..=4 {
        let mut g = Game::new(desk(), seed);
        while !g.inv.done() && g.t < 130_000 {
            g.step();
            let ps = g.inv.pieces();
            assert!(ps.len() <= 28, "{} janelinhas", ps.len());
            for (i, p) in ps.iter().enumerate() {
                assert_eq!(p.solid, matches!(p.what, What::Body(..)), "{p:?}");
                assert!(!ps[..i].iter().any(|o| o.id == p.id), "id repetido: {p:?}");
            }
        }
    }
}

/* ---------- Parar no meio ---------- */

#[test]
fn calling_it_off_clears_everything_right_away() {
    for seed in 1..=8 {
        for ms in [300, 4_000, 17_000, 33_000] {
            let mut g = Game::new(desk(), seed);
            g.until(ms, |g| g.inv.done());
            let t = g.t;
            let waves = g.inv.cleared;
            let got = g.inv.call_off(&mut g.sim, t);
            g.log.extend(got.into_iter().map(|e| (t, e)));
            assert_eq!(g.log.last().unwrap().1, Event::Over { waves, beaten: false });
            assert!(g.inv.critters.iter().all(|c| !c.alive()) && g.inv.shots.is_empty() && g.inv.marks.is_empty());
            assert!(!g.sim.fighting() && g.sim.hp.is_none(), "o Clawd ficou preso");
            all_back(&g.log);
            // de novo não faz nada, e a fumaça some logo
            assert!(g.inv.call_off(&mut g.sim, t).is_empty());
            assert!(g.until(PUFF_MS + 40, |g| g.inv.done()));
            assert!(g.inv.pieces().is_empty());
        }
    }
}

#[test]
fn picking_him_up_in_the_middle_does_not_break_anything() {
    let mut g = Game::new(desk(), 5);
    g.until(9_000, |_| false);
    g.hold(960.0, 300.0);
    g.log.clear();
    g.until(5_000, |_| false);
    assert_eq!(g.count(|e| *e == Event::Hurt), 0, "bateram nele no colo");
    let t = g.t;
    g.sim.release(&g.d, t);
    assert!(g.until(120_000, |g| g.inv.done()));
}

/* ---------- Monitores ---------- */

#[test]
fn everything_stays_on_a_real_monitor() {
    // dois lado a lado, o da direita mais baixo; no meio da briga um é desligado
    let mut d = desk();
    d.mons.push(Rect::new(1920.0, 200.0, 3200.0, 900.0));
    for seed in 1..=4 {
        let mut g = Game::new(Desk { mons: d.mons.clone(), wins: d.wins.clone(), cursor: Cell::new((0.0, 0.0)) }, seed);
        while !g.inv.done() && g.t < 140_000 {
            if g.t > 30_000 && g.d.mons.len() > 1 {
                g.d.mons.remove(0);
                g.d.wins.clear();
                // (quem traz o Clawd para a tela que sobrou é o app; aqui ele vai no colo)
                g.sim.grab((g.sim.center(), g.sim.feet), g.t);
                g.d.cursor.set((2500.0, 500.0));
                for _ in 0..40 {
                    g.step();
                }
                let t = g.t;
                g.sim.release(&g.d, t);
            }
            g.step();
            for c in &g.inv.critters {
                let m = g.d.work_area(c.x, c.y - 2.0);
                assert!(c.x >= m.left - 1.0 && c.x <= m.right + 1.0 && c.y <= m.bottom + 1.0, "semente {seed}: {c:?}");
            }
        }
        assert!(g.inv.done());
    }
}

#[test]
fn it_fits_small_screens_and_the_giant_size() {
    for (scale, seed) in [(2.0, 1), (8.0, 2), (8.0, 3)] {
        let d = Desk { mons: vec![Rect::new(0.0, 0.0, 1366.0, 728.0)], ..desk() };
        let mut g = Game::sized(d, seed, scale);
        while !g.inv.done() && g.t < 140_000 {
            g.step();
            for c in &g.inv.critters {
                assert!(c.x >= -1.0 && c.x <= 1367.0 && c.y <= 729.0, "tamanho {scale}: {c:?}");
            }
        }
        assert!(g.inv.done());
        assert!(g.count(|e| matches!(e, Event::Cleared(_))) >= 2, "tamanho {scale}: não deu conta nem de duas ondas");
        all_back(&g.log);
    }
}

/* ---------- Quando pode ---------- */

#[test]
fn any_serious_thing_blocks_it_and_says_why() {
    assert_eq!(Signs::default().why(), None);
    let all: [fn(&mut Signs); 10] = [
        |s| s.paused = true,
        |s| s.fullscreen = true,
        |s| s.meeting = true,
        |s| s.focus = true,
        |s| s.silent = true,
        |s| s.still = true,
        |s| s.game = true,
        |s| s.invite = true,
        |s| s.calling = true,
        |s| s.busy = true,
    ];
    let mut seen = Vec::new();
    for set in all {
        let mut s = Signs::default();
        set(&mut s);
        let why = s.why().expect("deixou começar");
        assert!(!seen.contains(&why), "motivo repetido: {why}");
        seen.push(why);
    }
}

#[test]
fn surprises_are_off_by_default_rare_and_polite() {
    let mut rng = Rng::new(8);
    let ok = Signs::default();
    let min = 60_000u64;
    // desligada: nunca
    let mut s = Surprise::default();
    assert!((0..600).all(|i| !s.due(false, &ok, 0, &mut rng, i * min)));
    // ligada: uma a cada uma ou duas horas
    let mut at = Vec::new();
    for i in 0..(60 * 48) {
        if s.due(true, &ok, 0, &mut rng, i * min) {
            at.push(i);
        }
    }
    assert!(at[0] >= 60 && at.windows(2).all(|w| (60..=122).contains(&(w[1] - w[0]))), "{at:?}");
    // na hora marcada mas em reunião, longe do PC ou digitando: espera, sem perder a vez
    let first = |s: &mut Surprise, rng: &mut Rng, signs: &Signs, idle: u64, typed: bool| {
        (0..300u64).find(|i| {
            if typed {
                s.typed(i * min);
            }
            s.due(true, signs, idle, rng, i * min)
        })
    };
    let meeting = Signs { meeting: true, ..ok };
    assert_eq!(first(&mut Surprise::default(), &mut rng, &meeting, 0, false), None);
    assert_eq!(first(&mut Surprise::default(), &mut rng, &ok, 10 * min, false), None);
    let mut s = Surprise::default();
    assert_eq!(first(&mut s, &mut rng, &ok, 0, true), None);
    assert!((300..303).any(|i| s.due(true, &ok, 0, &mut rng, i * min)), "perdeu a vez");
}

#[test]
fn every_pose_draws_inside_its_own_little_window() {
    let moods = [Mood::Rise, Mood::Walk, Mood::Climb, Mood::Aim, Mood::Jump, Mood::Fly, Mood::Dive, Mood::Daze, Mood::Bolt, Mood::Laugh, Mood::Puff];
    for scale in [2.0, 3.0, 4.5, 8.0] {
        for kind in Kind::COMMON.into_iter().chain([Kind::King]) {
            for mood in moods {
                for t in (0..1200).step_by(97) {
                    let mut p = Piece::at(1, What::Body(kind, mood), 100.0, 100.0, t, scale);
                    p.wall = if kind == Kind::Grude && mood == Mood::Climb { 1 } else { 0 };
                    let mut c = crate::canvas::Canvas::new(1, 1);
                    p.draw(&mut c);
                    assert!(c.w > 10 && c.h > 10);
                    if mood != Mood::Rise || t > 300 {
                        assert!(c.px.iter().any(|&p| p >> 24 == 255), "{kind:?} {mood:?} vazio");
                    }
                }
            }
        }
    }
}

#[test]
fn a_reminder_or_an_agent_waiting_counts_as_calling_you() {
    let mut g = Game::new(desk(), 1);
    assert!(!g.sim.calling(g.t));
    g.sim.remind_doing("bebe uma água!", Action::Celebrate, g.t);
    assert!(g.sim.calling(g.t + 1000));
    assert!(!g.sim.calling(g.t + 60_000), "o balão já sumiu");
}

#[test]
fn it_can_start_whatever_he_is_doing() {
    // no meio de uma soneca, pendurado, sentado na janela, correndo atrás do mouse…
    for seed in 1..=30u64 {
        let mut g = Game::new(desk(), seed);
        g.inv.call_off(&mut g.sim, g.t);
        let start = g.t + seed * 9_700;
        while g.t < start {
            g.t += 16;
            if g.t % 4000 < 16 {
                g.d.cursor.set(((g.t * 7 % 1900) as f32, 500.0));
            }
            g.sim.tick(&g.d, g.t);
        }
        g.inv = Invasion::start(&mut g.sim, seed, g.t);
        g.log.clear();
        let what = g.sim.action();
        assert!(g.until(130_000, |g| g.inv.done()), "semente {seed}, estava em {what:?}");
        assert!(g.count(|e| matches!(e, Event::Cleared(_))) > 0, "semente {seed}: ficou parado ({what:?})");
        // e depois volta à vida de sempre
        let was = (g.sim.action(), g.sim.center());
        for _ in 0..(90_000 / 16) {
            g.t += 16;
            g.sim.tick(&g.d, g.t);
        }
        assert!((g.sim.action(), g.sim.center()) != was || g.sim.settled(), "semente {seed}: travou");
        assert!(!g.sim.fighting() && g.sim.hp.is_none());
    }
}
