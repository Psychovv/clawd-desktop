//! A aba Guerra: em cima, um cartaz com uma partida de verdade rolando no mapa escolhido; embaixo, os
//! mapas, contra quem jogar, os colegas e o ranking. Na outra página, as regras e os nomes do time.

use std::cell::RefCell;

use super::*;
use crate::field::show::Show;
use crate::field::{self, Side};
use crate::warmap::{self, Map};

/// Altura do cartaz na página de jogar e na das regras.
const TALL: f32 = 206.0;
const SHORT: f32 = 98.0;

pub(super) const GOLD: u32 = 0xffffd75e;
pub(super) const INK: u32 = 0xff120b06;
/// Os três robôs: a cor do botão e o que ele veste.
const LEVELS: [(&str, u32, Skin); 3] = [("Fácil", 0xff3f9a68, Skin::None), ("Normal", ACCENT, Skin::Bandana), ("Difícil", 0xffc2453d, Skin::General)];

thread_local! {
    /// A partida do cartaz (só a janela do painel desenha, sempre na mesma thread).
    static SHOW: RefCell<Option<Show>> = const { RefCell::new(None) };
}

/// Uma partida diferente cada vez que o painel abre (nos testes, sempre a mesma).
pub(super) fn fresh() -> u64 {
    if cfg!(test) {
        return 11;
    }
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_millis() as u64)
}

/// O mapa escolhido (nenhum = sorteado).
fn chosen(st: &State) -> Option<Map> {
    match st.war_map {
        0 => None,
        WAR_DESK => Some(Map::Desktop),
        WAR_DAILY => Some(warmap::MAPS[st.war_today as usize % warmap::MAPS.len()]),
        n => warmap::MAPS.get(n as usize - 1).copied(),
    }
}

/// O que cada mapa tem de especial.
fn pitch(map: Map) -> &'static str {
    match map {
        Map::Isles => "Picos, grutas e um barco que sobe com a maré.",
        Map::Cave => "Teto baixo, túneis e estalactites que caem.",
        Map::Snow => "Lago de gelo fino, mamute e avalanche.",
        Map::Desert => "Uma pirâmide para explorar e cactos que espetam.",
        Map::Moon => "Pulo de astronauta e um buraco de minhoca.",
        Map::Cheese => "Queijão furado, ratoeiras e um espeto no alto.",
        Map::Office => "A impressora cospe papel que serve de degrau.",
        Map::Volcano => "Enorme. O vapor joga quem pula nele.",
        Map::Desktop => "Suas janelas viram o campo de batalha.",
        Map::Park => "O maior de todos. O palhaço conta, e o trem fantasma passa.",
        Map::Jungle => "Pirâmide, árvore oca, um ídolo de ouro… e uma cobra gigante.",
    }
}

pub(super) fn sides(st: &State) -> [Side; 2] {
    let me = Side::new(st.name.clone(), st.body(), st.kind, st.skin);
    let robot = me.robot();
    [me, robot]
}

/// Letras do cartaz, 5 × 7, uma linha por byte.
fn letter(c: char) -> [u8; 7] {
    match c {
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        _ => [0; 7],
    }
}

impl<T: TextRaster> Ctx<'_, T> {
    /// Palavra em pixel art com o canto em (x, y); `px` é o lado de cada quadradinho, em pontos.
    /// `shine`: onde está o brilho que passa, em quadradinhos.
    pub(super) fn logo(&mut self, word: &str, x: f32, y: f32, px: f32, tones: [u32; 3], shine: i32) {
        let p = (px * self.s).round().max(1.0) as i32;
        let (x0, y0) = (self.d(x).round() as i32, self.d(y).round() as i32);
        let on: Vec<(i32, i32)> = word
            .chars()
            .enumerate()
            .flat_map(|(n, c)| letter(c).into_iter().enumerate().flat_map(move |(row, bits)| (0..5).filter(move |b| bits >> (4 - b) & 1 == 1).map(move |b| (n as i32 * 6 + b, row as i32))))
            .collect();
        // o contorno (com o pé mais grosso) e depois a cara das letras
        for (cx, cy) in &on {
            self.c.fill(x0 + (cx - 1) * p, y0 + (cy - 1) * p, x0 + (cx + 2) * p, y0 + (cy + 3) * p, INK);
        }
        for (cx, cy) in on {
            let tone = if (cx + cy - shine).abs() < 2 { 0xffffffff } else { tones[[0, 0, 1, 1, 1, 2, 2][cy as usize]] };
            self.c.fill(x0 + cx * p, y0 + cy * p, x0 + (cx + 1) * p, y0 + (cy + 1) * p, tone);
        }
    }

    /// Texto por cima do cartaz, com sombra para dar para ler.
    pub(super) fn over(&mut self, s: &str, x: f32, y: f32, px: f32, color: u32, bold: bool) {
        for (dx, dy) in [(0.0, 1.5), (1.0, 1.0), (-1.0, 1.0), (0.0, -0.5)] {
            self.write(s, x + dx, y + dy, px, 0xc0120b06, bold, Some(self.cw - 120.0));
        }
        self.write(s, x, y, px, color, bold, Some(self.cw - 120.0));
    }

    /// Cola a imagem com o canto em (x, y), em pixels, cortando os cantos: `round` diz o raio de cada
    /// um (cima/esquerda, cima/direita, baixo/direita, baixo/esquerda).
    pub(super) fn picture(&mut self, src: &Canvas, x: i32, y: i32, round: [f32; 4]) {
        let (w, h) = (src.w as f32, src.h as f32);
        for (sy, row) in src.px.chunks_exact(src.w).enumerate() {
            let fy = sy as f32 + 0.5;
            let at = (y as usize + sy) * self.c.w + x as usize;
            for (sx, (p, out)) in row.iter().zip(&mut self.c.px[at..]).enumerate() {
                let fx = sx as f32 + 0.5;
                let r = round[match (fx < w / 2.0, fy < h / 2.0) {
                    (true, true) => 0,
                    (false, true) => 1,
                    (false, false) => 2,
                    (true, false) => 3,
                }];
                let (dx, dy) = ((r - fx.min(w - fx)).max(0.0), (r - fy.min(h - fy)).max(0.0));
                let inside = (r - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
                if dx == 0.0 || dy == 0.0 || inside >= 1.0 {
                    *out = *p;
                } else if inside > 0.0 {
                    let k = (inside * 256.0) as u32;
                    let pair = |a: u32, b: u32| ((a & 0xff00ff) * (256 - k) + (b & 0xff00ff) * k) >> 8 & 0xff00ff;
                    *out = pair(*out >> 8, *p >> 8) << 8 | pair(*out, *p);
                }
            }
        }
    }

    /// Botão de fliperama: gordinho, com a borda de baixo mais escura; com o mouse em cima ele sobe.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn arcade(&mut self, (x, y, w, h): (f32, f32, f32, f32), label: &str, color: u32, act: Act, enabled: bool, who: Option<(&Side, Skin)>) {
        let hover = enabled && self.hovered(act);
        let color = if enabled { color } else { BUTTON };
        let dark = 0xff000000 | (color >> 1 & 0x7f7f7f) + (color >> 3 & 0x1f1f1f);
        let lift = if hover { 2.0 } else { 0.0 };
        self.rect(x, y + 4.0, w, h - 4.0, 9.0, dark);
        self.rect(x, y - lift, w, h - 4.0, 9.0, color);
        // luz na quina de cima
        self.rect(x + 7.0, y + 2.0 - lift, w - 14.0, 1.5, 0.75, if enabled { 0x50ffffff } else { 0x18ffffff });
        let mid = y - lift + (h - 4.0) / 2.0;
        let fg = if enabled { 0xffffffff } else { FAINT };
        let mut cx = x + w / 2.0;
        if let Some((side, skin)) = who {
            let action = if hover { Action::Celebrate } else { Action::Idle };
            self.pet(x + 7.0, y - lift - 7.0, 36.0, h - 1.0, 1.5, side.kind, side.color, skin, action, self.ui.t);
            cx += 18.0;
        }
        self.write_center(label, cx, mid, 13.5, fg, true);
        if enabled {
            self.hit(x, y, w, h, act);
        }
    }

    /// Dado em pixel art, centrado em (cx, cy).
    fn dice(&mut self, cx: f32, cy: f32, side: f32, face: usize) {
        let (x, y, r) = (cx - side / 2.0, cy - side / 2.0, side * 0.2);
        self.rect(x, y + 2.0, side, side, r, 0xff9d94b8);
        self.rect(x, y, side, side, r, 0xfffaf9f5);
        let dots: &[(f32, f32)] = match face % 6 {
            0 => &[(0.5, 0.5)],
            1 => &[(0.28, 0.28), (0.72, 0.72)],
            2 => &[(0.26, 0.26), (0.5, 0.5), (0.74, 0.74)],
            3 => &[(0.28, 0.28), (0.72, 0.28), (0.28, 0.72), (0.72, 0.72)],
            4 => &[(0.26, 0.26), (0.74, 0.26), (0.5, 0.5), (0.26, 0.74), (0.74, 0.74)],
            _ => &[(0.28, 0.24), (0.72, 0.24), (0.28, 0.5), (0.72, 0.5), (0.28, 0.76), (0.72, 0.76)],
        };
        let d = side * 0.2;
        for (dx, dy) in dots {
            self.rect(x + dx * side - d / 2.0, y + dy * side - d / 2.0, d, d, d / 2.0, ACCENT);
        }
    }

    /// Lugar no ranking: moeda de ouro, prata e bronze para os três primeiros.
    pub(super) fn coin(&mut self, cx: f32, cy: f32, place: usize, won: bool) {
        let n = (place + 1).to_string();
        match [(0xffffd75e, 0xffb8860b), (0xffd5dbe3, 0xff7e8896), (0xffe0a06a, 0xff8f5a2b)].get(place).filter(|_| won) {
            Some((face, edge)) => {
                self.rect(cx - 10.0, cy - 10.0, 20.0, 20.0, 10.0, *edge);
                self.rect(cx - 8.5, cy - 8.5, 17.0, 17.0, 8.5, *face);
                self.write_center(&n, cx, cy, 11.0, INK, true);
            }
            None => self.write_center(&n, cx, cy, 12.0, FAINT, true),
        }
    }
}

/// O cartaz: a partida rolando, o nome do jogo e o mapa escolhido.
pub(super) fn poster<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    // o que a janela tem a mais de altura fica com o cartaz
    let more = cx.h - H;
    let tall = if st.war_page != 1 { TALL + more } else { SHORT };
    let (x0, y0) = (cx.d(SIDEBAR).round() as i32 + 1, cx.d(0.0).round() as i32 + 1);
    let (x1, y1) = (cx.d(cx.w).round() as i32 - 1, cx.d(tall).round() as i32);
    let zoom = ((2.0 * cx.s).round() as i32).max(1);
    let pick = chosen(st);
    let foe = (st.war_page == 2).then(|| lair::chosen(st));
    let live = SHOW.with_borrow_mut(|slot| {
        if !slot.as_ref().is_some_and(|s| s.fits(pick, st.war_rules, foe)) {
            *slot = Some(Show::new(pick, st.war_rules, foe, fresh()));
        }
        let show = slot.as_mut().expect("acabou de ser criada");
        if !st.reduced && !st.warring {
            show.run(cx.ui.t);
        }
        let frame = show.draw((x1 - x0, y1 - y0), zoom, &sides(st), &st.war_names, st.reduced, BG, cx.text);
        cx.picture(frame, x0, y0, [0.0, (RADIUS - 1.0) * cx.s, 0.0, 0.0]);
        show.map()
    });

    let shine = if st.reduced { -99 } else { (cx.ui.t % 5200 / 28) as i32 - 6 };
    cx.logo("GUERRA", CX, 24.0, 4.0, [0xfffff0a0, 0xffffc83d, 0xfff08a3c], shine);
    cx.logo("DE CLAWDS", CX, 62.0, 2.0, [0xffffffff, 0xffffe3d3, 0xffffb898], shine - 12);

    let pages = [("Jogar", Act::WarPage(0), st.war_page == 0), ("Chefão", Act::WarPage(2), st.war_page == 2), ("Regras e nomes", Act::WarPage(1), st.war_page == 1)];
    let w = pages.iter().map(|(l, ..)| cx.measure(l, 13.0, true).0 + 26.0).sum::<f32>() + 6.0;
    cx.segments(cx.w - 18.0 - w, 54.0, &pages);
    if st.war_page == 1 {
        return;
    }
    let (name, about) = match st.war_map {
        _ if st.war_page == 2 => lair::pitch(st),
        0 => ("Sorteado".to_string(), format!("Cada partida num mapa diferente. Agora: {}.", live.name())),
        WAR_DAILY => (format!("Mapa do dia: {}", live.name()), "O mesmo mapa para todo mundo, contra o robô.".to_string()),
        _ => (live.name().to_string(), pitch(live).to_string()),
    };
    cx.over(&name, CX, 126.0 + more, 19.0, TEXT, true);
    cx.over(&about, CX, 151.0 + more, 12.5, 0xffe6e3da, false);
    // tamanho da janelinha
    let sizes: Vec<(&str, Act, bool)> = ["P", "M", "G"].iter().enumerate().map(|(i, l)| (*l, Act::WarSize(i as u8), st.war_size as usize == i)).collect();
    let w = sizes.iter().map(|(l, ..)| cx.measure(l, 13.0, true).0 + 26.0).sum::<f32>() + 6.0;
    let lw = cx.measure("Janela", 12.0, true).0;
    cx.over("Janela", CX + cx.cw - w - lw - 8.0, 144.0 + more, 12.0, TEXT, true);
    cx.segments(CX + cx.cw - w, 137.0 + more, &sizes);
}

pub(super) fn draw<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    match st.war_page {
        1 => return rules(cx, st),
        2 => return lair::draw(cx, st),
        _ => {}
    }
    let more = cx.h - H;
    play(cx, st, 178.0 + more);
    maps(cx, st, 250.0 + more);
    people(cx, st, 362.0 + more);
    foot(cx, st, 538.0 + more);
}

/// O cartão de jogar, por cima do pé do cartaz.
fn play<T: TextRaster>(cx: &mut Ctx<T>, st: &State, y: f32) {
    let h = 58.0;
    cx.framed(CX, y, cx.cw, h, 14.0, CARD, if st.warring { GOLD } else { BORDER });
    let robot = &sides(st)[1];
    if st.warring {
        leave(cx, y, h);
    } else if st.war_map == WAR_DAILY {
        let best = st.war_scores.iter().find(|r| r.me).map_or(0, |r| r.score);
        let about = if best > 0 { format!("Seu melhor hoje: {best} pontos. Dá para mais?") } else { "Vence quem fizer mais pontos até a meia-noite.".to_string() };
        cx.label(y, h, "Desafio de hoje", &about, cx.cw - 200.0);
        cx.arcade((CX + cx.cw - 152.0, y + 9.0, 140.0, 42.0), "Jogar", ACCENT, Act::WarDaily, st.can_duel, Some((robot, Skin::Bandana)));
    } else {
        let room = 122.0;
        // quanto falta para a próxima skin que sai daqui
        let won = st.record.war_practice;
        let next = sprite::SKINS.into_iter().filter_map(|skin| match skins::need(skin) {
            Some(skins::Need::WarPractice(n)) if n > won => Some((n - won, skin.name())),
            _ => None,
        });
        let line = match next.min() {
            Some((left, skin)) => format!("mais {left}: {skin}"),
            None => plural(won, "vitória", "vitórias"),
        };
        cx.write_mid("Contra o robô", CX + 14.0, y + h / 2.0 - 9.0, 13.5, TEXT, true);
        cx.write_mid(&line, CX + 14.0, y + h / 2.0 + 9.0, 11.5, MUTED, false);
        let w = (cx.cw - room - 12.0 - 16.0) / 3.0;
        for (i, (label, color, skin)) in LEVELS.into_iter().enumerate() {
            cx.arcade((CX + room + i as f32 * (w + 8.0), y + 9.0, w, 42.0), label, color, Act::War(i as u8), st.can_duel, Some((robot, skin)));
        }
    }
}

/// Já tem uma guerra na tela: só dá para sair dela.
pub(super) fn leave<T: TextRaster>(cx: &mut Ctx<T>, y: f32, h: f32) {
    cx.label(y, h, "Guerra acontecendo", "Esc na janelinha também sai; H recolhe.", cx.cw - 160.0);
    let w = cx.button_w("Sair da guerra");
    cx.button(CX + cx.cw - 18.0 - w, y + 13.0, "Sair da guerra", Look::Danger, Act::QuitWar, true);
}

/// Miniatura de um mapa, feita uma vez por tamanho.
fn thumb<R>(map: Map, w: usize, h: usize, show: impl FnOnce(&Canvas) -> R) -> R {
    static CACHE: std::sync::Mutex<Vec<(Map, Canvas)>> = std::sync::Mutex::new(Vec::new());
    let mut list = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let at = list.iter().position(|(m, c)| *m == map && (c.w, c.h) == (w, h)).unwrap_or_else(|| {
        // (mudou a escala do monitor: as de antes não servem mais)
        if list.len() > 2 * warmap::PLACES.len() {
            list.clear();
        }
        list.push((map, field::thumb(map, w, h)));
        list.len() - 1
    });
    show(&list[at].1)
}

/// Os mapas, em duas fileiras; o do dia ocupa dois lugares.
fn maps<T: TextRaster>(cx: &mut Ctx<T>, st: &State, top: f32) {
    let (cols, gap, th, strip) = (7usize, 6.0, 47.0, 15.0);
    let one = (cx.cw - gap * (cols - 1) as f32) / cols as f32;
    // a sua tela vem logo depois do sorteado
    let order = [0, WAR_DESK].into_iter().chain(1..=WAR_DAILY);
    for (place, i) in order.enumerate() {
        let daily = i == WAR_DAILY;
        let tw = if daily { 2.0 * one + gap } else { one };
        let (x, y) = (CX + (place % cols) as f32 * (one + gap), top + (place / cols) as f32 * (th + gap));
        let (act, on) = (Act::WarMap(i), st.war_map == i);
        let hover = !on && cx.hovered(act);
        if on || hover {
            let edge = if on { 2.0 } else { 1.0 };
            cx.rect(x - edge, y - edge, tw + 2.0 * edge, th + 2.0 * edge, 8.0 + edge, if on { ACCENT } else { MUTED });
        }
        // a paisagem em cima e a faixa do nome embaixo, num cartão só
        let (pw, ph, low) = ((tw * cx.s).round() as usize, (th * cx.s).round() as usize, (strip * cx.s).round() as usize);
        let map = chosen(&State { war_map: i, war_today: st.war_today, ..State::default() });
        let mut tile = Canvas::new(pw, ph);
        tile.fill(0, 0, pw as i32, ph as i32, 0xff4a3f6b);
        if let Some(map) = map {
            thumb(map, pw, ph - low, |pic| tile.px[..pic.px.len()].copy_from_slice(&pic.px));
        }
        tile.fill(0, (ph - low) as i32, pw as i32, ph as i32, if on { ACCENT } else { 0xff191724 });
        cx.picture(&tile, cx.d(x).round() as i32, cx.d(y).round() as i32, [8.0 * cx.s; 4]);
        let label = match map {
            None => {
                let spin = if hover { (cx.ui.t / 90) as usize } else { 4 };
                cx.dice(x + tw / 2.0 - 13.0, y + 15.0, 17.0, spin);
                cx.dice(x + tw / 2.0 + 12.0, y + 17.0, 17.0, spin * 5 + 5);
                "Sorteado".to_string()
            }
            Some(map) if daily => format!("Mapa do dia · {}", map.name()),
            Some(map) => map.name().to_string(),
        };
        cx.write_center(&label, x + tw / 2.0, y + th - strip / 2.0, 11.0, if on || hover { 0xffffffff } else { 0xffe6e3da }, true);
        if daily {
            // selo de desafio
            let w = cx.measure("HOJE", 9.0, true).0 + 10.0;
            cx.rect(x + tw - w - 5.0, y + 5.0, w, 14.0, 4.0, GOLD);
            cx.write_center("HOJE", x + tw - 5.0 - w / 2.0, y + 12.0, 9.0, INK, true);
        }
        if !on {
            cx.hit(x, y, tw, th, act);
        }
    }
}

/// Colegas à esquerda, ranking (ou o placar do dia) à direita.
fn people<T: TextRaster>(cx: &mut Ctx<T>, st: &State, y: f32) {
    let lw = (0.45 * cx.cw).round();
    let (rx, rw) = (CX + lw + 14.0, cx.cw - lw - 14.0);
    let daily = st.war_map == WAR_DAILY;
    cx.write("Chamar um colega", CX + 2.0, y, 13.0, MUTED, true, None);
    cx.write(if daily { "Placar de hoje" } else { "Ranking" }, rx + 2.0, y, 13.0, MUTED, true, None);
    let (top, rh, max) = (y + 22.0, 36.0, 4usize);
    friends(cx, st, top, lw, Act::WarAsk);
    // (nome, você, pontos, já pontuou)
    let rows: Vec<(&str, bool, String, bool)> = if daily {
        st.war_scores.iter().map(|d| (d.name.as_str(), d.me, format!("{} pts", d.score), true)).collect()
    } else {
        let mut rows: Vec<&TeamRow> = st.team.iter().collect();
        rows.sort_by(|a, b| b.war.cmp(&a.war).then(a.war_losses.cmp(&b.war_losses)).then(b.me.cmp(&a.me)));
        rows.iter().map(|r| (r.name.as_str(), r.me, format!("{}V {}D", r.war, r.war_losses), r.war > 0)).collect()
    };
    if daily && rows.is_empty() {
        cx.write("Ninguém jogou o mapa de hoje ainda.", rx + 2.0, top + 4.0, 12.0, FAINT, false, Some(rw));
    }
    // você sempre aparece, mesmo lá embaixo
    let mine = rows.iter().position(|r| r.1);
    let mut shown: Vec<usize> = (0..rows.len().min(max)).collect();
    if let (Some(m), Some(last)) = (mine.filter(|m| *m >= max), shown.last_mut()) {
        *last = m;
    }
    if !shown.is_empty() {
        cx.framed(rx, top, rw, rh * shown.len() as f32, 12.0, CARD, BORDER);
    }
    for (i, &place) in shown.iter().enumerate() {
        let ((name, me, score, scored), cy) = (&rows[place], top + (i as f32 + 0.5) * rh);
        cx.coin(rx + 22.0, cy, place, *scored);
        let name: String = name.chars().take(13).collect();
        let name = if *me { format!("{name} (você)") } else { name };
        cx.write_mid(&name, rx + 42.0, cy, 13.0, if *me { ACCENT } else { TEXT }, *me);
        let w = cx.measure(score, 12.0, true).0;
        cx.write_mid(score, rx + rw - 14.0 - w, cy, 12.0, MUTED, true);
    }
}

/// Os colegas online, cada um com o botão de chamar.
pub(super) fn friends<T: TextRaster>(cx: &mut Ctx<T>, st: &State, top: f32, lw: f32, ask: fn(u64) -> Act) {
    let (rh, max) = (36.0, 4usize);
    let peers: Vec<&Peer> = st.people.iter().filter(|p| p.id.is_some()).take(max).collect();
    if peers.is_empty() {
        let line = if st.online { "Ninguém online agora." } else { "Ligue o modo online (aba Online) para jogar contra os colegas." };
        cx.write(line, CX + 2.0, top + 4.0, 12.0, FAINT, false, Some(lw));
    } else {
        cx.framed(CX, top, lw, rh * peers.len() as f32, 12.0, CARD, BORDER);
        for (i, p) in peers.iter().enumerate() {
            let ry = top + i as f32 * rh;
            let name: String = p.name.chars().take(14).collect();
            cx.write_mid(&name, CX + 14.0, ry + rh / 2.0, 13.0, TEXT, true);
            let w = cx.button_w("Chamar");
            cx.button(CX + lw - 8.0 - w, ry + 2.0, "Chamar", Look::Primary, ask(p.id.unwrap_or(0)), st.can_duel);
        }
    }
}

/// Embaixo: as vitórias e as teclas (ou, na sua tela, o que sai daqui).
fn foot<T: TextRaster>(cx: &mut Ctx<T>, st: &State, y: f32) {
    if st.war_map == WAR_DESK {
        // dito com todas as letras
        let line = "Só o lugar e o tamanho das suas janelas viram mapa, nunca o título nem o que tem dentro. Quem você chamar joga nesse mesmo mapa.";
        cx.write(line, CX + 2.0, y, 12.0, MUTED, false, Some(cx.cw));
        return;
    }
    let mut x = CX + 2.0;
    let cy = y + 14.0;
    let keys: [(&[&str], &str); 5] = [(&["A", "D"], "andar"), (&["W", "S"], "mirar"), (&["Enter"], "pular"), (&["Espaço"], "atirar"), (&["M"], "armas")];
    for (caps, what) in keys {
        for k in caps {
            x += cx.key(x, cy, k) + 3.0;
        }
        x += 3.0 + cx.write_mid(what, x + 3.0, cy, 12.0, MUTED, false) + 11.0;
    }
}

/// As regras da partida e os nomes do time.
fn rules<T: TextRaster>(cx: &mut Ctx<T>, st: &State) {
    let (top, rh) = (SHORT + 8.0, 47.0);
    let ys = cx.card(top, &[rh; war::RULES.len()]);
    let picks = st.war_rules.picks();
    for (i, (rule, y)) in war::RULES.iter().zip(ys).enumerate() {
        let options: Vec<(&str, Act, bool)> = rule.options.iter().enumerate().map(|(n, l)| (*l, Act::WarRule(i as u8, n as u8), picks[i] as usize == n)).collect();
        // muitas opções: mais juntinhas, para o nome da regra caber numa linha
        let pad = if options.len() > 4 { 16.0 } else { 24.0 };
        let w = options.iter().map(|(l, ..)| cx.measure(l, 13.0, true).0 + pad).sum::<f32>() + 6.0;
        cx.label(y, rh, rule.name, rule.about, cx.cw - w - 40.0);
        cx.chips(CX + cx.cw - 14.0 - w, y + 8.5, &options, pad);
    }
    let y = top + rh * war::RULES.len() as f32 + 10.0;
    let normal = st.war_rules == Rules::default();
    let w = cx.button_w("Voltar às normais");
    let twist = st.war_rules.twist().about();
    let line = match (normal, twist) {
        (true, _) => "Regras normais.".to_string(),
        (_, "") => "Valem contra o robô e quando você chama um colega.".to_string(),
        _ => format!("Regra {twist}."),
    };
    cx.write(&line, CX + 2.0, y + 8.0, 12.0, MUTED, false, Some(cx.cw - w - 20.0));
    cx.button(CX + cx.cw - w, y, "Voltar às normais", Look::Secondary, Act::WarRulesReset, !normal);

    // o time, em pessoa
    let y = y + 44.0;
    let h = 78.0;
    let ys = cx.card(y, &[h]);
    let me = &sides(st)[0];
    let w = cx.button_w("Trocar");
    let size = st.war_rules.team();
    let each = (cx.cw - w - 60.0) / war::MAX_TEAM as f32;
    for (i, (name, old)) in st.war_names.iter().zip(war::NAMES[0]).enumerate() {
        let (name, x) = (if name.is_empty() { old } else { name }, CX + 14.0 + i as f32 * each);
        let plays = i < size;
        let t = if st.reduced { 0 } else { cx.ui.t + i as u64 * 777 };
        cx.pet(x, ys[0] + 6.0, each, 46.0, 2.0, me.kind, if plays { me.color } else { TRACK_OFF }, if plays { me.skin } else { Skin::None }, Action::Idle, t);
        cx.write_center(name, x + each / 2.0, ys[0] + 62.0, 12.0, if plays { TEXT } else { FAINT }, plays);
    }
    cx.button(CX + cx.cw - 18.0 - w, ys[0] + (h - 32.0) / 2.0, "Trocar", Look::Secondary, Act::WarNames, true);
    cx.write("O mapa do dia é sempre com as regras normais, para o placar ser justo.", CX + 2.0, y + h + 8.0, 12.0, FAINT, false, Some(cx.cw));
}
