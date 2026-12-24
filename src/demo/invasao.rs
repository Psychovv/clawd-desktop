//! A invasão num desktop de mentira: a folha com as criaturas e a cena do README.

use super::*;
use crate::invasion::critter::Mood;
use crate::invasion::draw::{Piece, What};
use crate::invasion::{Around, Event, Invasion, Kind, Loot};

/// Todas as poses numa folha só. `CLAWD_SHEET=arquivo.rgba cargo test invasion_sheet -- --ignored`
/// e depois `python3 tools/sheet_png.py arquivo.rgba saída.png`.
#[test]
#[ignore]
fn invasion_sheet() {
    let Ok(out) = std::env::var("CLAWD_SHEET") else { return };
    let scale = 5.0;
    let base = Piece { id: 1, what: What::Puff, x: 0.0, y: 0.0, t: 300, clock: 300, scale, solid: false, flip: false, hurt: false, wall: 0, angry: false };
    let body = |k, m, t| Piece { what: What::Body(k, m), t, clock: t, ..base };
    let mut rows: Vec<Vec<Piece>> = Vec::new();
    let poses = |k, moods: &[Mood]| moods.iter().flat_map(|&m| [body(k, m, 260), body(k, m, 330)]).collect::<Vec<_>>();
    let mut grude = poses(Kind::Grude, &[Mood::Rise, Mood::Walk, Mood::Aim, Mood::Jump, Mood::Daze, Mood::Laugh]);
    grude.extend([-1, 1].map(|wall| Piece { wall, ..body(Kind::Grude, Mood::Climb, 200) }));
    grude.push(Piece { flip: true, ..body(Kind::Grude, Mood::Walk, 260) });
    grude.push(Piece { hurt: true, ..body(Kind::Grude, Mood::Walk, 260) });
    rows.push(grude);
    rows.push(poses(Kind::Zunzum, &[Mood::Fly, Mood::Aim, Mood::Dive, Mood::Daze, Mood::Laugh]));
    rows.push(poses(Kind::Corisco, &[Mood::Rise, Mood::Walk, Mood::Aim, Mood::Daze, Mood::Laugh]));
    rows.push(poses(Kind::Gatuno, &[Mood::Rise, Mood::Walk, Mood::Bolt, Mood::Daze, Mood::Laugh]));
    rows.push(poses(Kind::King, &[Mood::Walk, Mood::Aim, Mood::Jump]));
    let mut angry = poses(Kind::King, &[Mood::Daze, Mood::Laugh]);
    angry.push(Piece { angry: true, ..body(Kind::King, Mood::Walk, 260) });
    angry.push(Piece { angry: true, t: 900, ..body(Kind::King, Mood::Aim, 900) });
    rows.push(angry);
    let fx = [What::Bang, What::Haha, What::Loot(Loot::Item(3)), What::Loot(Loot::Snack), What::Life(80), What::Life(20), What::Goo];
    let mut last: Vec<Piece> = fx.into_iter().map(|what| Piece { what, ..base }).collect();
    last.extend([40, 160, 260].map(|t| Piece { t, ..base }));
    rows.push(last);
    rows.push([(What::Shadow, 200), (What::Shadow, 1400), (What::Ring, 80), (What::Ring, 250)].map(|(what, t)| Piece { what, t, ..base }).to_vec());

    let mut all = Canvas::new(1500, 1000);
    all.px.fill(0xff3a4468);
    // metade clara, para ver também em cima de janela branca
    all.fill(0, 0, 1500, 60, 0xfff4f4f8);
    let mut y = 20;
    for (i, row) in rows.iter().enumerate() {
        let (mut x, mut tall) = (16, 0);
        for p in row {
            let mut c = Canvas::new(1, 1);
            p.draw(&mut c);
            all.draw_over(&c, x, y);
            x += c.w as i32 + 14;
            tall = tall.max(c.h as i32);
        }
        y += tall + if i == 0 { 30 } else { 14 };
    }
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&(all.w as u32).to_le_bytes());
    bytes.extend_from_slice(&(all.h as u32).to_le_bytes());
    for p in &all.px {
        bytes.extend_from_slice(&p.to_le_bytes());
    }
    std::fs::write(out, bytes).unwrap();
}

/// Setinha do mouse, para mostrar que clicar ajuda (e um brilho quando clica).
fn pointer(x: f32, y: f32, click: bool) -> (i32, i32, Canvas) {
    let mut c = Canvas::new(26, 30);
    if click {
        for (x0, y0, x1, y1) in [(0, 6, 5, 8), (6, 0, 8, 5), (1, 1, 4, 4)] {
            c.fill(x0, y0, x1, y1, 0xffffd166);
        }
    }
    let arrow = ["k", "kk", "kwk", "kwwk", "kwwwk", "kwwwwk", "kwwwwwk", "kwwwkkkk", "kwkwwk", "kk kwwk", "k  kwwk", "    kk"];
    for (j, row) in arrow.iter().enumerate() {
        for (i, k) in row.bytes().enumerate().filter(|k| k.1 != b' ') {
            let (x, y) = (6 + 2 * i as i32, 6 + 2 * j as i32);
            c.fill(x, y, x + 2, y + 2, if k == b'w' { 0xffffffff } else { 0xff16131f });
        }
    }
    (x as i32 - 6, y as i32 - 6, c)
}

/// Três ondas com o rei no fim, e alguém ajudando com o mouse. Escolhe uma semente em que dá para
/// ver de tudo: escalada, rasante, roubo e pisão.
pub(super) fn scene(dir: &str) {
    let d = Desk {
        monitors: vec![Rect::new(0.0, 0.0, 860.0, 400.0)],
        wins: vec![Win { id: 1, rect: Rect::new(90.0, 210.0, 360.0, 400.0), host: 0 }, Win { id: 2, rect: Rect::new(520.0, 190.0, 770.0, 320.0), host: 0 }],
    };
    let mut best: Option<(u64, u64, Film)> = None;
    for seed in 1..120 {
        let mut sim = Sim::new(&d, SCALE, seed, 0);
        let mut t = 0;
        for _ in 0..200 {
            t += 20;
            sim.tick(&d, t);
        }
        sim.come_down(t);
        for _ in 0..100 {
            t += 20;
            sim.tick(&d, t);
        }
        sim.hush();
        let t0 = t;
        let mut inv = Invasion::start(&mut sim, seed, t);
        let mut film = Film::new();
        let around = Around { pocket: vec![(seed % 8) as u8], ..Default::default() };
        // o mouse passeia até a criatura mais longe do Clawd e clica
        let (mut mouse, mut next, mut clicked) = ((700.0f32, 90.0f32), t + 6000, 0);
        let mut seen = [false; 5];
        let mut end = None;
        while t < t0 + 60_000 && end.is_none_or(|e| t < e + 1600) {
            t += 16;
            sim.tick(&d, t);
            for e in inv.tick(&mut sim, &d, &around, t) {
                match e {
                    Event::Stole(Loot::Item(_)) => seen[0] = true,
                    Event::Quake => seen[1] = true,
                    Event::Back { .. } => seen[2] = true,
                    Event::Cleared(3) => end = Some(t),
                    Event::Over { .. } => break,
                    _ => {}
                }
            }
            seen[3] |= inv.critters.iter().any(|c| c.mood == Mood::Climb);
            seen[4] |= inv.critters.iter().any(|c| c.mood == Mood::Dive);
            let far = |c: &crate::invasion::critter::Critter| (c.x - sim.center()).abs();
            let to = inv.critters.iter().filter(|c| c.alive() && c.mood != Mood::Rise).max_by(|a, b| far(a).total_cmp(&far(b))).map(|c| (c.id, c.x, c.y - 12.0));
            if let Some((id, x, y)) = to.filter(|_| t + 900 > next) {
                mouse = (mouse.0 + (x - mouse.0) * 0.12, mouse.1 + (y - mouse.1) * 0.12);
                if t >= next && (x - mouse.0).abs() < 14.0 && (y - mouse.1).abs() < 14.0 {
                    inv.click(id, &mut sim, t);
                    clicked = t;
                    next = t + 1900;
                }
            }
            if (t - t0) % FRAME_MS < 16 {
                let under: Vec<_> = inv
                    .pieces()
                    .iter()
                    .map(|p| {
                        let mut c = Canvas::new(1, 1);
                        p.draw(&mut c);
                        let (x, y) = p.corner();
                        (x, y, c)
                    })
                    .collect();
                film.shoot_with(&d, &[&sim], &under, &[pointer(mouse.0, mouse.1, t < clicked + 200)]);
            }
        }
        if end.is_some() && seen == [true; 5] && best.as_ref().is_none_or(|b| t - t0 < b.1) {
            best = Some((seed, t - t0, film));
        }
    }
    let (seed, ms, film) = best.expect("nenhuma semente boa para a invasão");
    film.save(dir, "invasao", &d);
    println!("invasão: semente {seed}, {} s", ms / 1000);
}
