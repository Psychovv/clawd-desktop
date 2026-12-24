//! A aba Duelo, irmã da Guerra: em cima, um cartaz com uma luta de verdade rolando (você contra o
//! robô); embaixo, o treino, o seu lutador, os colegas, o ranking e o torneio. Na outra parte da aba
//! se escolhe o lutador e o cenário.

use std::cell::RefCell;

use super::arena::{sides, GOLD, INK};
use super::*;
use crate::duel::{self, Bot, Duel, Finish, Stage, Who, ARENA_W, FIGHTERS};
use crate::field::Side;
use crate::ring::{self, scenes::{self, Scene, SCENES}};

/// Altura do cartaz.
const TALL: f32 = 236.0;
/// Onde fica o chão do ringue (o que vem abaixo, o cartão de treinar cobre).
const FLOOR: f32 = 194.0;
/// Passo da luta, o mesmo do treino.
const STEP_MS: u64 = 16;
/// Ficou muito tempo parado: não corre atrás do prejuízo.
const LAG_MS: u64 = 250;
/// Os três treinos: quantos rounds e a cor do botão.
const MODES: [(&str, u8, u32); 3] = [("Luta única", 1, 0xff3f9a68), ("Melhor de 3", 3, ACCENT), ("Melhor de 5", 5, 0xffc2453d)];

/// A luta do cartaz.
struct Fight {
    duel: Duel,
    bots: [Bot; 2],
    /// Até que hora do painel já andou, e o relógio de dentro da luta.
    at: Option<u64>,
    now: u64,
}

impl Fight {
    fn new(me: Who, scene: Scene) -> Fight {
        let seed = arena::fresh();
        let mut f = Fight { duel: against(me, scene, seed, 0), bots: [Bot::new(seed), Bot::new(seed ^ 0x5bd1)], at: None, now: 0 };
        // pula a contagem e já abre no meio da troca de golpes
        while f.duel.stage() == Stage::Countdown {
            f.step();
        }
        for _ in 0..90 {
            f.step();
        }
        f
    }

    fn step(&mut self) {
        self.now += STEP_MS;
        let inputs = [self.bots[0].input(&self.duel, 0, self.now), self.bots[1].input(&self.duel, 1, self.now)];
        self.duel.tick(inputs, self.now);
        if self.duel.stage() == Stage::Over {
            let v = self.duel.view();
            self.duel = against(v.fighters[0].who, v.scene, self.now / 1000, self.now);
        }
    }

    fn run(&mut self, t: u64) {
        let from = self.at.filter(|at| *at <= t).unwrap_or(t).max(t.saturating_sub(LAG_MS));
        let steps = (t - from) / STEP_MS;
        self.at = Some(from + steps * STEP_MS);
        for _ in 0..steps {
            self.step();
        }
    }
}

/// Você contra um robô sorteado.
fn against(me: Who, scene: Scene, seed: u64, now: u64) -> Duel {
    let foe = FIGHTERS[(crate::rng::Rng::new(seed).next() * FIGHTERS.len() as f32) as usize % FIGHTERS.len()];
    Duel::between([me, foe], scene, duel::Rules::new(3), now)
}

thread_local! {
    /// (só a janela do painel desenha, sempre na mesma thread)
    static FIGHT: RefCell<Option<Fight>> = const { RefCell::new(None) };
}

/// Mistura `a` com `b`; `k` de 0 (só `a`) a 256 (só `b`).
fn mix(a: u32, b: u32, k: u32) -> u32 {
    let pair = |a: u32, b: u32| ((a & 0xff00ff) * (256 - k) + (b & 0xff00ff) * k) >> 8 & 0xff00ff;
    pair(a >> 8, b >> 8) << 8 | pair(a, b)
}

/// O fundo: entardecer com lua, montanhas, lanternas e o tablado. `p` é o lado do quadradinho.
fn scenery(c: &mut Canvas, p: i32, floor: i32, t: u64) {
    let (w, h) = (c.w as i32, c.h as i32);
    let sky = [0xff1b1433, 0xff2c1b4a, 0xff4a2458, 0xff7a2f55, 0xffb0484a, 0xffd9724a];
    let band = (floor / sky.len() as i32).max(1);
    for (i, color) in sky.iter().enumerate() {
        let y = i as i32 * band;
        c.fill(0, y, w, if i == sky.len() - 1 { floor } else { y + band }, *color);
    }
    // estrelas piscando
    for i in 0..28 {
        let (x, y) = ((i * 97 + 31) % (w / p).max(1) * p, (i * 53 + 7) % (floor / 2 / p).max(1) * p);
        if (t / 400 + i as u64) % 7 != 0 {
            c.fill(x, y, x + p / 2 + 1, y + p / 2 + 1, 0xffcfc4ee);
        }
    }
    // lua
    let (mx, my, r) = (w * 3 / 4, floor / 3, 11);
    for dy in -r..=r {
        let half = ((r * r - dy * dy) as f32).sqrt() as i32;
        c.fill(mx - half * p, my + dy * p, mx + half * p, my + (dy + 1) * p, 0xfffbe3b0);
    }
    for (dx, dy, s) in [(-5, -3, 3), (3, 2, 4), (-2, 5, 2)] {
        c.fill(mx + dx * p, my + dy * p, mx + (dx + s) * p, my + (dy + s - 1) * p, 0xffefcf98);
    }
    // duas fileiras de montanhas em degraus
    for (color, high, wide, shift) in [(0xff3a1f45, 30, 46, 0), (0xff241536, 18, 34, 17)] {
        let mut x = 0;
        while x < w {
            let n = (x / (2 * p) + shift) % wide;
            let rise = (wide / 2 - (n - wide / 2).abs()) * high / (wide / 2);
            c.fill(x, floor - (rise + 4) * p, x + 2 * p, floor, color);
            x += 2 * p;
        }
    }
    // lanternas penduradas dos lados
    for (i, x) in [w / 14, w / 5, w * 4 / 5, w * 13 / 14].into_iter().enumerate() {
        let sway = if (t / 500 + i as u64) % 2 == 0 { 0 } else { p / 2 };
        let y = floor - (34 - 6 * (i as i32 % 2)) * p;
        c.fill(x, y - 8 * p, x + 1, y, 0xff120b06);
        c.fill(x - 3 * p + sway, y, x + 3 * p + sway, y + 7 * p, 0xffe0503c);
        c.fill(x - p + sway, y + p, x + p + sway, y + 6 * p, 0xffffb04a);
        c.fill(x - 2 * p + sway, y - p, x + 2 * p + sway, y, INK);
        c.fill(x - 2 * p + sway, y + 7 * p, x + 2 * p + sway, y + 8 * p, INK);
    }
    // tablado de madeira
    c.fill(0, floor, w, h, 0xff5a3524);
    c.fill(0, floor, w, floor + p, 0xffb4744a);
    let mut x = 0;
    while x < w {
        c.fill(x, floor + p, x + 1, h, 0xff3a2016);
        x += 22 * p;
    }
}

/// O que se grita no meio do ringue.
fn shout(view: &duel::View) -> Option<&'static str> {
    if view.flash.is_some() {
        return Some("SUPER!");
    }
    match view.stage {
        Stage::Countdown => Some("PREPARAR…"),
        Stage::Fight => (view.stage_t < 700).then_some("LUTA!"),
        Stage::RoundEnd | Stage::End => view.finish.map(|f| match f {
            Finish::Ko => "K.O.!",
            Finish::Perfect => "PERFEITO!",
            Finish::Time => "TEMPO!",
        }),
        Stage::Over => None,
    }
}

/// Um quadro da luta, de `w` × `h` pixels.
fn frame(view: &duel::View, (w, h): (i32, i32), floor: i32, s: f32, fighters: &[Side; 2], t: u64) -> Canvas {
    let mut c = Canvas::new(w.max(1) as usize, h.max(1) as usize);
    let p = ((2.0 * s).round() as i32).max(1);
    scenery(&mut c, p, floor, t);
    if let Some(step) = view.scene.phase(t) {
        c.fill(0, 0, w, floor, 0xff141220);
        scenes::draw(&mut c, view.scene, scenes::Place { x: 0, y: 0, w, h: floor, s: p as f32 }, step);
    }
    // o maior zoom inteiro em que a arena cabe
    let k = (w * 24 / 25 / ARENA_W as i32).clamp(1, (3.0 * s).round().max(1.0) as i32);
    let shake = (view.shake * k as f32).round() as i32;
    let left = (w - ARENA_W as i32 * k) / 2 + shake;
    let at = |x: f32, y: f32| (left + (x * k as f32).round() as i32, floor - (y * k as f32).round() as i32);
    if view.flash.is_some() {
        for px in &mut c.px {
            *px = mix(*px, 0xff000000, 150);
        }
    }
    ring::flying(&mut c, view, [fighters[0].color, fighters[1].color], k as f32, at);
    for (i, f) in view.fighters.iter().enumerate() {
        let side = &fighters[i];
        let (x, y) = at(f.x, f.y);
        // sombra no tablado
        let (sx, _) = at(f.x, 0.0);
        c.fill(sx + 3 * k, floor, sx + 17 * k, floor + p, 0xff3a2016);
        let mut pt = Painter::new(&mut c, x as f32, y as f32 - sprite::H * k as f32, k as f32, f.facing < 0);
        pt.body = side.color;
        (pt.kind, pt.skin) = f.who.dress(side.skin);
        pt.armed = true;
        sprite::draw(&mut pt, f.action, f.t, (0.0, 0.0));
        // a vida em cima da cabeça
        let (bx, by) = (x + 2 * k, y - (sprite::H as i32 + 5) * k);
        let bw = 16 * k;
        c.fill(bx - 1, by - 1, bx + bw + 1, by + 2 * k + 1, INK);
        let fill = (bw as f32 * f.hp.clamp(0.0, 1.0)).round() as i32;
        let color = if f.hp > 0.5 { 0xff4ade80 } else if f.hp > 0.25 { 0xfffacc15 } else { 0xffef4444 };
        c.fill(bx, by, bx + fill, by + 2 * k, color);
    }
    if let Some(sp) = view.spark.filter(|sp| sp.age < 220) {
        let (x, y) = at(sp.x, sp.y);
        let grow = 1.0 + sp.age as f32 / 150.0;
        let (size, color) = match sp.kind {
            1 => (2.5, 0xff93c5fd),
            2 => (5.0, 0xfffde68a),
            3 => (3.5, 0xffd5dbe3),
            _ => (3.5, 0xfffde68a),
        };
        ring::burst(&mut c, x, y, (size * grow * k as f32) as i32, color, 0xffffffff);
    }
    // embaixo se desmancha no fundo do painel
    let fade = h - floor;
    for y in floor.max(0)..h {
        let q = ((y - floor) * 256 / fade.max(1)) as u32;
        let row = y as usize * c.w;
        for px in &mut c.px[row..row + c.w] {
            *px = mix(*px, BG, q.min(256));
        }
    }
    c
}

/// O cartaz: a luta rolando, o nome do jogo e o seu título.
pub(super) fn poster<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    // o que a janela tem a mais de altura fica com o cartaz
    let more = cx.h - H;
    let (x0, y0) = (cx.d(SIDEBAR).round() as i32 + 1, cx.d(0.0).round() as i32 + 1);
    let (x1, y1) = (cx.d(cx.w).round() as i32 - 1, cx.d(TALL + more).round() as i32);
    let floor = cx.d(FLOOR + more).round() as i32 - y0;
    let (picture, view) = FIGHT.with_borrow_mut(|slot| {
        // o cartaz mostra o cenário escolhido (sorteado: o entardecer de sempre)
        let scene = if st.duel_scene == 0 { Scene::Ring } else { Scene::picked(st.duel_scene, 0) };
        let now = slot.as_ref().map(|f| f.duel.view()).map(|v| (v.fighters[0].who, v.scene));
        if now != Some((st.fighter, scene)) {
            *slot = None;
        }
        let fight = slot.get_or_insert_with(|| Fight::new(st.fighter, scene));
        if !st.reduced && !st.dueling {
            fight.run(cx.ui.t);
        }
        let view = fight.duel.view();
        (frame(&view, (x1 - x0, y1 - y0), floor, cx.s, &sides(st), if st.reduced { 0 } else { cx.ui.t }), view)
    });
    cx.picture(&picture, x0, y0, [0.0, (RADIUS - 1.0) * cx.s, 0.0, 0.0]);

    let shine = if st.reduced { -99 } else { (cx.ui.t % 5200 / 28) as i32 - 6 };
    cx.logo("DUELO", CX, 24.0, 4.0, [0xfffff0a0, 0xffffc83d, 0xfff08a3c], shine);
    cx.logo("DE CLAWDS", CX, 62.0, 2.0, [0xffffffff, 0xffffe3d3, 0xffffb898], shine - 12);
    let r = &st.record;
    let title = skins::title(r.wins);
    let line = if title.is_empty() { "Sem título ainda".to_string() } else { format!("Título: {title}") };
    cx.over(&line, CX, 90.0, 12.5, 0xffe6e3da, true);
    let mut line = format!("{}, {}", plural(r.wins, "vitória", "vitórias"), plural(r.losses, "derrota", "derrotas"));
    if r.best_streak > 1 {
        line.push_str(&format!(", recorde de {} seguidas", r.best_streak));
    }
    cx.over(&line, CX, 109.0, 12.0, 0xffe6e3da, false);
    let pages = [("Lutar", Act::DuelPage(0), st.duel_page == 0), ("Lutador e cenário", Act::DuelPage(1), st.duel_page != 0)];
    let w = pages.iter().map(|(l, ..)| cx.measure(l, 13.0, true).0 + 26.0).sum::<f32>() + 6.0;
    cx.segments(cx.w - 18.0 - w, 54.0, &pages);
    if let Some(big) = shout(&view) {
        let mid = CX + cx.cw / 2.0;
        for (dx, dy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 3.0)] {
            cx.write_center(big, mid + dx, 108.0 + more + dy, 24.0, INK, true);
        }
        cx.write_center(big, mid, 108.0 + more, 24.0, GOLD, true);
    }
}

pub(super) fn draw<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    let more = cx.h - H;
    if st.duel_page != 0 {
        return pick(cx, st, more);
    }
    play(cx, st, 200.0 + more);
    mine(cx, st, 264.0 + more);
    people(cx, st, 318.0 + more);
    tourney(cx, st, 456.0 + more);
    foot(cx, st, 532.0 + more);
}

/// O cartão de treinar, por cima do pé do cartaz.
fn play<T: TextRaster>(cx: &mut Ctx<T>, st: &State, y: f32) {
    let h = 58.0;
    cx.framed(CX, y, cx.cw, h, 14.0, CARD, if st.dueling { GOLD } else { BORDER });
    if st.dueling {
        cx.label(y, h, "Duelo acontecendo", "Esc no ringue também sai.", cx.cw - 160.0);
        let w = cx.button_w("Sair do duelo");
        cx.button(CX + cx.cw - 18.0 - w, y + 13.0, "Sair do duelo", Look::Danger, Act::QuitDuel, true);
        return;
    }
    let room = 122.0;
    // quanto falta para a próxima skin que sai daqui
    let won = st.record.practice_wins;
    let next = sprite::SKINS.into_iter().filter_map(|skin| match skins::need(skin) {
        Some(skins::Need::Practice(n)) if n > won => Some((n - won, skin.name())),
        _ => None,
    });
    let line = match next.min() {
        Some((left, _)) => format!("mais {left}: skin nova"),
        None => plural(won, "vitória", "vitórias"),
    };
    cx.write_mid("Contra o robô", CX + 14.0, y + h / 2.0 - 9.0, 13.5, TEXT, true);
    cx.write_mid(&line, CX + 14.0, y + h / 2.0 + 9.0, 11.5, MUTED, false);
    let w = (cx.cw - room - 12.0 - 16.0) / 3.0;
    let robot = &sides(st)[1];
    for (i, (label, rounds, color)) in MODES.into_iter().enumerate() {
        let skin = [Skin::None, Skin::Bandana, Skin::General][i];
        cx.arcade((CX + room + i as f32 * (w + 8.0), y + 9.0, w, 42.0), label, color, Act::Practice(rounds), st.can_duel, Some((robot, skin)));
    }
}

/// O lutador na guarda, com a cor e a skin da pessoa, numa caixa.
fn portrait<T: TextRaster>(cx: &mut Ctx<T>, st: &State, who: Who, (x, y, w, h): (f32, f32, f32, f32), zoom: f32, action: Action, t: u64) {
    let mut tmp = Canvas::new((w * cx.s).round().max(1.0) as usize, (h * cx.s).round().max(1.0) as usize);
    let k = zoom * cx.s;
    let (ox, oy) = ((tmp.w as f32 - sprite::W * k) / 2.0, tmp.h as f32 - sprite::H * k - 3.0 * cx.s);
    let mut pt = Painter::new(&mut tmp, ox.round(), oy.round(), k, false);
    (pt.kind, pt.skin) = who.dress(st.skin);
    pt.body = st.body();
    pt.armed = true;
    sprite::draw(&mut pt, action, t, (0.0, 0.0));
    let (dx, dy) = (cx.d(x).round() as i32, cx.d(y).round() as i32);
    cx.c.draw_over(&tmp, dx, dy);
}

/// Com quem você luta, numa linha.
fn mine<T: TextRaster>(cx: &mut Ctx<T>, st: &State, y: f32) {
    let h = 46.0;
    cx.framed(CX, y, cx.cw, h, 12.0, CARD, BORDER);
    portrait(cx, st, st.fighter, (CX + 6.0, y + 2.0, 60.0, h - 4.0), 1.6, Action::Guard, 0);
    cx.write_mid(&format!("Você luta de {}", st.fighter.name()), CX + 72.0, y + 15.0, 13.5, TEXT, true);
    cx.write_mid(st.fighter.about(), CX + 72.0, y + 32.0, 11.5, MUTED, false);
    let w = cx.button_w("Trocar");
    cx.button(CX + cx.cw - 8.0 - w, y + 7.0, "Trocar", Look::Secondary, Act::DuelPage(1), true);
}

/// O golpe que o cartão do lutador mostra quando o mouse passa em cima.
fn pose_of(who: Who) -> Action {
    match who {
        Who::Clawd => Action::Fireball,
        Who::Cat => Action::Claws,
        Who::Pirate => Action::Uppercut,
        Who::Viking => Action::Axe,
        Who::Astronaut => Action::Jet,
    }
}

/// A outra parte da aba: os lutadores, o que o escolhido faz, e o cenário.
fn pick<T: TextRaster>(cx: &mut Ctx<T>, st: &State, more: f32) {
    let (top, gap, h) = (200.0 + more, 8.0, 92.0);
    let w = (cx.cw - 4.0 * gap) / 5.0;
    for (i, who) in FIGHTERS.into_iter().enumerate() {
        let x = CX + i as f32 * (w + gap);
        let (act, on) = (Act::Fighter(i as u8), who == st.fighter);
        let hover = !on && cx.hovered(act);
        let edge = if on { 2.0 } else { 1.0 };
        cx.rect(x - edge, top - edge, w + 2.0 * edge, h + 2.0 * edge, 12.0 + edge, if on { ACCENT } else if hover { MUTED } else { BORDER });
        cx.rect(x, top, w, h, 12.0, if hover { HOVER } else { CARD });
        let action = if hover && !st.reduced { pose_of(who) } else { Action::Guard };
        let t = if hover { cx.ui.t % 900 } else { 0 };
        portrait(cx, st, who, (x + 1.0, top + 4.0, w - 2.0, h - 26.0), 2.6, action, t);
        cx.write_center(who.name(), x + w / 2.0, top + h - 13.0, 13.0, if on { ACCENT } else { TEXT }, true);
        if !on {
            cx.hit(x, top, w, h, act);
        }
    }

    // o escolhido: a frase, o corpo e os golpes
    let who = st.fighter;
    let (y, h) = (top + 104.0, 178.0);
    cx.framed(CX, y, cx.cw, h, 12.0, CARD, BORDER);
    cx.write_mid(who.name(), CX + 18.0, y + 20.0, 15.0, TEXT, true);
    cx.write_mid(who.about(), CX + 18.0, y + 40.0, 12.0, MUTED, false);
    cx.line(CX + 16.0, y + 54.0, cx.cw - 32.0, BORDER);
    let body = who.stats();
    // o pulo é a altura que ele alcança; o alcance, o do soco
    let high = |s: duel::fighters::Stats| s.jump * s.jump / (2.0 * s.gravity);
    let bars = [
        ("Andar", body.walk / 0.12),
        ("Pulo", high(body) / 46.0),
        ("Vida", body.hp / 125.0),
        ("Força", body.power / 1.25),
        ("Alcance", (15.0 + body.reach) / 18.0),
    ];
    let col = 74.0;
    for (i, (what, q)) in bars.into_iter().enumerate() {
        let cy = y + 74.0 + i as f32 * 22.0;
        cx.write_mid(what, CX + 18.0, cy, 12.0, MUTED, false);
        let long = 0.46 * cx.cw - col - 18.0;
        cx.rect(CX + col, cy - 4.0, long, 8.0, 4.0, SIDE_BG);
        cx.rect(CX + col, cy - 4.0, long * q.clamp(0.05, 1.0), 8.0, 4.0, ACCENT);
    }
    let moves = who.moves();
    let mut rows = vec![("L", moves[0]), ("O", moves[1]), ("P", moves[2]), ("I", moves[3])];
    if who == Who::Astronaut {
        rows = vec![("W", "no ar: jato"), ("L", "no ar: tiro para baixo"), ("P", "no ar: meteoro"), ("O", moves[1]), ("I", moves[3])];
    }
    let x = CX + 0.5 * cx.cw;
    let step = 114.0 / rows.len() as f32;
    for (i, (k, what)) in rows.into_iter().enumerate() {
        let cy = y + 61.0 + (i as f32 + 0.5) * step;
        let kw = cx.key(x, cy, k);
        cx.write_mid(what, x + kw + 8.0, cy, 12.5, TEXT, false);
    }

    let y = y + h + 12.0;
    cx.framed(CX, y, cx.cw, 50.0, 12.0, CARD, BORDER);
    cx.write_mid("Cenário", CX + 18.0, y + 25.0, 14.0, TEXT, true);
    let mut options = vec![("Sorteado", Act::DuelScene(0), st.duel_scene == 0)];
    options.extend(SCENES.into_iter().map(|s| (s.name(), Act::DuelScene(s.code() + 1), st.duel_scene == s.code() + 1)));
    let w = options.iter().map(|(l, ..)| cx.measure(l, 13.0, true).0 + 22.0).sum::<f32>() + 6.0;
    cx.chips(CX + cx.cw - 12.0 - w, y + 10.0, &options, 22.0);
    cx.write("Só muda o fundo. Contra um colega, vale o de quem convidou.", CX + 2.0, y + 58.0, 12.0, FAINT, false, None);
}

/// Colegas à esquerda, ranking à direita.
fn people<T: TextRaster>(cx: &mut Ctx<T>, st: &State, y: f32) {
    let lw = (0.5 * cx.cw).round();
    let (rx, rw) = (CX + lw + 14.0, cx.cw - lw - 14.0);
    cx.write("Chamar um colega", CX + 2.0, y, 13.0, MUTED, true, None);
    cx.write("Ranking", rx + 2.0, y, 13.0, MUTED, true, None);
    let (top, rh, max) = (y + 22.0, 36.0, 3usize);
    let peers: Vec<&Peer> = st.people.iter().filter(|p| p.id.is_some()).take(max).collect();
    if peers.is_empty() {
        let line = if st.online { "Ninguém online agora." } else { "Ligue o modo online (aba Online) para duelar com os colegas." };
        cx.write(line, CX + 2.0, top + 4.0, 12.0, FAINT, false, Some(lw));
    } else {
        cx.framed(CX, top, lw, rh * peers.len() as f32, 12.0, CARD, BORDER);
        for (i, p) in peers.iter().enumerate() {
            let ry = top + i as f32 * rh;
            let name: String = p.name.chars().take(14).collect();
            cx.write_mid(&name, CX + 14.0, ry + rh / 2.0, 13.0, TEXT, true);
            let w = cx.button_w("Duelo");
            cx.button(CX + lw - 8.0 - w, ry + 2.0, "Duelo", Look::Primary, Act::Duel(p.id.unwrap_or(0)), st.can_duel);
        }
    }
    let mut rows: Vec<&TeamRow> = st.team.iter().collect();
    rows.sort_by(|a, b| b.wins.cmp(&a.wins).then(b.me.cmp(&a.me)));
    // você sempre aparece, mesmo lá embaixo
    let mut shown: Vec<usize> = (0..rows.len().min(max)).collect();
    if let (Some(m), Some(last)) = (rows.iter().position(|r| r.me).filter(|m| *m >= max), shown.last_mut()) {
        *last = m;
    }
    if shown.is_empty() {
        cx.write("Ninguém no ranking ainda.", rx + 2.0, top + 4.0, 12.0, FAINT, false, Some(rw));
        return;
    }
    cx.framed(rx, top, rw, rh * shown.len() as f32, 12.0, CARD, BORDER);
    for (i, &place) in shown.iter().enumerate() {
        let (row, cy) = (rows[place], top + (i as f32 + 0.5) * rh);
        cx.coin(rx + 22.0, cy, place, row.wins > 0);
        let name: String = row.name.chars().take(12).collect();
        let name = if row.me { format!("{name} (você)") } else { name };
        cx.write_mid(&name, rx + 42.0, cy, 13.0, if row.me { ACCENT } else { TEXT }, row.me);
        let score = format!("{}V", row.wins);
        let w = cx.measure(&score, 12.0, true).0;
        cx.write_mid(&score, rx + rw - 14.0 - w, cy, 12.0, MUTED, true);
    }
}

/// Torneio: chave com os colegas (e robôs para completar).
fn tourney<T: TextRaster>(cx: &mut Ctx<T>, st: &State, y: f32) {
    let h = 56.0;
    let ys = cx.card(y, &[h]);
    if st.tourney_on {
        let w = cx.button_w("Sair");
        cx.label(ys[0], h, "Torneio 🏆", &st.tourney, cx.cw - w - 60.0);
        cx.button(CX + cx.cw - 18.0 - w, ys[0] + 12.0, "Sair", Look::Secondary, Act::Tourney(0), true);
    } else {
        let about = if st.tourney.is_empty() { "Mata-mata. Quem vence ganha skin.".to_string() } else { st.tourney.clone() };
        let (w4, w8) = (cx.button_w("4 lutadores"), cx.button_w("8 lutadores"));
        cx.label(ys[0], h, "Torneio 🏆", &about, cx.cw - w4 - w8 - 60.0);
        let bx = CX + cx.cw - 14.0 - w8;
        cx.button(bx, ys[0] + 12.0, "8 lutadores", Look::Secondary, Act::Tourney(8), st.can_duel);
        cx.button(bx - 8.0 - w4, ys[0] + 12.0, "4 lutadores", Look::Primary, Act::Tourney(4), st.can_duel);
    }
}

/// Embaixo, as teclas, em duas linhas.
fn foot<T: TextRaster>(cx: &mut Ctx<T>, st: &State, y: f32) {
    let [l, o, p, _] = st.fighter.moves();
    let lines: [&[(&[&str], &str)]; 2] = [
        &[(&["A", "D"], "andar/defender"), (&["W"], "pular"), (&["S"], "agachar"), (&["J"], "soco"), (&["K"], "chute")],
        &[(&["U"], "agarrar"), (&["I"], "especial"), (&["L"], l), (&["O"], o), (&["P"], p), (&["Esc"], "sair")],
    ];
    for (n, keys) in lines.into_iter().enumerate() {
        let (mut x, cy) = (CX + 2.0, y + n as f32 * 27.0);
        for (caps, what) in keys {
            for k in caps.iter() {
                x += cx.key(x, cy, k) + 3.0;
            }
            x += 3.0 + cx.write_mid(what, x + 2.0, cy, 11.5, MUTED, false) + 8.0;
        }
    }
}
