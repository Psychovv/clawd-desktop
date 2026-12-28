//! O Clawd saindo de um PC e chegando no outro (a cena "online" do README).

use super::*;

/// Cada PC é um desktop de um monitor só; o filme mostra os dois lado a lado.
fn pc(m: Rect) -> Desk {
    Desk { monitors: vec![m], wins: Vec::new() }
}

pub(super) fn scene(dir: &str) {
    let (r1, r2) = (Rect::new(0.0, 0.0, 420.0, 260.0), Rect::new(500.0, 0.0, 920.0, 260.0));
    let (d1, d2) = (pc(r1), pc(r2));
    let both = Desk { monitors: vec![r1, r2], wins: Vec::new() };
    for seed in 1..200 {
        let (mut a, mut b, t0) = pair(&both, 130.0, 760.0, seed);
        a.online = true;
        // de dia (sem a touca de dormir)
        for s in [&mut a, &mut b] {
            s.season = Default::default();
            s.life.clock = crate::life::Clock { weekday: 3, minute: 14 * 60 };
        }
        let mut film = Film::new();
        let mut t = t0;
        let mut there = false;
        // o outro acaba de pousar antes de o filme começar
        for _ in 0..300 {
            t += 16;
            a.tick(&d1, t);
            b.tick(&d2, t);
        }
        a.x = 130.0;
        b.x = 760.0;
        // parados, sem inventar nada no meio da cena
        b.set_script(true, Action::Idle, t);
        a.set_script(true, Action::Idle, t);
        a.hush();
        b.hush();
        let run = |a: &mut Sim, b: &mut Sim, t: &mut u64, there: &mut bool, ms: u64, film: &mut Film| {
            let stop = *t + ms;
            while *t < stop {
                *t += 16;
                if *there {
                    step(a, b, &d2, *t);
                } else {
                    a.tick(&d1, *t);
                    b.tick(&d2, *t);
                    if let Some(flight) = a.take_exit() {
                        a.enter(&d2, flight, *t);
                        *there = true;
                    }
                }
                if (*t - t0) % FRAME_MS < 16 {
                    film.shoot(&both, [&*a, &*b]);
                }
            }
        };
        run(&mut a, &mut b, &mut t, &mut there, 1200, &mut film);
        // o arremesso: com força, para a direita e um pouco para cima
        // solto de novo: preso no roteiro ele não sai pela borda
        a.set_script(false, Action::Idle, t);
        a.knock(1.0 * SCALE, -0.55 * SCALE, t);
        run(&mut a, &mut b, &mut t, &mut there, 2200, &mut film);
        if !there || a.flying() {
            continue;
        }
        a.set_script(true, Action::Idle, t);
        a.approach(&d2, b.x - 110.0, 1, Action::Wave, Some("cheguei! 👋".into()), t);
        run(&mut a, &mut b, &mut t, &mut there, 2800, &mut film);
        b.face_toward(a.center());
        b.approach(&d2, b.x, -1, Action::Wave, Some("opa, visita!".into()), t);
        run(&mut a, &mut b, &mut t, &mut there, 2600, &mut film);
        if a.center() < r2.left + 40.0 || (a.center() - b.center()).abs() < 60.0 {
            continue;
        }
        film.save(dir, "online", &both);
        println!("online: semente {seed}");
        return;
    }
    panic!("nenhuma semente boa para o online");
}
