//! Gera as animações do README: roda cenas de verdade (a mesma lógica do app) num desktop de
//! mentira e grava os quadros. `tools/demo_gif.py` monta os GIFs (fundo, janelas e balões).
//!
//! `CLAWD_DEMO_DIR=pasta cargo test --release demo_scenes -- --ignored`
//! (`CLAWD_DEMO_ONLY=fisica`, `batalha`, `gatinho` `invasao` ou `online` grava só essa cena)

mod invasao;
mod online;

use std::fmt::Write as _;

use crate::battle::{Battle, Beat};
use crate::behavior::Action;
use crate::canvas::{Canvas, Mask};
use crate::geom::Rect;
use crate::play::{Game, Play};
use crate::render::{self, TextRaster};
use crate::sim::{self, Desktop, Frame, Sim, Win};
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
        self.shoot_with(d, &sims, &[], &[]);
    }

    /// Com desenhos soltos (canto e pixels) por baixo e por cima dos Clawds.
    fn shoot_with(&mut self, d: &Desk, sims: &[&Sim], under: &[(i32, i32, Canvas)], over: &[(i32, i32, Canvas)]) {
        let mut sprites = Vec::new();
        for (x, y, c) in under {
            sprites.push(self.keep(*x, *y, c));
        }
        let mut texts = Vec::new();
        for s in sims {
            let mut f = s.frame(d);
            let (bubble, tag) = (f.bubble, f.tag);
            f.bubble = None;
            f.tag = None;
            let mut c = Canvas::new(1, 1);
            let work = d.work_area(s.center(), s.feet - 1.0);
            let p = render::render(&mut c, &f, SCALE, &work, &mut NoText);
            sprites.push(self.keep(p.left, p.top, &c));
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
        for (x, y, c) in over {
            sprites.push(self.keep(*x, *y, c));
        }
        let _ = writeln!(self.lines, "{{\"s\":[{}],\"t\":[{}]}}", sprites.join(","), texts.join(","));
    }

    fn keep(&mut self, x: i32, y: i32, c: &Canvas) -> String {
        let line = format!("[{x},{y},{},{},{}]", c.w, c.h, self.bin.len());
        for px in &c.px {
            self.bin.extend_from_slice(&px.to_le_bytes());
        }
        line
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
            "invasao" => invasao::scene(&dir),
            "online" => online::scene(&dir),
            _ => {}
        }
        return;
    }
    physics_scene(&dir);
    battle_scene(&dir);
    play_scene(&dir, "pega-pega", &[Game::Tag], true, 300.0, 420.0, |p| p.tags >= 2 && p.hops >= 1);
    play_scene(&dir, "brincadeiras", &[Game::Rps, Game::Leapfrog], false, 200.0, 420.0, |p| p.game != Game::Rps || p.score.iter().any(|&s| s == 2));
    cat_scene(&dir);
    invasao::scene(&dir);
    online::scene(&dir);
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

/* ---------- Duelo (jogo de luta) ---------- */

/// Texto de verdade para a prévia do duelo: as letras vêm de um arquivo feito pelo
/// `tools/duel_gif.py` (Pillow). Texto que ainda não tem fica anotado para a próxima rodada.
struct Glyphs {
    known: std::collections::HashMap<(String, i32), Mask>,
    wanted: Vec<(String, i32)>,
}

impl Glyphs {
    fn load(dir: &str) -> Glyphs {
        let mut known = std::collections::HashMap::new();
        if let (Ok(meta), Ok(bin)) = (std::fs::read_to_string(format!("{dir}/glyphs.json")), std::fs::read(format!("{dir}/glyphs.bin"))) {
            let list: serde_json::Value = serde_json::from_str(&meta).unwrap();
            for g in list.as_array().unwrap() {
                let (text, px) = (g[0].as_str().unwrap().to_string(), g[1].as_i64().unwrap() as i32);
                let (w, h, at) = (g[2].as_u64().unwrap() as usize, g[3].as_u64().unwrap() as usize, g[4].as_u64().unwrap() as usize);
                known.insert((text, px), Mask { w, h, alpha: bin[at..at + w * h].to_vec() });
            }
        }
        Glyphs { known, wanted: Vec::new() }
    }
}

impl TextRaster for Glyphs {
    /// Letra normal vai anotada com 1000 a mais na altura (o script desenha sem negrito).
    fn styled(&mut self, text: &str, px: i32, max_w: i32, bold: bool) -> Mask {
        if bold {
            self.mask(text, px, max_w)
        } else {
            self.mask(text, px + 1000, max_w)
        }
    }

    fn mask(&mut self, text: &str, px: i32, max_w: i32) -> Mask {
        let key = (text.to_string(), px);
        let px = px % 1000;
        match self.known.get(&key) {
            Some(m) if m.w as i32 <= max_w.max(1) => m.clone(),
            Some(m) => {
                // mais largo que cabe: corta
                let w = max_w.max(1) as usize;
                let alpha = (0..m.h).flat_map(|y| m.alpha[y * m.w..y * m.w + w].to_vec()).collect();
                Mask { w, h: m.h, alpha }
            }
            None => {
                if !self.wanted.contains(&key) {
                    self.wanted.push(key);
                }
                // ainda sem letra: um espaço do tamanho mais ou menos certo
                let w = (text.chars().count() as i32 * px / 2).clamp(1, max_w.max(1)) as usize;
                Mask { w, h: px.max(1) as usize, alpha: vec![0; w * px.max(1) as usize] }
            }
        }
    }
}

/// O ringue com os dois lutadores, montado como na tela, para as prévias do duelo.
struct FilmSet {
    l: crate::ring::Layout,
    looks: [(u32, sprite::Kind, sprite::Skin); 2],
    said: [u32; 2],
    bubble_until: [u64; 2],
    bubbles: [String; 2],
}

impl FilmSet {
    /// O que aparece da tela em cima do ringue.
    const ABOVE: i32 = 40;

    /// Quem luta, com a cor e a skin de cada pessoa.
    fn new(who: [crate::duel::Who; 2], looks: [(u32, sprite::Skin); 2]) -> FilmSet {
        let looks = [0, 1].map(|i| {
            let (kind, skin) = who[i].dress(looks[i].1);
            (looks[i].0, kind, skin)
        });
        FilmSet { l: crate::ring::layout(SCALE), looks, said: [0; 2], bubble_until: [0; 2], bubbles: Default::default() }
    }

    fn size(&self) -> (usize, usize) {
        (self.l.w as usize + 40, (self.l.h + Self::ABOVE) as usize + 20)
    }

    /// Um quadro em RGB: fundo, ringue e os dois lutadores.
    fn shot(&mut self, view: &crate::duel::View, info: &crate::ring::Info, t: u64, glyphs: &mut Glyphs) -> Vec<u8> {
        let (l, s, above) = (self.l, SCALE, Self::ABOVE);
        let (w, h) = self.size();
        let mut c = Canvas::new(w, h);
        c.fill(0, 0, w as i32, h as i32, 0xff181622);
        c.fill(0, above + l.h, w as i32, h as i32, 0xff1e2030);
        let mut ring_c = Canvas::new(1, 1);
        crate::ring::draw(&mut ring_c, s, view, info, glyphs);
        let shake = (view.shake * s).round() as i32;
        c.draw_over(&ring_c, 20 + shake, above);
        let floor = (above + l.h) as f32;
        for i in 0..2 {
            let f = &view.fighters[i];
            if f.say_n != self.said[i] {
                self.said[i] = f.say_n;
                self.bubbles[i] = f.say.clone();
                self.bubble_until[i] = t + 1200;
            }
            let frame = Frame {
                x: 20.0 + l.arena_x as f32 + (f.x + view.shake) * s,
                feet: floor - f.y * s,
                action: f.action,
                t: f.t,
                flip: f.facing < 0,
                eyes: (0.0, 0.0),
                bubble: (t < self.bubble_until[i] && !self.bubbles[i].is_empty()).then_some(self.bubbles[i].as_str()),
                turbo: false,
                body: self.looks[i].0,
                kind: self.looks[i].1,
                skin: self.looks[i].2,
                tag: None,
                hp: Some(f.hp),
                catch_pad: false,
                season: crate::season::Season::None,
                fall: false,
                clock: t,
                face: crate::life::Face::Normal,
                night: false,
                tie: false,
                dream: 0,
                armed: true,
            };
            let mut fc = Canvas::new(1, 1);
            let work = Rect::new(0.0, 0.0, w as f32, floor);
            let p = render::render(&mut fc, &frame, s, &work, glyphs);
            c.draw_over(&fc, p.left, p.top);
        }
        c.px.iter().flat_map(|px| [(px >> 16) as u8, (px >> 8) as u8, *px as u8]).collect()
    }
}

/// Folha dos lutadores: cada golpe próprio na hora em que acontece, passando pelos cenários.
/// Mesmo jeito de rodar do `duel_preview` (e o mesmo script), com `CLAWD_FIGHTERS_DIR`.
/// `CLAWD_FIGHTERS_STRIP=1` grava cada golpe em seis tempos, para conferir o desenho.
#[test]
#[ignore]
fn fighters_preview() {
    use crate::duel::{Duel, Input, Rules, Stage, Who, FIREBALL, GRAB, JUMP, MAX_METER, PUNCH, SPECIAL, SUPER, SWEEP, UPPER};
    use crate::ring::{self, scenes::SCENES};
    let Ok(dir) = std::env::var("CLAWD_FIGHTERS_DIR") else { return };
    let strip = std::env::var("CLAWD_FIGHTERS_STRIP").is_ok();
    std::fs::create_dir_all(&dir).unwrap();
    let mut glyphs = Glyphs::load(&dir);
    // quem, contra quem, o golpe, a distância, o botão e quanto tempo depois
    let cuts = [
        (Who::Cat, Who::Viking, "bote", 46.0, FIREBALL, 330),
        (Who::Cat, Who::Clawd, "garras", 19.0, SWEEP, 250),
        (Who::Pirate, Who::Cat, "arpéu", 66.0, FIREBALL, 410),
        (Who::Pirate, Who::Astronaut, "barril", 60.0, SWEEP, 560),
        (Who::Viking, Who::Pirate, "investida", 52.0, FIREBALL, 350),
        (Who::Viking, Who::Clawd, "terremoto", 62.0, SWEEP, 480),
        (Who::Viking, Who::Cat, "machadada", 25.0, SPECIAL, 460),
        (Who::Astronaut, Who::Pirate, "jato", 62.0, JUMP, 150),
        (Who::Astronaut, Who::Cat, "tiro de cima", 54.0, FIREBALL, 260),
        (Who::Astronaut, Who::Viking, "meteoro", 14.0, SWEEP, 130),
    ];
    let extra = [
        (Who::Pirate, Who::Clawd, "sabre", 20.0, UPPER, 140),
        (Who::Pirate, Who::Viking, "super", 60.0, SUPER, 500),
        (Who::Cat, Who::Viking, "soco", 20.0, PUNCH, 160),
        (Who::Viking, Who::Astronaut, "agarrão", 16.0, GRAB, 500),
        (Who::Astronaut, Who::Clawd, "decolar", 24.0, UPPER, 260),
        (Who::Clawd, Who::Astronaut, "super", 60.0, SUPER, 500),
    ];
    let mut film = FilmSet::new([Who::Clawd; 2], [(0, sprite::Skin::None); 2]);
    let (w, h) = film.size();
    let (mut names, mut bytes) = (Vec::new(), Vec::new());
    for (n, (who, foe, name, gap, button, at)) in cuts.into_iter().chain(extra.into_iter().filter(|_| strip)).enumerate() {
        let scene = SCENES[(n + 1) % SCENES.len()];
        let times: Vec<u64> = if strip { [30, 110, 200, 300, 420, 540, 700, 860].to_vec() } else { vec![at] };
        for at in times {
            let mut duel = Duel::between([who, foe], scene, Rules::new(3), 0);
            let mut t = 0;
            let mut input = Input::default();
            let mut go = |duel: &mut Duel, input: Input, ms: u64| {
                let end = t + ms;
                while t < end {
                    t += 16;
                    duel.tick([input, Input::default()], t);
                }
                t
            };
            while duel.stage() != Stage::Fight {
                go(&mut duel, input, 16);
            }
            go(&mut duel, input, 600);
            duel.fighters[0].x = 100.0 - sprite::W / 2.0 - gap / 2.0;
            duel.fighters[1].x = duel.fighters[0].x + gap;
            duel.fighters[0].meter = if button == SPECIAL { 1.5 } else { MAX_METER };
            // os golpes do astronauta são no ar
            if who == Who::Astronaut && button != UPPER {
                input.taps[JUMP] += 1;
                go(&mut duel, input, 240);
            }
            input.taps[button] += 1;
            let now = go(&mut duel, input, at);
            let colors = [sprite::PALETTE[(n + 1) % 5], sprite::PALETTE[(n + 3) % 5]];
            film = FilmSet::new([who, foe], colors.map(|c| (c, sprite::Skin::None)));
            let info = ring::Info { names: [who.name(), foe.name()], colors, titles: [""; 2], me: 0, focused: true, notice: None, clock: 9_000 + now };
            bytes.extend(film.shot(&duel.view(), &info, now, &mut glyphs));
            names.push(if strip { format!("{}: {name} ({at} ms)", who.name()) } else { format!("{}: {name} · {}", who.name(), scene.name()) });
        }
    }
    let wanted: Vec<String> = glyphs.wanted.iter().map(|(t, px)| serde_json::json!([t, px]).to_string()).collect();
    std::fs::write(format!("{dir}/wanted.json"), format!("[{}]", wanted.join(","))).unwrap();
    let meta = serde_json::json!({ "w": w, "h": h, "name": "duelo-lutadores", "gif_ms": 48, "gif": 0, "moments": names, "cast": 5 });
    std::fs::write(format!("{dir}/duel.json"), meta.to_string()).unwrap();
    std::fs::write(format!("{dir}/moments.bin"), bytes).unwrap();
    std::fs::write(format!("{dir}/gif.bin"), []).unwrap();
    // os cinco, grandes, em guarda
    let mut cast = Canvas::new(w * 2, CAST_H);
    cast.fill(0, 0, w as i32 * 2, CAST_H as i32, 0xff14121c);
    for (i, who) in crate::duel::FIGHTERS.into_iter().enumerate() {
        let (kind, skin) = who.dress(sprite::Skin::None);
        let step = w as f32 * 2.0 / 5.0;
        let mut pt = sprite::Painter::new(&mut cast, step * (i as f32 + 0.5) - 70.0, 50.0, 7.0, false);
        pt.body = if i == 0 { sprite::ORANGE } else { sprite::PALETTE[i % 5] };
        (pt.kind, pt.skin, pt.armed) = (kind, skin, true);
        sprite::draw(&mut pt, Action::Guard, 0, (0.0, 0.0));
    }
    std::fs::write(format!("{dir}/cast.bin"), cast.px.iter().flat_map(|px| [(px >> 16) as u8, (px >> 8) as u8, *px as u8]).collect::<Vec<u8>>()).unwrap();
}

/// Altura da faixa com os cinco lutadores.
const CAST_H: usize = 180;

/// Prévia do duelo: computador contra computador numa melhor de 3, com skins. Grava os quadros
/// (para o GIF) e os momentos principais.
///
/// `CLAWD_DUEL_DIR=pasta cargo test --release duel_preview -- --ignored` duas vezes, com
/// `python3 tools/duel_gif.py pasta` entre elas (a primeira anota os textos, o script desenha as
/// letras) e depois de novo para montar as imagens.
#[test]
#[ignore]
fn duel_preview() {
    use crate::duel::{Bot, Duel, Rules, ShotKind, Stage, Who, MAX_METER};
    use crate::ring;
    let Ok(dir) = std::env::var("CLAWD_DUEL_DIR") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut glyphs = Glyphs::load(&dir);
    let who = [Who::Clawd, Who::Pirate];
    let looks = [(sprite::ORANGE, sprite::Skin::Crown), (sprite::PALETTE[0], sprite::Skin::None)];
    let mut film_set = FilmSet::new(who, looks);
    let (w, h) = film_set.size();
    let mut info = ring::Info {
        names: ["Vini", "Ana"],
        colors: [looks[0].0, looks[1].0],
        titles: ["Faixa preta", "Lutador"],
        me: 0,
        focused: true,
        notice: None,
        clock: 2_000,
    };
    let mut duel = Duel::between(who, ring::scenes::Scene::Roof, Rules::new(3), 0);
    let mut bots = [Bot::new(7), Bot::new(21)];
    let mut gif = Vec::new();
    let mut moments: Vec<(String, Vec<u8>)> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut t = 0u64;
    let mut frame_no = 0u64;
    let (mut super_at, mut super_taps) = (None::<u64>, 0u8);
    while duel.stage() != Stage::Over && t < 400_000 {
        t += 16;
        let mut inputs = [bots[0].input(&duel, 0, t), bots[1].input(&duel, 1, t)];
        // para a prévia mostrar o super (de longe, para ver o raio inteiro)
        let calm = duel.view().fighters.iter().all(|f| f.y == 0.0 && matches!(f.action, Action::Guard | Action::Walk));
        if super_at.is_none() && t >= 9_000 && duel.stage() == Stage::Fight && calm {
            super_at = Some(t);
            duel.fighters[0].meter = MAX_METER;
            duel.fighters[0].x = 30.0;
            duel.fighters[1].x = 130.0;
            duel.fighters[1].hp = duel.fighters[1].hp.max(60.0);
        }
        if super_at.is_some_and(|at| t > at && t < at + 300 && t % 48 == 0) {
            super_taps = super_taps.wrapping_add(1);
        }
        inputs[0].taps[crate::duel::SUPER] = super_taps;
        duel.tick(inputs, t);
        let view = duel.view();
        info.clock = t;
        frame_no += 1;
        let tags = [
            ("bola de laser", view.shots.iter().any(|b| b.kind == ShotKind::Laser)),
            ("arpéu", view.fighters.iter().any(|f| f.action == Action::Hook && f.t > 380)),
            ("barril", view.shots.iter().any(|b| b.kind == ShotKind::Barrel && (60.0..130.0).contains(&b.x))),
            ("super", view.flash.is_some()),
            ("combo", view.fighters.iter().any(|f| f.hits >= 2)),
            ("derrubado", view.fighters.iter().any(|f| f.action == Action::Floored)),
            ("defesa baixa", view.fighters.iter().any(|f| f.action == Action::LowBlock)),
            ("round 2", view.stage == Stage::Countdown && view.round == 2),
            ("fim do round", view.stage == Stage::RoundEnd && view.stage_t > 300),
            ("ganhou o round", view.stage == Stage::RoundEnd && view.stage_t > crate::duel::BANNER_MS + 200),
            ("resultado", view.stage == Stage::End && view.stage_t > crate::duel::BANNER_MS + 300),
            ("raio do super", view.fighters.iter().any(|f| f.action == Action::Super && f.t > 450)),
        ];
        let wanted: Vec<&str> = tags.iter().filter(|(n, on)| *on && !seen.contains(n)).map(|(n, _)| *n).collect();
        let film = (7_000..15_500).contains(&t) && frame_no % 3 == 0;
        if wanted.is_empty() && !film {
            continue;
        }
        let rgb = film_set.shot(&view, &info, t, &mut glyphs);
        for name in wanted {
            seen.push(name);
            moments.push((name.to_string(), rgb.clone()));
        }
        if film {
            gif.push(rgb);
        }
    }
    let wanted: Vec<String> = glyphs.wanted.iter().map(|(t, px)| serde_json::json!([t, px]).to_string()).collect();
    std::fs::write(format!("{dir}/wanted.json"), format!("[{}]", wanted.join(","))).unwrap();
    let names: Vec<String> = moments.iter().map(|(n, _)| serde_json::Value::String(n.clone()).to_string()).collect();
    let meta = format!("{{\"w\":{w},\"h\":{h},\"name\":\"duelo-momentos\",\"gif_ms\":48,\"gif\":{},\"moments\":[{}]}}", gif.len(), names.join(","));
    std::fs::write(format!("{dir}/duel.json"), meta).unwrap();
    std::fs::write(format!("{dir}/moments.bin"), moments.iter().flat_map(|(_, b)| b.clone()).collect::<Vec<u8>>()).unwrap();
    std::fs::write(format!("{dir}/gif.bin"), gif.concat()).unwrap();
    println!("fim em {t} ms: {:?}, momentos {:?}", duel.view().outcome, seen);
}

/* ---------- Painel de configurações ---------- */

/// Prévia do painel: cada aba numa imagem, por cima de um fundo de área de trabalho.
///
/// `CLAWD_PANEL_DIR=pasta cargo test --release panel_preview -- --ignored` duas vezes, com
/// `python3 tools/panel_png.py pasta` entre elas, e depois `python3 tools/panel_png.py pasta docs`.
#[test]
#[ignore]
fn panel_preview() {
    use crate::panel::{self, Act, Peer, State, Switch, Tab, Ui, TABS};
    use crate::skins::Record;
    let Ok(dir) = std::env::var("CLAWD_PANEL_DIR") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut glyphs = Glyphs::load(&dir);
    // `CLAWD_PANEL_SIZE=1500x900`: como fica com a janela esticada
    let size = std::env::var("CLAWD_PANEL_SIZE").ok().and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))));
    let view = size.map_or(panel::View::normal(1.5), |(w, h)| panel::View::new(w, h));
    let st = State {
        version: "1.9".into(),
        status: "Claude Code: editando arquivos".into(),
        monitors: true,
        react: true,
        ponto: true,
        saude: true,
        meetings: true,
        cal_lines: vec!["10:00 — Daily do time".into(), "14:30 — Planejamento da sprint".into(), "16:00 — 1:1 com a Ana".into()],
        size: 3,
        color: 0,
        kind: sprite::Kind::Clawd,
        skin: sprite::Skin::Mohawk,
        record: Record { wins: 12, losses: 5, practice_wins: 6, streak: 2, best_streak: 4, juggle_best: 15, titles: 0, war_wins: 4, war_losses: 2, war_practice: 6, bosses: [3, 1, 0], boss_best: [21, 28, 0] },
        online: true,
        online_line: "Online: Ana, Bruno, Carla".into(),
        name: "Vini".into(),
        my_ip: "192.168.0.36".into(),
        battle: true,
        people: vec![
            Peer { name: "Ana".into(), detail: "192.168.0.21 · 14 ms · seu Clawd está lá".into(), id: Some(1) },
            Peer { name: "Bruno".into(), detail: "192.168.0.34 · 22 ms".into(), id: Some(2) },
            Peer { name: "Carla".into(), detail: "192.168.0.40 · por IP".into(), id: Some(3) },
        ],
        can_duel: true,
        war_scores: [("Vini", 934, true), ("Ana", 812, false), ("Carla", 455, false)].map(|(n, score, me)| panel::DailyRow { name: n.into(), score, me }).to_vec(),
        war_names: ["Ana", "Bia", "Caio", "Duda", "Edu"].map(String::from),
        war_today: 5,
        autostart: true,
        juggle_best: 11,
        seasons: true,
        season_now: "Natal 🎄",
        personality: "Comilão 🍪",
        needs: (0.35, 0.8, 0.9),
        cookies: 7,
        hoop: true,
        hoop_best: 4,
        invasion_best: 6,
        baskets: 23,
        team: vec![
            panel::TeamRow { name: "Ana".into(), wins: 21, juggle: 18, hoop: 6, titles: 1, war: 3, war_losses: 5, me: false, watch: Some(1) },
            panel::TeamRow { name: "Vini".into(), wins: 12, juggle: 15, hoop: 4, titles: 0, war: 4, war_losses: 2, me: true, watch: None },
            panel::TeamRow { name: "Bruno".into(), wins: 7, juggle: 6, hoop: 9, titles: 0, war: 6, war_losses: 1, me: false, watch: None },
            panel::TeamRow { name: "Carla".into(), wins: 2, juggle: 3, hoop: 1, titles: 0, war: 0, war_losses: 3, me: false, watch: None },
        ],
        achieved: ["carinho", "arremesso", "biscoito", "duelo", "treino", "embaixadinha", "cesta", "castelo", "foco"].map(String::from).to_vec(),
        focus: Some((true, 17 * 60 + 42)),
        agent_line: "Resumo do dia: o agente trabalhou 3h20, 7 tarefas, pediu permissão 4 vezes 📊".into(),
        ..State::default()
    };
    let hover = [
        (Tab::Look, Some(Act::Skin(3))),
        (Tab::Behavior, Some(Act::Toggle(Switch::Silent))),
        (Tab::Fun, None),
        (Tab::Reminders, None),
        (Tab::Online, Some(Act::Duel(1))),
        (Tab::Duel, Some(Act::Practice(3))),
        (Tab::System, None),
    ];
    let (pw, ph) = (view.w, view.h);
    let (w, h) = (pw as usize + 48, ph as usize + 48);
    let mut shots = Vec::new();
    let (mut canvas, mut backdrop) = (Canvas::new(1, 1), Canvas::new(1, 1));
    // a aba Online mais uma vez, com o teste de conexão aberto
    let testing = {
        use crate::netcheck::{can_fix, judge, Facts, Firewall, NetIf, Profile, Target};
        let ip = |n| std::net::Ipv4Addr::new(192, 168, 0, n);
        let checks = judge(&Facts {
            nets: vec![NetIf { index: 1, name: "Wi-Fi".into(), ip: ip(36), bits: 24, profile: Some(Profile::Public) }],
            firewall: Firewall::Blocked,
            targets: vec![Target { ip: ip(21), online: None, ping: Some((4, 0)), present: Some(true), probe: crate::net::Probe::Silent }],
            ..Facts::default()
        });
        State { net_test: Some(panel::NetTest { busy: false, can_fix: can_fix(&checks), checks }), ..st.clone() }
    };
    // e a Sistema, com um registro de erro guardado
    let crashed = State { crash_line: Some("24/12 às 14:32 · src/win/app/guerra.rs:1204".into()), ..st.clone() };
    let rules = State { war_page: 1, ..st.clone() };
    let desk = State { war_map: panel::WAR_DESK, ..st.clone() };
    let daily = State { war_map: panel::WAR_DAILY, ..st.clone() };
    let [boss, boss2, boss3] = [0, 1, 2].map(|n| State { war_page: 2, boss: n, boss_level: 1, ..st.clone() });
    let pirate = State { duel_page: 1, fighter: crate::duel::Who::Pirate, duel_scene: 3, ..st.clone() };
    let viking = State { fighter: crate::duel::Who::Viking, duel_scene: 4, ..st.clone() };
    let astro = State { fighter: crate::duel::Who::Astronaut, duel_scene: 2, ..pirate.clone() };
    for (tab, name, st) in TABS.iter().map(|t| (*t, t.name(), &st)).chain([(Tab::Online, "Teste", &testing), (Tab::System, "Registro", &crashed), (Tab::War, "Regras", &rules), (Tab::War, "Sua tela", &desk), (Tab::War, "Mapa do dia", &daily), (Tab::War, "Chefão", &boss), (Tab::War, "Chefão no trem", &boss2), (Tab::War, "Chefão no escritório", &boss3), (Tab::Duel, "Lutadores", &pirate), (Tab::Duel, "Duelo de viking", &viking), (Tab::Duel, "Duelo no telhado", &astro)]) {
        let ui = Ui { tab, hover: hover.iter().find(|(t, _)| *t == tab).and_then(|x| x.1), t: 2100 };
        // na Guerra, a partida do cartaz corre um pouco antes da foto (`CLAWD_PANEL_WAIT` quadros)
        let wait = std::env::var("CLAWD_PANEL_WAIT").ok().and_then(|v| v.parse().ok()).unwrap_or(150);
        for i in 0..if tab == Tab::War { wait } else { 0 } {
            panel::draw(&mut canvas, &mut backdrop, view, st, &Ui { t: i * 33, ..ui }, &mut glyphs);
        }
        let ui = if tab == Tab::War { Ui { t: wait * 33, ..ui } } else { ui };
        panel::draw(&mut canvas, &mut backdrop, view, st, &ui, &mut glyphs);
        let mut scene = Canvas::new(w, h);
        for y in 0..h {
            let q = y as f32 / h as f32;
            let c = |a: f32, b: f32| (a + (b - a) * q) as u32;
            scene.fill(0, y as i32, w as i32, y as i32 + 1, 0xff000000 | (c(58.0, 22.0) << 16) | (c(72.0, 30.0) << 8) | c(104.0, 52.0));
        }
        scene.draw_over(&canvas, 24, 24);
        let mut rgb = Vec::with_capacity(w * h * 3);
        for p in &scene.px {
            rgb.extend([(p >> 16) as u8, (p >> 8) as u8, *p as u8]);
        }
        shots.push((name.to_string(), rgb));
    }
    // quanto custa um quadro animado (aba Aparência), com o fundo já pronto
    let start = std::time::Instant::now();
    for i in 0..20 {
        let ui = Ui { tab: Tab::Look, hover: None, t: i * 66 };
        panel::draw(&mut canvas, &mut backdrop, view, &st, &ui, &mut glyphs);
    }
    eprintln!("quadro da aba Aparência: {:.1} ms", start.elapsed().as_secs_f64() * 1000.0 / 20.0);
    // e a da Guerra: trocar de mapa e cada quadro da partida
    let snow = State { war_map: 3, ..st.clone() };
    let mut cost: Vec<f64> = (0..300u64)
        .map(|i| {
            let start = std::time::Instant::now();
            panel::draw(&mut canvas, &mut backdrop, view, &snow, &Ui { tab: Tab::War, hover: None, t: 90_000 + i * 33 }, &mut glyphs);
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    let first = cost.remove(0);
    cost.sort_by(f64::total_cmp);
    eprintln!("aba Guerra: mapa novo {first:.0} ms, quadro {:.1} ms, o pior {:.0} ms", cost[cost.len() / 2], cost[cost.len() - 1]);

    let wanted: Vec<_> = glyphs.wanted.iter().map(|(t, p)| serde_json::json!([t, p])).collect();
    std::fs::write(format!("{dir}/wanted.json"), serde_json::to_string(&wanted).unwrap()).unwrap();
    let names: Vec<_> = shots.iter().map(|(n, _)| n.clone()).collect();
    std::fs::write(format!("{dir}/panel.json"), serde_json::json!({"w": w, "h": h, "tabs": names}).to_string()).unwrap();
    let bin: Vec<u8> = shots.into_iter().flat_map(|(_, b)| b).collect();
    std::fs::write(format!("{dir}/panel.bin"), bin).unwrap();
}

/* ---------- Folha de visuais (enfeites, acessórios) ---------- */

/// Desenha várias versões do Clawd lado a lado numa imagem só (sem texto), para conferir os
/// enfeites: `CLAWD_SHEET=arquivo.rgba cargo test sheet_preview -- --ignored`, e depois
/// `python3 tools/sheet_png.py arquivo.rgba saída.png`.
#[test]
#[ignore]
fn sheet_preview() {
    use crate::season::Season;
    let Ok(out) = std::env::var("CLAWD_SHEET") else { return };
    let scale = 6.0;
    let mut looks: Vec<Frame> = Vec::new();
    let base = |kind, action, t| Frame {
        x: 0.0,
        feet: 0.0,
        action,
        t,
        flip: false,
        eyes: (0.0, 0.0),
        bubble: None,
        turbo: false,
        body: sprite::ORANGE,
        kind,
        skin: sprite::Skin::None,
        tag: None,
        hp: None,
        catch_pad: false,
        season: Season::None,
        fall: false,
        clock: 0,
        face: crate::life::Face::Normal,
        night: false,
        tie: false,
        dream: 0,
        armed: false,
    };
    let set = std::env::var("CLAWD_SHEET_SET").unwrap_or_default();
    if set == "skins" {
        for kind in [sprite::Kind::Clawd, sprite::Kind::Cat] {
            looks.extend(sprite::SKINS.into_iter().map(|skin| Frame { skin, ..base(kind, Action::Idle, 300) }));
        }
        sheet(&out, &looks, scale, sprite::SKINS.len() / 2);
        return;
    }
    if !set.is_empty() {
        // CLAWD_SHEET_SET=Eat,Sulk: cada ação em 6 momentos, Clawd e gatinho
        for name in set.split(',') {
            let Some(action) = crate::behavior::BRAIN.iter().map(|(a, _)| *a).chain(LIFE_ACTIONS).find(|a| format!("{a:?}") == name) else { continue };
            for kind in [sprite::Kind::Clawd, sprite::Kind::Cat] {
                let mut one = || 0.5;
                let total = crate::behavior::duration(action, &mut one).unwrap_or(3000);
                for i in 0..6 {
                    looks.push(base(kind, action, total * i / 6 + 50));
                }
            }
        }
        sheet(&out, &looks, scale, 12);
        return;
    }
    for kind in [sprite::Kind::Clawd, sprite::Kind::Cat] {
        for (i, season) in [Season::Christmas, Season::NewYear, Season::Carnival, Season::Easter, Season::June, Season::Halloween].into_iter().enumerate() {
            let mut f = base(kind, Action::Idle, 400 * i as u64);
            f.season = season;
            f.fall = season.fall().is_some();
            f.clock = 3000 + 700 * i as u64;
            looks.push(f);
        }
    }
    sheet(&out, &looks, scale, 6);
}

/// Ações novas que a folha sabe achar pelo nome (além das do cérebro).
const LIFE_ACTIONS: [Action; 18] = [
    Action::Eat,
    Action::Sulk,
    Action::Hungry,
    Action::Sneeze,
    Action::Hiccup,
    Action::Trip,
    Action::Popcorn,
    Action::Peek,
    Action::Sit,
    Action::Climb,
    Action::Hang,
    Action::Pounce,
    Action::ChaseTail,
    Action::Tug,
    Action::Gift,
    Action::Hug,
    Action::Count,
    Action::Build,
];

/// Junta os quadros numa grade e grava `largura, altura` (u32) seguidos dos pixels ARGB.
fn sheet(out: &str, frames: &[Frame], scale: f32, cols: usize) {
    let work = Rect::new(-2000.0, -2000.0, 2000.0, 2000.0);
    let shots: Vec<Canvas> = frames
        .iter()
        .map(|f| {
            let mut c = Canvas::new(1, 1);
            render::render(&mut c, f, scale, &work, &mut NoText);
            c
        })
        .collect();
    let (cw, ch) = (shots.iter().map(|c| c.w).max().unwrap_or(1) + 16, shots.iter().map(|c| c.h).max().unwrap_or(1) + 16);
    let rows = frames.len().div_ceil(cols);
    let mut all = Canvas::new(cw * cols, ch * rows);
    all.px.fill(0xff2a2540);
    for (i, c) in shots.iter().enumerate() {
        let (x, y) = ((i % cols) * cw + (cw - c.w) / 2, (i / cols) * ch + (ch - c.h) - 8);
        all.draw_over(c, x as i32, y as i32);
    }
    let mut bytes = Vec::with_capacity(8 + all.px.len() * 4);
    bytes.extend_from_slice(&(all.w as u32).to_le_bytes());
    bytes.extend_from_slice(&(all.h as u32).to_le_bytes());
    for p in &all.px {
        bytes.extend_from_slice(&p.to_le_bytes());
    }
    std::fs::write(out, bytes).unwrap();
}

/// As novidades da guerra paradas numa folha: o menu de armas, a corda, a furadeira, a parede e uma
/// fala. `CLAWD_WAR_DIR=pasta cargo test --release war_moments -- --ignored`, duas vezes, com
/// `python3 tools/war_gif.py pasta` no meio, e depois `python3 tools/war_gif.py pasta docs novidades`.
#[test]
#[ignore]
fn war_moments() {
    use crate::field::{Cam, Field, Info, Side};
    use crate::war::{Input, War, Weapon};
    let Ok(dir) = std::env::var("CLAWD_WAR_DIR") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut glyphs = Glyphs::load(&dir);
    let side = |name: &str, color, kind, skin| Side { name: name.into(), color, kind, skin };
    let sides = [side("Vini", sprite::ORANGE, sprite::Kind::Clawd, sprite::Skin::Helmet), side("Ana", sprite::PALETTE[1], sprite::Kind::Cat, sprite::Skin::Pirate)];
    let none = Input::default();
    let (mut bin, mut size) = (Vec::new(), (0, 0));
    for scene in 0..6 {
        let mut war = War::new(crate::warmap::Map::Cave, 4);
        war.rename(0, &["Ana", "Bia", "Caio"].map(String::from));
        let run = |war: &mut War, n: usize, i: Input| (0..n).for_each(|_| war.step(i));
        while war.acting().team != 0 {
            run(&mut war, 1, Input { skip: true, ..none });
            run(&mut war, 1, none);
        }
        run(&mut war, 200, none);
        let pick = [Weapon::Grenade, Weapon::Rope, Weapon::Drill, Weapon::Wall, Weapon::Grenade, Weapon::Fan][scene];
        let mut target = None;
        run(&mut war, 3, Input { weapon: Some(pick), ..none });
        let me = war.active;
        match scene {
            1 => {
                war.fighters[me].aim = 65.0;
                run(&mut war, 1, Input { fire: true, ..none });
                run(&mut war, 12, Input { up: true, right: true, ..none });
                run(&mut war, 25, Input { right: true, ..none });
            }
            2 => {
                war.fighters[me].aim = -35.0;
                run(&mut war, 1, Input { fire: true, ..none });
                run(&mut war, 55, none);
            }
            3 => {
                let (x, y) = (war.fighters[me].x, war.fighters[me].y);
                target = Some((x + 20.0, y - 11.0));
                run(&mut war, 1, Input { fire: true, target, ..none });
                run(&mut war, 20, none);
                target = Some((x - 20.0, y - 11.0));
            }
            4 => {
                war.fighters[me].aim = -80.0;
                run(&mut war, 3, Input { fire: true, ..none });
                for _ in 0..2000 {
                    run(&mut war, 1, none);
                    if war.news.is_some() {
                        break;
                    }
                }
                run(&mut war, 10, none);
            }
            _ => {}
        }
        let mut cam = Cam::new(war.map.size(), std::env::var("CLAWD_WAR_SIZE").ok().and_then(|v| v.parse().ok()).unwrap_or(1), 2);
        (0..200).for_each(|_| {
            cam.follow(&war, 32.0);
        });
        let mut field = Field::new(&war, &cam);
        let mut c = Canvas::new(1, 1);
        let mouse = (scene == 0).then(|| (cam.size().0 / 2, cam.size().1 / 2 - 14));
        field.draw(&mut c, &war, &Info { sides: &sides, me: 0, online: false, notice: None, focused: true, target, calm: false, volume: 2, menu: scene == 0, mouse, ask: None, replay: None, card: None }, &cam, &mut glyphs);
        size = (c.w, c.h);
        bin.extend(c.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]));
    }
    std::fs::write(format!("{dir}/war.bin"), bin).unwrap();
    std::fs::write(format!("{dir}/war.json"), serde_json::json!({ "w": size.0, "h": size.1, "frames": 6 }).to_string()).unwrap();
    std::fs::write(format!("{dir}/wanted.json"), serde_json::to_string(&glyphs.wanted).unwrap()).unwrap();
}

/// As armas que vieram do Worms, cada uma no meio da ação. `CLAWD_WAR_DIR=pasta cargo test --release
/// war_arsenal -- --ignored`, duas vezes, com `python3 tools/war_gif.py pasta` no meio, e depois
/// `python3 tools/war_gif.py pasta docs worms`.
#[test]
#[ignore]
fn war_arsenal() {
    use crate::field::{Cam, Field, Info, Side};
    use crate::war::{Input, War, Weapon};
    let Ok(dir) = std::env::var("CLAWD_WAR_DIR") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut glyphs = Glyphs::load(&dir);
    let side = |name: &str, color, kind, skin| Side { name: name.into(), color, kind, skin };
    let sides = [side("Vini", sprite::ORANGE, sprite::Kind::Clawd, sprite::Skin::Helmet), side("Ana", sprite::PALETTE[1], sprite::Kind::Cat, sprite::Skin::Pirate)];
    let none = Input::default();
    let (mut bin, mut size) = (Vec::new(), (0, 0));
    let picks = [Weapon::Rope, Weapon::Sticky, Weapon::Mole, Weapon::Pigeon, Weapon::Stink, Weapon::Cooker];
    for pick in picks {
        // um campo arrumado: chão, uma prateleira em cima e um pilar pendurado nela
        let mut war = War::new(crate::warmap::Map::Isles, 4);
        war.rename(0, &["Ana", "Bia", "Caio"].map(String::from));
        let (w, h) = (war.world.land.w, war.world.land.h);
        war.world.land.rect(0, 0, w, h, 0);
        war.world.land.rect(200, 250, 420, h - 250, 1);
        war.world.land.rect(300, 130, 200, 18, 1);
        war.world.land.rect(372, 148, 12, 34, 1);
        war.props.clear();
        war.wind = 0.0;
        war.turn = 5;
        war.ammo.iter_mut().for_each(|a| a.fill(2));
        while war.acting().team != 0 {
            war.active = (war.active + 1) % war.fighters.len();
        }
        let me = war.active;
        let n = war.fighters.len();
        for (i, f) in war.fighters.iter_mut().enumerate() {
            let x = if i == me { 345.0 } else if i == n - 1 { 440.0 } else if i == n - 2 { 462.0 } else { 215.0 + 12.0 * i as f32 };
            (f.x, f.y, f.vx, f.vy, f.grounded, f.dir) = (x, 250.0, 0.0, 0.0, true, if i == me { 1.0 } else { -1.0 });
        }
        let run = |war: &mut War, n: usize, i: Input| (0..n).for_each(|_| war.step(i));
        run(&mut war, 180, none);
        run(&mut war, 3, Input { weapon: Some(pick), ..none });
        let mut target = None;
        let (aim, hold, wait) = match pick {
            Weapon::Rope => (80.0, 1, 0),
            Weapon::Sticky => (62.0, 55, 60),
            Weapon::Mole => (-18.0, 20, 16),
            Weapon::Pigeon => (60.0, 1, 18),
            Weapon::Stink => (35.0, 27, 36),
            _ => (40.0, 17, 0),
        };
        war.fighters[me].aim = aim;
        if pick == Weapon::Pigeon {
            target = Some((440.0, 245.0));
        }
        run(&mut war, hold, Input { fire: true, target, ..none });
        run(&mut war, wait, none);
        while pick == Weapon::Cooker && !war.shells.iter().any(|s| s.whistling()) {
            run(&mut war, 1, none);
        }
        if pick == Weapon::Rope {
            run(&mut war, 22, Input { up: true, right: true, ..none });
            for _ in 0..400 {
                let vx = war.acting().vx;
                run(&mut war, 1, Input { right: vx >= 0.0, left: vx < 0.0, ..none });
                if !war.bends.is_empty() && war.acting().x > 395.0 {
                    break;
                }
            }
        }
        let mut cam = Cam::new(war.map.size(), 1, 2);
        let mut field = Field::new(&war, &cam);
        let mut c = Canvas::new(1, 1);
        let info = Info { sides: &sides, me: 0, online: false, notice: None, focused: true, target: None, calm: false, volume: 2, menu: false, mouse: None, ask: None, replay: None, card: None };
        cam.look(400.0, 190.0);
        for _ in 0..16 {
            // uns quadros a mais, para a fumaça aparecer
            field.draw(&mut c, &war, &info, &cam, &mut glyphs);
            run(&mut war, 1, none);
        }
        size = (c.w, c.h);
        bin.extend(c.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]));
    }
    std::fs::write(format!("{dir}/war.bin"), bin).unwrap();
    std::fs::write(format!("{dir}/war.json"), serde_json::json!({ "w": size.0, "h": size.1, "frames": picks.len() }).to_string()).unwrap();
    std::fs::write(format!("{dir}/wanted.json"), serde_json::to_string(&glyphs.wanted).unwrap()).unwrap();
}

/// Uma luta de chefão, dois robôs contra ele, na janelinha: cada golpe dele e a fase brava.
///
/// Roda como `war_preview`, mas `CLAWD_BOSS` (0 a 2) escolhe o chefe e `CLAWD_BOSS_LEVEL` (0 a 2) a
/// dificuldade. Guarda só o fim de cada vez e a parte do chefe, para não passar um minuto olhando o robô pensar;
/// com `CLAWD_BOSS_ALL=1`, tudo.
#[test]
#[ignore]
fn boss_preview() {
    use crate::field::{Cam, Field, Info, Side};
    use crate::war::{Bot, Level, Phase, Rules, War, BOSSES};
    let Ok(dir) = std::env::var("CLAWD_WAR_DIR") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut glyphs = Glyphs::load(&dir);
    let num = |name: &str, or: u64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let kind = BOSSES[num("CLAWD_BOSS", 0) as usize % BOSSES.len()];
    let level = [Level::Easy, Level::Normal, Level::Hard][num("CLAWD_BOSS_LEVEL", 0) as usize % 3];
    let (seed, turns, all) = (num("CLAWD_WAR_SEED", 4), num("CLAWD_WAR_TURNS", 99) as u32, num("CLAWD_BOSS_ALL", 0) == 1);
    let mut war = War::with_boss(kind, level, seed, Rules::default());
    let mut cam = Cam::new(war.map.size(), 1, 2);
    let mut field = Field::new(&war, &cam);
    let mut bots = [Bot::new(Level::Normal, seed), Bot::new(Level::Normal, seed + 1)];
    let side = |name: &str, color, kind, skin| Side { name: name.into(), color, kind, skin };
    let sides = [side("Vini", sprite::ORANGE, sprite::Kind::Clawd, sprite::Skin::Helmet), side("Ana", sprite::PALETTE[1], sprite::Kind::Cat, sprite::Skin::Pirate)];
    let mut c = Canvas::new(1, 1);
    let (mut bin, mut frames, mut log) = (Vec::new(), 0, Vec::new());
    let (mut calm, mut acting) = (0, false);
    for i in 0.. {
        if war.turn > turns || matches!(war.phase, Phase::Over { at, .. } if war.now > at + 2000) {
            break;
        }
        let input = bots[war.acting().team].input(&war);
        war.step(input);
        if i % 2 == 0 {
            cam.follow(&war, 32.0);
        }
        let busy = war.boss_busy();
        if busy && !acting {
            log.push((frames, war.turn, war.foe().and_then(|b| b.act).map(|a| a.0)));
        }
        acting = busy;
        let still = matches!(war.phase, Phase::Turn { .. }) && war.now > war.turn_at + 900 && war.charge.is_none();
        calm = if still { calm + 1 } else { 0 };
        if i % 5 > 0 || (!all && calm > 25) {
            continue;
        }
        field.repaint(&war);
        war.dirty.clear();
        let info = Info { sides: &sides, me: 0, online: true, notice: None, focused: true, target: input.target, calm: false, volume: 2, menu: false, mouse: None, ask: None, replay: None, card: None };
        field.draw(&mut c, &war, &info, &cam, &mut glyphs);
        bin.extend(c.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]));
        frames += 1;
    }
    eprintln!("{}: {frames} quadros, {} vezes, ganhou {}, {log:?}", kind.name(), war.turn, war.won(0));
    std::fs::write(format!("{dir}/war.bin"), bin).unwrap();
    std::fs::write(format!("{dir}/war.json"), serde_json::json!({ "w": c.w, "h": c.h, "frames": frames }).to_string()).unwrap();
    std::fs::write(format!("{dir}/wanted.json"), serde_json::to_string(&glyphs.wanted).unwrap()).unwrap();
}

/// Uma Guerra de Clawds de verdade (computador contra computador) na janelinha.
///
/// `CLAWD_WAR_DIR=pasta cargo test --release war_preview -- --ignored`, duas vezes, com
/// `python3 tools/war_gif.py pasta` entre elas, e depois `python3 tools/war_gif.py pasta docs`.
/// `CLAWD_WAR_MAP` (0 a 8), `CLAWD_WAR_SEED`, `CLAWD_WAR_TURNS` e `CLAWD_WAR_TWIST` (regra maluca) escolhem o jogo; com
/// `CLAWD_WAR_WHOLE=1` sai o mapa inteiro, um quadro só.
#[test]
#[ignore]
fn war_preview() {
    use crate::field::{Cam, Field, Info, Side};
    use crate::war::{Bot, Level, Phase, War};
    use crate::warmap;
    let Ok(dir) = std::env::var("CLAWD_WAR_DIR") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut glyphs = Glyphs::load(&dir);
    let num = |name: &str, or: u64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let map = warmap::PLACES[num("CLAWD_WAR_MAP", 0) as usize % warmap::PLACES.len()];
    let (seed, turns, whole) = (num("CLAWD_WAR_SEED", 4), num("CLAWD_WAR_TURNS", 4) as u32, num("CLAWD_WAR_WHOLE", 0) == 1);
    let mut war = War::with_rules(map, seed, crate::war::Rules::from_picks([2, 1, 1, 1, 1, num("CLAWD_WAR_TWIST", 0)]));
    let mut cam = Cam::new(map.size(), 1, 2);
    if whole {
        (cam.s, cam.vw, cam.vh) = (1, map.size().0, map.size().1);
    }
    let mut field = Field::new(&war, &cam);
    let mut bot = Bot::new(Level::Hard, seed);
    let side = |name: &str, color, kind, skin| Side { name: name.into(), color, kind, skin };
    let sides = [side("Vini", sprite::ORANGE, sprite::Kind::Clawd, sprite::Skin::Helmet), side("Ana", sprite::PALETTE[1], sprite::Kind::Cat, sprite::Skin::Pirate)];
    let mut c = Canvas::new(1, 1);
    let (mut bin, mut frames, mut slowest, mut shots) = (Vec::new(), 0, 0, Vec::new());
    for i in 0.. {
        if war.turn > turns || (whole && i > 150) || matches!(war.phase, Phase::Over { at, .. } if war.now > at + 2000) {
            break;
        }
        let input = if whole { Default::default() } else { bot.input(&war) };
        let turning = matches!(war.phase, Phase::Turn { .. });
        war.step(input);
        if turning && war.phase == Phase::Flying {
            shots.push(war.weapon.name());
        }
        if i % 2 == 0 {
            cam.follow(&war, 32.0);
        }
        if i % 5 > 0 || (whole && i < 150) {
            continue;
        }
        let t = std::time::Instant::now();
        field.repaint(&war);
        war.dirty.clear();
        let info = Info { sides: &sides, me: 0, online: true, notice: None, focused: true, target: input.target, calm: false, volume: 2, menu: false, mouse: None, ask: None, replay: None, card: None };
        field.draw(&mut c, &war, &info, &cam, &mut glyphs);
        slowest = slowest.max(t.elapsed().as_micros());
        bin.extend(c.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]));
        frames += 1;
    }
    eprintln!("{}: {frames} quadros, desenhar no máximo {slowest} µs, {} turnos, {shots:?}", map.name(), war.turn);
    std::fs::write(format!("{dir}/war.bin"), bin).unwrap();
    std::fs::write(format!("{dir}/war.json"), serde_json::json!({ "w": c.w, "h": c.h, "frames": frames }).to_string()).unwrap();
    std::fs::write(format!("{dir}/wanted.json"), serde_json::to_string(&glyphs.wanted).unwrap()).unwrap();
}
