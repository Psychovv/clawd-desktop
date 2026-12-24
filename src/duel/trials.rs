//! Provas dos lutadores: cada golpe próprio, e a estatística de equilíbrio (robô contra robô).

use super::moves::{hook_len, OWN};
use super::*;

fn tap(input: &mut Input, b: usize) {
    input.taps[b] = input.taps[b].wrapping_add(1);
}

/// Já na luta, no chão, a `gap` de distância (de meio a meio).
fn ready(who: [Who; 2], gap: f32) -> (Duel, u64) {
    let mut d = Duel::between(who, Scene::Ring, Rules::default(), 0);
    let mut t = 0;
    while d.stage() == Stage::Countdown {
        t += 16;
        d.tick([Input::default(); 2], t);
    }
    d.fighters[0].x = 60.0;
    d.fighters[1].x = 60.0 + gap;
    d.tick([Input::default(); 2], t + 16);
    (d, t + 16)
}

fn run(d: &mut Duel, inputs: [Input; 2], mut t: u64, ms: u64) -> u64 {
    let end = t + ms;
    while t < end {
        t += 16;
        d.tick(inputs, t);
    }
    t
}

/// O da esquerda aperta `b` e o da direita faz `other`; devolve quanto cada um perdeu.
fn duel_of(who: [Who; 2], gap: f32, b: usize, other: Input, ms: u64) -> (Duel, u64, [f32; 2]) {
    let (mut d, t) = ready(who, gap);
    let full = d.fighters.clone().map(|f| f.hp);
    let mut i = Input::default();
    tap(&mut i, b);
    let t = run(&mut d, [i, other], t, ms);
    let lost = [0, 1].map(|k| full[k] - d.fighters[k].hp);
    (d, t, lost)
}

/// Defendeu: dos golpes especiais ainda passa um tiquinho.
fn chip(lost: f32) -> bool {
    (0.0..4.0).contains(&lost)
}

const IDLE: Input = Input { left: false, right: false, down: false, taps: [0; BUTTONS] };
/// O da direita segurando para trás, em pé e agachado.
const HIGH: Input = Input { right: true, ..IDLE };
const LOW: Input = Input { right: true, down: true, ..IDLE };

#[test]
fn fighters_have_ids_codes_and_unknown_ones_become_the_clawd() {
    for w in FIGHTERS {
        assert_eq!(Who::from_id(w.id()), w);
        assert_eq!(Who::from_code(w.code() as u64), w);
        assert!(!w.name().is_empty() && !w.about().is_empty() && !w.hint().is_empty());
    }
    assert_eq!(Who::from_id("dragão"), Who::Clawd);
    assert_eq!(Who::from_code(77), Who::Clawd);
    for k in SHOTS {
        assert_eq!(shot_from(shot_code(k) as u64), k);
    }
    assert_eq!(shot_from(9), ShotKind::Laser);
    // cada golpe próprio tem a sua ação, e todas vão pela rede
    for o in OWN {
        assert_eq!(action_from(action_code(o.spec().action) as u64), o.spec().action);
    }
}

#[test]
fn each_fighter_wears_its_own_clothes() {
    use crate::sprite::{Kind, Skin};
    assert_eq!(Who::Clawd.dress(Skin::Crown), (Kind::Clawd, Skin::Crown));
    assert_eq!(Who::Clawd.dress(Skin::Viking), (Kind::Clawd, Skin::None), "Clawd não se passa por viking");
    assert_eq!(Who::Cat.dress(Skin::Fire), (Kind::Cat, Skin::Fire));
    assert_eq!(Who::Pirate.dress(Skin::Crown), (Kind::Clawd, Skin::Pirate));
    assert_eq!(Who::Viking.dress(Skin::None).1, Skin::Viking);
    assert_eq!(Who::Astronaut.dress(Skin::None).1, Skin::Astronaut);
}

#[test]
fn bodies_differ_in_walk_health_and_jump() {
    let walked = FIGHTERS.map(|w| {
        let (mut d, t) = ready([w, Who::Clawd], 90.0);
        let x = d.fighters[0].x;
        run(&mut d, [Input { right: true, ..IDLE }, IDLE], t, 400);
        d.fighters[0].x - x
    });
    assert!(walked[1] > walked[0] && walked[0] > walked[3], "gatinho, Clawd, viking: {walked:?}");
    let air = FIGHTERS.map(|w| {
        let (mut d, mut t) = ready([w, Who::Clawd], 90.0);
        let mut i = IDLE;
        tap(&mut i, JUMP);
        let start = t;
        while d.fighters[0].grounded() || t < start + 40 {
            t = run(&mut d, [i, IDLE], t, 16);
        }
        while !d.fighters[0].grounded() {
            t = run(&mut d, [i, IDLE], t, 16);
        }
        t - start
    });
    assert!(air[4] > air[0] + 120, "o astronauta flutua: {air:?}");
    assert!(Who::Viking.stats().hp > Who::Clawd.stats().hp && Who::Cat.stats().hp < Who::Clawd.stats().hp);
    // a barra enche pela vida de cada um, e o empate no tempo compara a barra
    let (d, _) = ready([Who::Viking, Who::Cat], 90.0);
    assert_eq!(d.view().fighters.map(|f| f.hp), [1.0, 1.0]);
}

#[test]
fn a_new_round_keeps_the_fighters_and_the_scene() {
    let mut d = Duel::between([Who::Pirate, Who::Viking], Scene::Beach, Rules::new(3), 0);
    let mut t = 0;
    while d.stage() == Stage::Countdown {
        t = run(&mut d, [IDLE; 2], t, 16);
    }
    d.fighters[1].hp = 1.0;
    d.fighters[1].x = d.fighters[0].x + 18.0;
    let mut i = IDLE;
    tap(&mut i, PUNCH);
    while d.view().round < 2 {
        t = run(&mut d, [i, IDLE], t, 16);
        assert!(t < 60_000);
    }
    let v = d.view();
    assert_eq!((v.fighters[0].who, v.fighters[1].who, v.scene), (Who::Pirate, Who::Viking, Scene::Beach));
    assert_eq!(d.fighters[1].hp, Who::Viking.stats().hp);
}

#[test]
fn cat_lunge_leaps_far_and_is_blocked_standing() {
    let (d, _, lost) = duel_of([Who::Cat, Who::Clawd], 52.0, FIREBALL, IDLE, 900);
    assert!(lost[1] > 0.0, "o bote alcança de longe");
    assert!(d.fighters[0].x > 75.0, "e leva o gatinho junto");
    // defesa em pé segura; agachado passa por cima
    assert!(chip(duel_of([Who::Cat, Who::Clawd], 40.0, FIREBALL, HIGH, 900).2[1]));
    assert!(!chip(duel_of([Who::Cat, Who::Clawd], 40.0, FIREBALL, LOW, 900).2[1]));
    // de longe demais cai no vazio e fica vendido
    let (mut d, t) = ready([Who::Cat, Who::Clawd], 100.0);
    let mut i = IDLE;
    tap(&mut i, FIREBALL);
    let mut t = run(&mut d, [i, IDLE], t, 300);
    while !d.fighters[0].grounded() {
        t = run(&mut d, [i, IDLE], t, 16);
    }
    assert!(d.fighters[0].strike.is_some(), "ainda se levantando do bote");
    run(&mut d, [i, IDLE], t, 260);
    assert!(d.fighters[0].strike.is_none());
}

#[test]
fn cat_claws_hit_three_times() {
    let (d, _, lost) = duel_of([Who::Cat, Who::Clawd], 18.0, SWEEP, IDLE, 640);
    assert_eq!(d.fighters[0].hits, 3);
    assert!(lost[1] > 9.0 && lost[1] < 20.0, "{lost:?}");
    assert!(!d.fighters[1].knocked, "não derruba");
}

#[test]
fn pirate_hook_reaches_far_and_pulls() {
    let (d, _, lost) = duel_of([Who::Pirate, Who::Clawd], 64.0, FIREBALL, IDLE, 700);
    assert!(lost[1] > 0.0);
    let gap = d.fighters[1].center() - d.fighters[0].center();
    assert!((12.0..25.0).contains(&gap), "puxou para {gap}");
    // e dá tempo de emendar um soco
    let (mut d, t) = ready([Who::Pirate, Who::Clawd], 60.0);
    let mut i = IDLE;
    tap(&mut i, FIREBALL);
    let t = run(&mut d, [i, IDLE], t, 700);
    tap(&mut i, PUNCH);
    run(&mut d, [i, IDLE], t, 400);
    assert_eq!(d.fighters[0].hits, 2, "arpéu e soco");
    // defendeu: não é puxado; pulou: passa por baixo
    let (d, _, lost) = duel_of([Who::Pirate, Who::Clawd], 50.0, FIREBALL, HIGH, 700);
    assert!(chip(lost[1]));
    assert!(d.fighters[1].center() - d.fighters[0].center() > 40.0);
    let (mut d, t) = ready([Who::Pirate, Who::Clawd], 50.0);
    let (mut a, mut b) = (IDLE, IDLE);
    tap(&mut a, FIREBALL);
    let t = run(&mut d, [a, b], t, 150);
    tap(&mut b, JUMP);
    run(&mut d, [a, b], t, 700);
    assert_eq!(d.fighters[1].hp, 100.0);
    // a corda desenhada vai e volta
    assert_eq!(hook_len(100), None);
    assert!(hook_len(420).unwrap() > 55.0 && hook_len(600).unwrap() < 30.0 && hook_len(700).is_none());
}

#[test]
fn nobody_is_caught_forever() {
    // apertando sem parar, em vários ritmos: uma hora o outro cai, e sai do combo
    for who in [Who::Cat, Who::Pirate, Who::Viking] {
        for (a, b) in [(FIREBALL, PUNCH), (PUNCH, SWEEP), (PUNCH, KICK), (SWEEP, KICK), (PUNCH, PUNCH)] {
            for wait in [100, 160, 220, 300, 420] {
                let (mut d, mut t) = ready([who, Who::Clawd], 24.0);
                let mut i = IDLE;
                for k in 0..80 {
                    d.fighters[1].hp = 100.0;
                    tap(&mut i, if k % 2 == 0 { a } else { b });
                    t = run(&mut d, [i, IDLE], t, wait);
                    assert!(d.fighters[0].hits <= COMBO_FALL + 2, "{who:?} {a} {b} {wait}: {} golpes", d.fighters[0].hits);
                }
            }
        }
    }
}

#[test]
fn pirate_barrel_is_low_and_knocks_down() {
    let (d, _, lost) = duel_of([Who::Pirate, Who::Clawd], 50.0, SWEEP, IDLE, 900);
    assert!(lost[1] > 0.0 && d.fighters[1].knocked, "{lost:?}");
    assert!(duel_of([Who::Pirate, Who::Clawd], 50.0, SWEEP, HIGH, 900).2[1] > 4.0, "em pé não defende");
    assert!(chip(duel_of([Who::Pirate, Who::Clawd], 50.0, SWEEP, LOW, 900).2[1]));
    // um barril de cada vez
    let (mut d, t) = ready([Who::Pirate, Who::Clawd], 120.0);
    let mut i = IDLE;
    tap(&mut i, SWEEP);
    let t = run(&mut d, [i, IDLE], t, 660);
    assert_eq!(d.view().shots[0].kind, ShotKind::Barrel);
    tap(&mut i, SWEEP);
    run(&mut d, [i, IDLE], t, 100);
    assert!(d.fighters[0].strike.is_none());
}

#[test]
fn viking_charge_goes_through_a_punch_and_a_shot() {
    let mut punch = IDLE;
    tap(&mut punch, PUNCH);
    let (d, _, lost) = duel_of([Who::Viking, Who::Clawd], 21.0, FIREBALL, punch, 500);
    assert!(lost[0] > 0.0, "o soco pega");
    assert!(lost[1] > 0.0 && d.fighters[1].knocked, "mas a investida não para");
    let mut shot = IDLE;
    tap(&mut shot, FIREBALL);
    let (_, _, lost) = duel_of([Who::Viking, Who::Clawd], 62.0, FIREBALL, shot, 900);
    assert!(lost[0] > 0.0 && lost[1] > 0.0, "{lost:?}");
    // o super para
    let (mut d, t) = ready([Who::Viking, Who::Clawd], 60.0);
    d.fighters[1].meter = MAX_METER;
    let (mut a, mut b) = (IDLE, IDLE);
    tap(&mut b, SUPER);
    let t = run(&mut d, [a, b], t, 700);
    tap(&mut a, FIREBALL);
    run(&mut d, [a, b], t, 400);
    assert!(d.fighters[0].knocked && d.fighters[1].hp == 100.0);
}

#[test]
fn viking_quake_hits_both_sides_and_is_jumped_over() {
    let (d, _, lost) = duel_of([Who::Viking, Who::Clawd], 46.0, SWEEP, IDLE, 640);
    assert!(lost[1] > 0.0 && d.fighters[1].knocked);
    assert!(duel_of([Who::Viking, Who::Clawd], 46.0, SWEEP, HIGH, 640).2[1] > 4.0);
    assert!(chip(duel_of([Who::Viking, Who::Clawd], 46.0, SWEEP, LOW, 640).2[1]));
    // pulando na hora em que a onda sai
    let (mut d, t) = ready([Who::Viking, Who::Clawd], 40.0);
    let (mut a, mut b) = (IDLE, IDLE);
    tap(&mut a, SWEEP);
    let t = run(&mut d, [a, b], t, 270);
    tap(&mut b, JUMP);
    run(&mut d, [a, b], t, 700);
    assert_eq!(d.fighters[1].hp, 100.0);
}

#[test]
fn viking_axe_costs_a_bar_and_cannot_be_interrupted() {
    let (mut d, t) = ready([Who::Viking, Who::Clawd], 20.0);
    let (mut a, mut b) = (IDLE, IDLE);
    tap(&mut a, SPECIAL);
    let t = run(&mut d, [a, b], t, 100);
    assert!(d.fighters[0].strike.is_none(), "sem barra não sai");
    d.fighters[0].meter = 1.0;
    let t = run(&mut d, [a, b], t, 300);
    tap(&mut a, SPECIAL);
    tap(&mut b, PUNCH);
    run(&mut d, [a, b], t, 700);
    assert!(d.fighters[0].hp < 115.0 && d.fighters[0].meter < 1.0);
    assert!(d.fighters[1].hp <= 82.0 && d.fighters[1].knocked);
}

#[test]
fn viking_is_hard_to_knock_down() {
    // a rasteira derruba o Clawd, mas o viking só escorrega
    let (d, _, _) = duel_of([Who::Clawd, Who::Clawd], 20.0, SWEEP, IDLE, 420);
    assert!(d.fighters[1].knocked);
    let (d, _, lost) = duel_of([Who::Clawd, Who::Viking], 20.0, SWEEP, IDLE, 420);
    assert!(lost[1] > 0.0 && !d.fighters[1].knocked);
    // o arremesso derruba qualquer um
    let (d, _, _) = duel_of([Who::Clawd, Who::Viking], 16.0, GRAB, IDLE, 420);
    assert!(d.fighters[1].knocked);
}

/// Astronauta no alto, a `gap` do outro.
fn floating(gap: f32) -> (Duel, u64, Input) {
    let (mut d, t) = ready([Who::Astronaut, Who::Clawd], gap);
    let mut i = IDLE;
    tap(&mut i, JUMP);
    let t = run(&mut d, [i, IDLE], t, 260);
    assert!(!d.fighters[0].grounded());
    (d, t, i)
}

#[test]
fn astronaut_jet_boosts_once_per_jump() {
    let (mut d, t, mut i) = floating(90.0);
    tap(&mut i, JUMP);
    let t = run(&mut d, [i, IDLE], t, 32);
    assert_eq!(d.fighters[0].action, Action::Jet);
    assert!(d.fighters[0].vy < -0.1);
    let mut t = run(&mut d, [i, IDLE], t, 250);
    let vy = d.fighters[0].vy;
    tap(&mut i, JUMP);
    t = run(&mut d, [i, IDLE], t, 32);
    assert!(d.fighters[0].vy > vy, "só um por pulo");
    while !d.fighters[0].grounded() {
        t = run(&mut d, [i, IDLE], t, 16);
    }
    assert!(d.fighters[0].fuel, "no chão enche de novo");
    // os outros não têm jato
    let (mut d, t) = ready([Who::Clawd, Who::Clawd], 90.0);
    let mut i = IDLE;
    tap(&mut i, JUMP);
    let t = run(&mut d, [i, IDLE], t, 200);
    let vy = d.fighters[0].vy;
    tap(&mut i, JUMP);
    run(&mut d, [i, IDLE], t, 32);
    assert!(d.fighters[0].vy > vy);
}

#[test]
fn astronaut_shoots_down_from_the_air() {
    let (mut d, t, mut i) = floating(46.0);
    tap(&mut i, FIREBALL);
    let t = run(&mut d, [i, IDLE], t, 140);
    let v = d.view();
    assert_eq!(v.shots[0].kind, ShotKind::Star);
    let high = v.shots[0].y;
    let t = run(&mut d, [i, IDLE], t, 64);
    assert!(d.view().shots[0].y < high, "desce");
    run(&mut d, [i, IDLE], t, 500);
    assert!(d.fighters[1].hp < 100.0 && d.view().shots.is_empty());
    // no chão é a bola de laser de sempre
    let (d, _, _) = duel_of([Who::Astronaut, Who::Clawd], 90.0, FIREBALL, IDLE, 300);
    assert_eq!(d.view().shots[0].kind, ShotKind::Laser);
}

#[test]
fn astronaut_meteor_bounces_off_the_target() {
    let (mut d, t, mut i) = floating(16.0);
    tap(&mut i, SWEEP);
    let mut t = run(&mut d, [i, IDLE], t, 100);
    while d.fighters[1].hp == 100.0 {
        t = run(&mut d, [i, IDLE], t, 16);
        assert!(!d.fighters[0].grounded(), "passou direto");
    }
    let t = run(&mut d, [i, IDLE], t, 200);
    assert!(d.fighters[0].strike.is_none() && d.fighters[0].y > 10.0, "quica de volta para o alto");
    let _ = t;
    // S + chute no ar é o mesmo golpe
    let (mut d, t, mut i) = floating(60.0);
    i.down = true;
    tap(&mut i, KICK);
    run(&mut d, [i, IDLE], t, 32);
    assert_eq!(d.fighters[0].action, Action::Meteor);
}

/// Uma luta melhor de 3 entre dois robôs: quem ganhou e quanto durou a luta mesmo.
fn bout(who: [Who; 2], seed: u64) -> (Option<usize>, u64) {
    let mut d = Duel::between(who, Scene::Ring, Rules::new(3), 0);
    let mut bots = [Bot::new(seed), Bot::new(seed ^ 0x9e37_79b9)];
    let (mut t, mut fight) = (0, 0);
    while d.stage() != Stage::Over {
        t += 16;
        let inputs = [bots[0].input(&d, 0, t), bots[1].input(&d, 1, t)];
        d.tick(inputs, t);
        fight += 16 * (d.stage() == Stage::Fight) as u64;
        assert!(t < 10 * ROUND_MS, "a luta não acaba");
    }
    let winner = match d.outcome() {
        Some(Outcome::Winner(w)) => Some(w),
        _ => None,
    };
    (winner, fight)
}

#[test]
fn every_pair_of_robots_finishes_a_match() {
    for a in FIGHTERS {
        for b in FIGHTERS {
            bout([a, b], 40 + a.code() as u64 * 5 + b.code() as u64);
        }
    }
}

/// Todos contra todos, robô contra robô, trocando de lado: a taxa de vitória de cada linha.
/// `cargo test --release equilibrio -- --ignored --nocapture` (CLAWD_BOUTS muda o número de lutas).
#[test]
#[ignore]
fn equilibrio() {
    let bouts: u64 = std::env::var("CLAWD_BOUTS").ok().and_then(|n| n.parse().ok()).unwrap_or(4000);
    let n = FIGHTERS.len();
    let mut rate = vec![vec![0.5f32; n]; n];
    print!("{:>12}", "");
    FIGHTERS.iter().for_each(|w| print!("{:>12}", w.name()));
    println!("{:>9}{:>8}", "geral", "seg.");
    let mut long = vec![0u64; n];
    for a in 0..n {
        for b in a..n {
            let half = std::thread::scope(|s| {
                let jobs: Vec<_> = (0..4)
                    .map(|k| {
                        s.spawn(move || {
                            let (mut won, mut time) = (0.0f32, 0u64);
                            for i in (k..bouts).step_by(4) {
                                let left = i % 2 == 0;
                                let who = if left { [FIGHTERS[a], FIGHTERS[b]] } else { [FIGHTERS[b], FIGHTERS[a]] };
                                let (w, ms) = bout(who, i.wrapping_mul(7919) + 17);
                                won += w.map_or(0.5, |w| ((w == 0) == left) as u8 as f32);
                                time += ms;
                            }
                            (won, time)
                        })
                    })
                    .collect();
                jobs.into_iter().map(|j| j.join().unwrap()).fold((0.0, 0), |x, y| (x.0 + y.0, x.1 + y.1))
            });
            rate[a][b] = half.0 / bouts as f32;
            rate[b][a] = 1.0 - rate[a][b];
            long[a] += half.1;
            if a != b {
                long[b] += half.1;
            }
        }
    }
    let mut bad = Vec::new();
    for a in 0..n {
        print!("{:>12}", FIGHTERS[a].name());
        rate[a].iter().for_each(|r| print!("{:>11.1}%", r * 100.0));
        let all = (0..n).filter(|&b| b != a).map(|b| rate[a][b]).sum::<f32>() / (n - 1) as f32;
        println!("{:>8.1}%{:>7.0}s", all * 100.0, long[a] as f32 / (n as u64 * bouts) as f32 / 1000.0);
        if !(0.4..=0.6).contains(&all) || rate[a].iter().any(|r| !(0.2..=0.8).contains(r)) {
            bad.push(FIGHTERS[a].name());
        }
    }
    assert!(bad.is_empty(), "fora de equilíbrio: {bad:?}");
}
