//! O fim da guerra: o cartão com o resumo e os botões, e a faixa do replay.

use super::{outlined, Cam, Side, DARK, HINT, LOW_BAR, PANEL, PANEL_EDGE, RED, SLOT, WHITE, YELLOW};
use crate::canvas::Canvas;
use crate::render::TextRaster;
use crate::war::reel::{Feat, Stats};
use crate::war::War;

/// Os botões do cartão.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Again,
    Replay,
    Leave,
}

/// O que o cartão mostra.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    /// "Você venceu!", e a cor de quem ganhou.
    pub title: String,
    pub color: u32,
    /// Números dos dois times: nome, esquerda e direita.
    pub rows: Vec<(&'static str, String, String)>,
    /// Melhor e pior lance, pontos do mapa do dia.
    pub lines: Vec<String>,
    /// "Ana quer revanche!"
    pub note: String,
    /// O botão da revanche; vazio: não dá mais.
    pub again: String,
    pub replay: bool,
}

/// Quem, com o quê e quanto, numa linha.
pub fn feat(war: &War, f: &Feat, own: bool) -> String {
    let name = war.fighters.get(f.who).map_or("", |f| f.name.as_str());
    if own {
        return format!("Pior lance: {name}, {}, {} no próprio time", f.weapon.name(), f.own);
    }
    let kills = match f.kills {
        1 if war.boss.is_some() => " e o golpe final".to_string(),
        0 => String::new(),
        1 => " e 1 a menos".to_string(),
        n => format!(" e {n} a menos"),
    };
    format!("Melhor lance: {name}, {}, {} de dano{kills}", f.weapon.name(), f.dealt)
}

impl Card {
    pub fn new(war: &War, stats: &Stats, winner: Option<usize>, sides: &[Side; 2], me: usize) -> Card {
        let two = |v: [i32; 2]| (v[0].to_string(), v[1].to_string());
        let (dealt, kills) = (two(stats.dealt), two(stats.kills));
        let aim = |t: usize| format!("{} de {}", stats.hits[t], stats.shots[t]);
        let title = match winner {
            Some(t) if t == me => "Você venceu!".to_string(),
            Some(t) => format!("{} venceu!", sides[t].name),
            None => "Empate!".to_string(),
        };
        let best = stats.best.map(|f| feat(war, &f, false));
        let lines = best.into_iter().chain(stats.worst.map(|f| feat(war, &f, true)));
        if let Some(b) = &war.boss {
            // os dois do mesmo lado: ninguém venceu ninguém
            let up = two([0, 1].map(|t| war.alive(t) as i32));
            let (title, color, end) = if winner.is_some() {
                (format!("{} caiu!", b.kind.name()), YELLOW, format!("Derrubado em {} vezes", war.turn))
            } else {
                (format!("{} venceu…", b.kind.name()), RED, format!("Faltou tirar {} de {} de vida", b.hp, b.full))
            };
            return Card {
                title,
                color,
                rows: vec![("Dano no chefe", dealt.0, dealt.1), ("Tiros certos", aim(0), aim(1)), ("De pé", up.0, up.1)],
                lines: lines.chain([end]).collect(),
                note: String::new(),
                again: "De novo".into(),
                replay: false,
            };
        }
        Card {
            title,
            color: winner.map_or(WHITE, |t| sides[t].color),
            rows: vec![("Dano", dealt.0, dealt.1), ("Eliminados", kills.0, kills.1), ("Tiros certos", aim(0), aim(1))],
            lines: lines.collect(),
            note: String::new(),
            again: "Revanche".into(),
            replay: false,
        }
    }

    fn buttons(&self) -> Vec<(Button, &str)> {
        let mut out = Vec::new();
        if !self.again.is_empty() {
            out.push((Button::Again, self.again.as_str()));
        }
        if self.replay {
            out.push((Button::Replay, "Replay"));
        }
        out.push((Button::Leave, "Fechar"));
        out
    }

    /// Canto e tamanho do cartão, em pixels.
    fn place(&self, cam: &Cam) -> (i32, i32, i32, i32) {
        let s = cam.s;
        let (w, _) = cam.size();
        let lines = (self.rows.len() + self.lines.len()) as i32;
        let (cw, ch) = ((206 * s).min(w - 6 * s), (13 + 7 * lines + 6 + 8 + 14) * s);
        ((w - cw) / 2, cam.top() + ((cam.vh * s - ch) / 2).max(0), cw, ch)
    }

    /// Canto e tamanho de cada botão.
    fn spots(&self, cam: &Cam) -> Vec<(Button, i32, i32, i32, i32)> {
        let (x, y, w, h) = self.place(cam);
        let (s, list) = (cam.s, self.buttons());
        let n = list.len() as i32;
        let bw = ((w - 6 * s) / n).min(66 * s) - 3 * s;
        let from = x + (w - n * bw - (n - 1) * 3 * s) / 2;
        list.iter().enumerate().map(|(i, b)| (b.0, from + i as i32 * (bw + 3 * s), y + h - 14 * s, bw, 11 * s)).collect()
    }

    /// O botão embaixo do ponto (x, y) da janela.
    pub fn hit(&self, cam: &Cam, x: i32, y: i32) -> Option<Button> {
        self.spots(cam).into_iter().find(|&(_, bx, by, w, h)| (bx..bx + w).contains(&x) && (by..by + h).contains(&y)).map(|b| b.0)
    }

    pub(super) fn draw(&self, c: &mut Canvas, sides: &[Side; 2], cam: &Cam, mouse: Option<(i32, i32)>, text: &mut impl TextRaster) {
        let s = cam.s;
        let (x, y, w, h) = self.place(cam);
        c.fill(0, cam.top(), c.w as i32, c.h as i32 - LOW_BAR * s, 0x80000000);
        c.rounded(x, y, x + w, y + h, 3 * s, PANEL, self.color);
        let (cx, small) = (x + w / 2, (4 * s).max(11));
        let mut put = |c: &mut Canvas, t: &str, size: i32, at: i32, y: i32, side: i32, color: u32| {
            let m = text.mask(t, size, w - 8 * s);
            // `side`: -1 termina em `at`, 0 no meio, 1 começa em `at`
            let x = at - (1 - side) * m.w as i32 / 2;
            c.blit_mask(x, y + (7 * s - m.h as i32) / 2, &m, color);
        };
        put(c, &self.title, 8 * s, cx, y + 3 * s, 0, self.color);
        let mut ry = y + 13 * s;
        for (name, a, b) in &self.rows {
            put(c, name, small, cx, ry, 0, HINT);
            put(c, a, small, cx - 34 * s, ry, 0, sides[0].color);
            put(c, b, small, cx + 34 * s, ry, 0, sides[1].color);
            ry += 7 * s;
        }
        ry += 3 * s;
        c.fill(x + 8 * s, ry - 2 * s, x + w - 8 * s, ry - 2 * s + 1, PANEL_EDGE);
        for line in &self.lines {
            put(c, line, small, cx, ry, 0, WHITE);
            ry += 7 * s;
        }
        if !self.note.is_empty() {
            put(c, &self.note, small, cx, y + h - 22 * s, 0, YELLOW);
        }
        let over = mouse.and_then(|(mx, my)| self.hit(cam, mx, my));
        let labels = self.buttons();
        for ((b, bx, by, bw, bh), (_, label)) in self.spots(cam).into_iter().zip(labels) {
            let main = b == Button::Again;
            let edge = if over == Some(b) || main { YELLOW } else { PANEL_EDGE };
            c.rounded(bx, by, bx + bw, by + bh, 2 * s, if main { YELLOW } else { SLOT }, edge);
            put(c, label, (9 * s / 2).max(12), bx + bw / 2, by + 2 * s, 0, if main { DARK } else { WHITE });
        }
    }
}

/// O replay passando: que lance é, e como pular.
pub(super) fn ribbon(c: &mut Canvas, line: &str, now: u64, cam: &Cam, text: &mut impl TextRaster) {
    let (s, w, h) = (cam.s, c.w as i32, c.h as i32);
    let y = cam.top();
    // faixas de cinema
    for (a, b) in [(y, y + 11 * s), (h - (LOW_BAR + 11) * s, h - LOW_BAR * s)] {
        c.fill(0, a, w, b, 0xc0000000);
    }
    let m = text.mask("REPLAY", (6 * s).max(12), 60 * s);
    if (now / 450).is_multiple_of(2) {
        c.fill(4 * s, y + 4 * s, 7 * s, y + 7 * s, RED);
    }
    c.blit_mask(9 * s, y + (11 * s - m.h as i32) / 2, &m, WHITE);
    let small = (4 * s).max(11);
    outlined(c, text, line, small, w / 2, h - (LOW_BAR + 8) * s, WHITE);
    let skip = text.mask("clique para pular", small, 80 * s);
    c.blit_mask(w - skip.w as i32 - 4 * s, y + (11 * s - skip.h as i32) / 2, &skip, HINT);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Em qualquer tamanho de janela, os botões cabem, não se cobrem e respondem ao clique.
    #[test]
    fn every_button_can_be_clicked_at_any_size() {
        for (s, w, h) in [(1, 240, 140), (2, 480, 326), (2, 860, 546), (4, 3840, 2160), (6, 1440, 830)] {
            let cam = Cam::fit((crate::warmap::W, crate::warmap::H), s, w, h);
            let (cw, ch) = cam.size();
            for (again, replay, n) in [("Revanche", true, 3), ("", true, 2), ("De novo", false, 2), ("", false, 1)] {
                let card = Card { again: again.into(), replay, rows: vec![("", String::new(), String::new()); 3], lines: vec![String::new(); 3], ..Card::default() };
                let spots = card.spots(&cam);
                assert_eq!(spots.len(), n);
                for (b, x, y, bw, bh) in spots {
                    assert!(x >= 0 && y >= cam.top() && x + bw <= cw && y + bh <= ch, "{b:?} fora em {s}× {w}×{h}: {x} {y}");
                    assert!(bw > 20 * s);
                    assert_eq!(card.hit(&cam, x + bw / 2, y + bh / 2), Some(b));
                }
                assert_eq!(card.hit(&cam, 0, 0), None);
            }
        }
    }
}
