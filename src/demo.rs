//! Gera as animações do README: roda cenas de verdade (a mesma lógica do app) num desktop de
//! mentira e grava os quadros. `tools/demo_gif.py` monta os GIFs (fundo, janelas e balões).
//!
//! `CLAWD_DEMO_DIR=pasta cargo test --release demo_scenes -- --ignored`
//! (`CLAWD_DEMO_ONLY=fisica` ou `batalha` grava só essa cena)

use std::fmt::Write as _;

use crate::battle::{Battle, Beat};
use crate::behavior::Action;
use crate::canvas::{Canvas, Mask};
use crate::geom::Rect;
use crate::play::{Game, Play};
use crate::render::{self, TextRaster};
use crate::sim::{self, Desktop, Sim, Win};
use crate::sprite;

const SCALE: f32 = 3.0;
/// De quanto em quanto tempo grava um quadro.
const FRAME_MS: u64 = 60;

struct Desk {
    monitors: Vec<Rect>,
    wins: Vec<Win>,
}

impl Desktop for Desk {
    fn work_area(&self, x: f32, _y: f32) -> Rect {
        *self.monitors.iter().find(|m| x >= m.left && x < m.right).unwrap_or(if x < self.monitors[0].left { &self.monitors[0] } else { self.monitors.last().unwrap() })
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
        (-5000.0, -5000.0)
    }
    fn idle_ms(&self) -> u64 {
        0
    }
    fn monitors(&self) -> Vec<Rect> {
        self.monitors.clone()
    }
}

/// Monitores de 640x330 (área útil), lado a lado.
fn desk(two: bool) -> Desk {
    let left = Rect::new(0.0, 0.0, 640.0, 330.0);
    let right = Rect::new(660.0, 0.0, 1300.0, 330.0);
    let mut wins = vec![Win { id: 1, rect: Rect::new(70.0, 150.0, 330.0, 300.0), host: 0 }];
    let mut monitors = vec![left];
    if two {
        monitors.push(right);
        wins.push(Win { id: 2, rect: Rect::new(900.0, 120.0, 1200.0, 290.0), host: 0 });
    } else {
        wins.clear();
    }
    Desk { monitors, wins }
}

struct NoText;
impl TextRaster for NoText {
    fn mask(&mut self, _text: &str, _px: i32, _max_w: i32) -> Mask {
        Mask { w: 0, h: 0, alpha: Vec::new() }
    }
}

/// Grava os quadros de uma cena.
struct Film {
    bin: Vec<u8>,
    lines: String,
}

impl Film {
    fn new() -> Film {
        Film { bin: Vec::new(), lines: String::new() }
    }

    fn shoot(&mut self, d: &Desk, sims: [&Sim; 2]) {
        let mut sprites = Vec::new();
        let mut texts = Vec::new();
        for s in sims {
            let mut f = s.frame(d);
            let (bubble, tag) = (f.bubble, f.tag);
            f.bubble = None;
            f.tag = None;
            let mut c = Canvas::new(1, 1);
            let work = d.work_area(s.center(), s.feet - 1.0);
            let p = render::render(&mut c, &f, SCALE, &work, &mut NoText);
            sprites.push(format!("[{},{},{},{},{}]", p.left, p.top, c.w, c.h, self.bin.len()));
            for px in &c.px {
                self.bin.extend_from_slice(&px.to_le_bytes());
            }
            // topo da cabeça (com a barra de vida, um pouco acima)
            let top = f.kind.head_top();
            let head = s.feet - (sprite::H - if f.hp.is_some() { top - 5.0 } else { top - 2.0 }) * SCALE;
            let (text, kind) = match (bubble, tag) {
                (Some(b), _) => (b, "b"),
                (None, Some(t)) => (t, "t"),
                _ => continue,
            };
            texts.push(format!("[{:.0},{:.0},\"{}\",{}]", s.center(), head, kind, serde_json::Value::String(text.to_string())));
        }
        let _ = writeln!(self.lines, "{{\"s\":[{}],\"t\":[{}]}}", sprites.join(","), texts.join(","));
    }

    fn save(&self, dir: &str, name: &str, d: &Desk) {
        let rect = |r: &Rect| format!("[{},{},{},{}]", r.left, r.top, r.right, r.bottom);
        let meta = format!(
            "{{\"frame_ms\":{},\"monitors\":[{}],\"windows\":[{}]}}",
            FRAME_MS,
            d.monitors.iter().map(rect).collect::<Vec<_>>().join(","),
            d.wins.iter().map(|w| rect(&w.rect)).collect::<Vec<_>>().join(",")
        );
        std::fs::create_dir_all(format!("{dir}/{name}")).unwrap();
        std::fs::write(format!("{dir}/{name}/meta.json"), meta).unwrap();
        std::fs::write(format!("{dir}/{name}/frames.jsonl"), &self.lines).unwrap();
        std::fs::write(format!("{dir}/{name}/sprites.bin"), &self.bin).unwrap();
    }
}

fn pair(d: &Desk, xa: f32, xb: f32, seed: u64) -> (Sim, Sim, u64) {
    let mut a = Sim::new(d, SCALE, seed, 0);
    let mut b = Sim::new(d, SCALE, seed * 31 + 7, 0);
    b.body = sprite::PALETTE[0];
    a.tag = Some("Vini".into());
    b.tag = Some("Ana".into());
    a.hush();
    b.hush();
    let mut t = 0;
    for _ in 0..150 {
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
    a.hush();
    b.hush();
    (a, b, t)
}

/// Um passo de 16 ms dos dois, com a física entre eles.
fn step(a: &mut Sim, b: &mut Sim, d: &Desk, t: u64) {
    a.tick(d, t);
    b.tick(d, t);
    sim::together(a, b, d, t);
}

/// Batalha pelos dois monitores. Escolhe uma semente com fuga, arremesso e os dois monitores.
fn battle_scene(dir: &str) {
    let d = desk(true);
    for seed in 1..200 {
        let (mut a, mut b, t0) = pair(&d, 380.0, 520.0, seed);
        let mut battle = Battle::start(&mut a, &mut b, &d, ("Vini", "Ana"), seed, t0);
        let mut film = Film::new();
        let mut t = t0;
        let mut screens = [false; 2];
        let mut end_at = None;
        while t < t0 + 70_000 {
            t += 16;
            step(&mut a, &mut b, &d, t);
            for s in [&a, &b] {
                screens[(s.center() >= 650.0) as usize] = true;
            }
            if (t - t0) % FRAME_MS < 16 {
                film.shoot(&d, [&a, &b]);
            }
            if end_at.is_none() && battle.tick(&mut a, &mut b, &d, t).is_some() {
                end_at = Some(t);
            }
            if end_at.is_some_and(|e| t > e + 1500) {
                break;
            }
        }
        let good = end_at.is_some_and(|e| e - t0 < 45_000)
            && screens == [true, true]
            && battle.beats.contains(&Beat::Flee)
            && battle.beats.contains(&Beat::Throw)
            && battle.beats.contains(&Beat::Dash);
        if good {
            film.save(dir, "batalha", &d);
            println!("batalha: semente {seed}, {} s", (t - t0) / 1000);
            return;
        }
    }
    panic!("nenhuma semente boa para a batalha");
}

fn play_scene(dir: &str, name: &str, games: &[Game], two: bool, xa: f32, xb: f32, ok: impl Fn(&Play) -> bool) {
    play_scene_with(dir, name, games, two, xa, xb, ok, |_, _| {});
}

#[allow(clippy::too_many_arguments)]
fn play_scene_with(dir: &str, name: &str, games: &[Game], two: bool, xa: f32, xb: f32, ok: impl Fn(&Play) -> bool, setup: impl Fn(&mut Sim, &mut Sim)) {
    let d = desk(two);
    'seeds: for seed in 1..200 {
        let (mut a, mut b, t0) = pair(&d, xa, xb, seed);
        setup(&mut a, &mut b);
        let mut film = Film::new();
        let mut t = t0;
        for &game in games {
            let mut play = Play::start(game, &mut a, &mut b, &d, ("Vini", "Ana"), seed, t);
            let start = t;
            loop {
                t += 16;
                step(&mut a, &mut b, &d, t);
                if (t - t0) % FRAME_MS < 16 {
                    film.shoot(&d, [&a, &b]);
                }
                if play.tick(&mut a, &mut b, &d, t) {
                    break;
                }
                if t > start + 60_000 {
                    continue 'seeds;
                }
            }
            if !ok(&play) {
                continue 'seeds;
            }
            // um respiro entre uma brincadeira e outra
            let pause = t + 700;
            while t < pause {
                t += 16;
                step(&mut a, &mut b, &d, t);
                if (t - t0) % FRAME_MS < 16 {
                    film.shoot(&d, [&a, &b]);
                }
            }
        }
        film.save(dir, name, &d);
        println!("{name}: semente {seed}, {} s", (t - t0) / 1000);
        return;
    }
    panic!("nenhuma semente boa para {name}");
}

/// Física entre eles: um cai na cabeça do outro e pega carona; depois um é arremessado no outro,
/// derruba, fica tonto e vai tirar satisfação.
fn physics_scene(dir: &str) {
    let d = desk(false);
    'seeds: for seed in 1..400 {
        let (mut a, mut b, t0) = pair(&d, 150.0, 420.0, seed);
        let mut film = Film::new();
        let mut t = t0;
        let run = |a: &mut Sim, b: &mut Sim, t: &mut u64, ms: u64, film: &mut Film| {
            let mut seen = Vec::new();
            let stop = *t + ms;
            while *t < stop {
                *t += 16;
                step(a, b, &d, *t);
                for s in [&*a, &*b] {
                    if !seen.contains(&s.action()) {
                        seen.push(s.action());
                    }
                }
                if (*t - t0) % FRAME_MS < 16 {
                    film.shoot(&d, [&*a, &*b]);
                }
            }
            seen
        };
        run(&mut a, &mut b, &mut t, 600, &mut film);
        // b cai do alto bem em cima de a
        b.x = a.x + 2.0;
        b.feet = a.feet - 220.0;
        b.knock(0.0, 0.0, t);
        let seen = run(&mut a, &mut b, &mut t, 5000, &mut film);
        if !seen.contains(&Action::Ride) {
            continue;
        }
        run(&mut a, &mut b, &mut t, 7000, &mut film);
        if b.action() == Action::Ride {
            continue 'seeds;
        }
        // agora b é jogado com força contra a
        let dir_x = if a.center() > b.center() { 1.0 } else { -1.0 };
        // de costas para quem vem voando (senão ele pega no colo ou desvia)
        a.facing = dir_x as i8;
        b.x = a.x - dir_x * 90.0;
        b.feet = a.feet - 30.0;
        b.knock(dir_x * 0.45 * SCALE, -0.05 * SCALE, t);
        let seen = run(&mut a, &mut b, &mut t, 9000, &mut film);
        if !(seen.contains(&Action::Dizzy) && seen.contains(&Action::Taunt)) {
            continue;
        }
        film.save(dir, "fisica", &d);
        println!("física: semente {seed}, {} s", (t - t0) / 1000);
        return;
    }
    panic!("nenhuma semente boa para a física");
}

#[test]
#[ignore]
fn demo_scenes() {
    let Ok(dir) = std::env::var("CLAWD_DEMO_DIR") else { return };
    let only = std::env::var("CLAWD_DEMO_ONLY").unwrap_or_default();
    if !only.is_empty() {
        match only.as_str() {
            "fisica" => physics_scene(&dir),
            "batalha" => battle_scene(&dir),
            "gatinho" => cat_scene(&dir),
            _ => {}
        }
        return;
    }
    physics_scene(&dir);
    battle_scene(&dir);
    play_scene(&dir, "pega-pega", &[Game::Tag], true, 300.0, 420.0, |p| p.tags >= 2 && p.hops >= 1);
    play_scene(&dir, "brincadeiras", &[Game::Rps, Game::Leapfrog], false, 200.0, 420.0, |p| p.game != Game::Rps || p.score.iter().any(|&s| s == 2));
    cat_scene(&dir);
}

/// O gatinho (laranja) brincando com o Clawd (azul): pega-pega pelas telas e pedra-papel-tesoura.
fn cat_scene(dir: &str) {
    let cat = |a: &mut Sim, b: &mut Sim| {
        a.body = sprite::PALETTE[0];
        b.kind = sprite::Kind::Cat;
        b.body = sprite::ORANGE;
    };
    let ok = |p: &Play| match p.game {
        Game::Tag => p.tags >= 2 && p.hops >= 1,
        Game::Rps => p.score.iter().any(|&s| s == 2),
        _ => true,
    };
    play_scene_with(dir, "gatinho", &[Game::Tag, Game::Rps], true, 300.0, 420.0, ok, cat);
}
