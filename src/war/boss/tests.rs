use super::super::*;
use super::*;

/// Joga até o fim com dois robôs: quem ganhou, em quantas vezes.
fn play(mut war: War, seed: u64, level: Level) -> (bool, u32, War) {
    let mut bots = [Bot::new(level, seed), Bot::new(level, seed + 77)];
    while war.finished().is_none() {
        let input = bots[war.acting().team].input(&war);
        war.step(input);
    }
    (war.won(0), war.turn, war)
}

/// O equilíbrio: dois robôs Normais contra cada chefe, em cada dificuldade.
/// `cargo test boss_balance -- --ignored --nocapture`, em mais ou menos um minuto; com `CLAWD_GAMES=60` são
/// cinco, e a conta sai bem mais certa.
#[test]
#[ignore]
fn boss_balance() {
    let games = std::env::var("CLAWD_GAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(12u64);
    let mut off = Vec::new();
    for kind in BOSSES {
        for (level, goal) in [(Level::Easy, 80.0), (Level::Normal, 55.0), (Level::Hard, 30.0)] {
            let next = std::sync::atomic::AtomicU64::new(0);
            let all = std::sync::Mutex::new(Vec::new());
            std::thread::scope(|s| {
                for _ in 0..4 {
                    s.spawn(|| loop {
                        let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if seed >= games {
                            break;
                        }
                        let (won, turns, war) = play(War::with_boss(kind, level, seed, Rules::default()), seed, Level::Normal);
                        all.lock().unwrap().push((won, turns, war.boss.as_ref().unwrap().hp, war.fighters.iter().filter(|f| f.alive).count()));
                    });
                }
            });
            let all = all.into_inner().unwrap();
            let n = all.len() as f32;
            let wins = all.iter().filter(|g| g.0).count() as f32;
            let turns = all.iter().map(|g| g.1).sum::<u32>() as f32 / n;
            let left = all.iter().filter(|g| !g.0).map(|g| g.2).sum::<i32>() as f32 / (n - wins).max(1.0);
            let alive = all.iter().filter(|g| g.0).map(|g| g.3).sum::<usize>() as f32 / wins.max(1.0);
            println!("{:18} {level:?}: ganhou {:3.0}%, {turns:.1} vezes, sobrou {left:.0} de vida nas derrotas, {alive:.1} Clawds nas vitórias", kind.name(), wins / n * 100.0);
            // (com poucas partidas a sorte pesa: a folga é larga de propósito)
            if (wins / n * 100.0 - goal).abs() > 35.0 || !(15.0..45.0).contains(&turns) {
                off.push((kind, level, wins, turns));
            }
        }
    }
    assert!(off.is_empty(), "longe do alvo: {off:?}");
}

/// Tudo o que importa no jogo, para comparar dois lado a lado.
fn picture(war: &War) -> impl PartialEq + std::fmt::Debug {
    let b = war.boss.as_ref().unwrap();
    let boss = (b.hp, b.x.to_bits(), b.y.to_bits(), b.plan, b.act, b.leg, b.marks.iter().map(|m| (m.0.to_bits(), m.1.to_bits())).collect::<Vec<_>>());
    let team: Vec<_> = war.fighters.iter().map(|f| (f.x.to_bits(), f.y.to_bits(), f.hp, f.alive, f.poison)).collect();
    (war.turn, war.active, war.now, war.holes.len(), war.wind.to_bits(), war.props.len(), war.crates.len(), boss, team)
}

/// O chefe sai só da semente e dos comandos: dois jogos com os mesmos comandos são o mesmo jogo, passo a
/// passo, até o fim.
#[test]
fn the_same_seed_and_the_same_keys_make_the_same_boss_fight() {
    std::thread::scope(|s| {
        for (n, kind) in BOSSES.into_iter().enumerate() {
            s.spawn(move || {
                let (mut a, mut b) = (War::with_boss(kind, Level::Easy, 40 + n as u64, Rules::default()), War::with_boss(kind, Level::Easy, 40 + n as u64, Rules::default()));
                let mut bots = [Bot::new(Level::Normal, 1), Bot::new(Level::Normal, 2)];
                while a.finished().is_none() {
                    let input = bots[a.acting().team].input(&a);
                    a.step(input);
                    b.step(input);
                    assert_eq!(picture(&a), picture(&b), "{kind:?}");
                }
                assert!(a.world.land == b.world.land && a.holes == b.holes);
                assert!(b.finished() == a.finished() && a.turn > 6, "{kind:?}: {}", a.turn);
            });
        }
    });
}

/// Contra ele, com os times longe e nada no mapa além dele.
fn duel(kind: Kind, seed: u64) -> War {
    let mut war = War::with_boss(kind, Level::Normal, seed, Rules::from_picks([2, 1, 1, 2, 2]));
    war.props.clear();
    war.crates.clear();
    war.turn = 3;
    war.wind = 0.0;
    war.ammo.iter_mut().for_each(|a| a.fill(3));
    war
}

fn none() -> Input {
    Input::default()
}

/// Põe quem joga ao lado do chefe, num degrau, virado para ele.
fn beside(war: &mut War, far: f32) {
    let (x, y) = war.foe().unwrap().heart();
    let side = if x > war.world.land.w as f32 / 2.0 { -1.0 } else { 1.0 };
    // (o Clawd gigante é largo)
    let far = if war.foe().unwrap().kind == Kind::Giant { far + 48.0 } else { far };
    let (fx, fy) = ((x + side * far).round(), (y + 12.0).round());
    war.world.land.rect(fx as i32 - 60, fy as i32 - 60, 120, 60, 0);
    war.world.land.rect(fx as i32 - 12, fy as i32, 24, 8, 1);
    let me = war.active;
    let f = &mut war.fighters[me];
    (f.x, f.y, f.vx, f.vy, f.grounded, f.dir, f.aim) = (fx, fy, 0.0, 0.0, true, -side, 0.0);
    war.make_room();
}

/// Usa a arma e espera a vez acabar. Devolve quanto o chefe perdeu.
fn use_on(war: &mut War, w: Weapon, target: Option<(f32, f32)>, steps: usize) -> i32 {
    let before = war.boss.as_ref().unwrap().hp;
    war.step(none());
    war.step(Input { weapon: Some(w), ..none() });
    assert_eq!(war.weapon, w);
    (0..steps).for_each(|_| war.step(Input { fire: true, target, ..none() }));
    war.step(none());
    let turn = war.turn;
    for i in 0..1200 {
        // (o segundo tiro da espingarda)
        let again = w == Weapon::Shotgun && war.half_done() && i % 20 == 10;
        war.step(Input { fire: again, ..none() });
        if war.turn != turn || war.boss.as_ref().unwrap().act.is_some() {
            break;
        }
    }
    before - war.boss.as_ref().unwrap().hp
}

/// Cada arma faz alguma coisa que faz sentido no chefe: as de tiro machucam (uma vez só, por maior que ele
/// seja), e ele não sai do lugar.
#[test]
fn every_weapon_does_something_sensible_to_the_boss() {
    use Weapon::*;
    for kind in BOSSES {
        for w in [Bazooka, Grenade, Triple, Dynamite, Strike, Statue, Cat, Bird, Shotgun, Sticky, Mole, Mine, Stink, Pigeon, Cooker, Shove] {
            let mut war = duel(kind, 6);
            beside(&mut war, if matches!(w, Shove | Mine | Dynamite) { 30.0 } else { 62.0 });
            // no pé dele: a mina e a dinamite
            let at = war.foe().unwrap().heart();
            let place = (war.foe().unwrap().x, war.foe().unwrap().y);
            let marks = war.foe().unwrap().marks.clone();
            if matches!(w, Cat | Grenade | Cooker) {
                // (o que anda ou quica precisa de chão até lá)
                let f = war.acting().clone();
                war.world.land.rect(f.x.min(at.0) as i32, f.y as i32, (f.x - at.0).abs() as i32, 8, 1);
            }
            if matches!(w, Strike | Statue) {
                war.world.land.rect(at.0 as i32 - 60, 0, 120, at.1 as i32 - 70, 0);
            }
            let force = if matches!(w, Grenade | Cooker) { 14 } else if w.charges() { 40 } else { 1 };
            let mut lost = use_on(&mut war, w, Some(at), force);
            if w == Mine {
                // (ela acorda na vez seguinte)
                let hp = war.foe().unwrap().hp;
                (0..240).for_each(|_| war.step(none()));
                lost += hp - war.foe().unwrap().hp;
            }
            // (a tripla tem os pedaços além da bomba; a espingarda, dois tiros; o fedor e o empurrão, só a pancada)
            let most = match w {
                Triple => 130,
                Mine => 70,
                Shotgun => 2 * (25.0 * SORE) as i32 + 2,
                _ => (w.blast().1 * 1.5 * SORE) as i32 + 25,
            };
            assert!(lost > 0 && lost <= most, "{kind:?} {w:?}: tirou {lost}");
            let b = war.foe().unwrap();
            assert!(b.act.is_some() || (b.x, b.y) == place, "{kind:?} {w:?}: saiu do lugar");
            if w == Stink {
                assert!(b.poison > 0, "{kind:?}");
            }
            if w == Shove && !marks.is_empty() && b.act.is_none() {
                assert!(b.marks != marks, "{kind:?}: o empurrão entorta a marca");
            }
        }
    }
}

/// Um estouro só conta uma vez, por mais pedaços dele que alcance; os seguintes da mesma vez valem menos.
#[test]
fn one_blast_hurts_a_big_body_once() {
    for kind in BOSSES {
        let mut war = duel(kind, 2);
        let (x, y) = war.foe().unwrap().heart();
        let full = war.boss.as_ref().unwrap().hp;
        war.explode(x, y, 60.0, 50.0);
        let one = full - war.boss.as_ref().unwrap().hp;
        assert!((50..=75).contains(&one), "{kind:?}: {one}");
        war.explode(x, y, 60.0, 50.0);
        let two = full - one - war.boss.as_ref().unwrap().hp;
        assert!(two < one / 2 + 1, "{kind:?}: {two}");
        (0..8).for_each(|_| war.explode(x, y, 60.0, 50.0));
        let all = full - war.boss.as_ref().unwrap().hp;
        assert!(all <= one * 3 / 2 + 4, "{kind:?}: {all} de {one}");
        assert!(!war.can_warp(x, y), "ninguém aparece dentro dele");
    }
}

/// Quem não sai do lugar apanha, esteja onde estiver: não existe canto a salvo, e o chefe não emperra em
/// buraco nem em parede.
#[test]
fn there_is_no_safe_corner_and_nothing_holds_him() {
    std::thread::scope(|s| {
        for kind in BOSSES {
            s.spawn(move || {
                for seed in 0..4 {
                    // sem maré: só ele machuca
                    let mut war = War::with_boss(kind, Level::Normal, seed, Rules::from_picks([1, 1, 0, 2]));
                    war.props.clear();
                    // enterra um de cada time num canto fechado, e cava a volta do chefe
                    let (w, h) = (war.world.land.w as f32, war.world.land.h as f32);
                    for (i, x) in [(0, 40.0), (war.rules.team(), w - 40.0)] {
                        war.world.land.rect(x as i32 - 30, h as i32 - 110, 60, 60, 1);
                        war.world.land.rect(x as i32 - 7, h as i32 - 80, 14, 14, 0);
                        let f = &mut war.fighters[i];
                        (f.x, f.y, f.grounded, f.vx, f.vy) = (x, h - 66.0, true, 0.0, 0.0);
                    }
                    let hp: i32 = war.team_hp(0) + war.team_hp(1);
                    let (mut acts, mut places) = (0, Vec::new());
                    let mut busy = false;
                    while war.finished().is_none() && war.turn < 60 {
                        if !war.effects.is_empty() && war.turn > 40 {
                            war.crates.clear();
                        }
                        war.step(Input { skip: matches!(war.phase, Phase::Turn { .. }), ..none() });
                        let b = war.boss.as_ref().unwrap();
                        if b.act.is_some() && !busy {
                            acts += 1;
                        }
                        busy = b.act.is_some();
                        places.push(b.x as i32);
                        assert!(b.x > 0.0 && b.x < w && b.y > -200.0 && b.y < h, "{kind:?}: fora do mapa em {},{}", b.x, b.y);
                    }
                    places.sort_unstable();
                    places.dedup();
                    assert!(acts >= 5 && places.len() > 1, "{kind:?} {seed}: parou");
                    let left = war.team_hp(0) + war.team_hp(1);
                    assert!(left < hp / 4, "{kind:?} {seed}: {left} de {hp} sem ninguém se mexer, em {} vezes", war.turn);
                }
            });
        }
    });
}

/// O que ele marcou é o que ele faz: quem saiu das marcas não leva o golpe.
#[test]
fn he_only_hits_what_he_marked() {
    for kind in BOSSES {
        let mut hits = 0;
        for seed in 0..12 {
            let mut war = War::with_boss(kind, Level::Hard, seed, Rules::default());
            war.props.clear();
            for _ in 0..3 {
                while !war.boss_busy() && war.finished().is_none() {
                    war.step(Input { skip: matches!(war.phase, Phase::Turn { .. }), ..none() });
                }
                let Some(b) = war.boss.clone().filter(|b| b.act.is_some()) else { break };
                let before: Vec<(f32, f32, i32)> = war.fighters.iter().map(|f| (f.x, f.y, f.hp)).collect();
                while war.boss_busy() {
                    war.step(none());
                }
                for (f, old) in war.fighters.iter().zip(&before).filter(|(f, _)| f.alive) {
                    let hit = old.2 - f.hp;
                    let warned = b.threat(&war, old.0, old.1);
                    hits += i32::from(hit > 0 && warned);
                    // (a sacudida do chão em volta tira pouco)
                    assert!(warned || hit <= 13, "{kind:?} {seed} {:?}: tirou {hit} de quem estava fora em {old:?}, marcas {:?}", b.plan, b.marks);
                }
            }
        }
        assert!(hits > 10, "{kind:?}: {hits}");
    }
}

/// Um time todo fora não acaba o jogo; os dois, sim. E derrubar o chefe é vitória dos dois.
#[test]
fn the_pair_wins_and_loses_together() {
    let mut war = duel(Kind::Giant, 3);
    (0..3).for_each(|i| (war.fighters[i].alive, war.fighters[i].hp) = (false, 0));
    war.active = 3;
    for _ in 0..4000 {
        war.step(Input { skip: matches!(war.phase, Phase::Turn { .. }), ..none() });
        assert!(war.acting().team == 1 && !matches!(war.phase, Phase::Over { .. }));
        if war.turn > 5 {
            break;
        }
    }
    let mut lost = war.clone();
    lost.fighters.iter_mut().for_each(|f| (f.alive, f.hp) = (false, 0));
    war.boss.as_mut().unwrap().hp = 1;
    let (x, y) = war.foe().unwrap().heart();
    while !matches!(war.phase, Phase::Turn { .. }) {
        war.step(none());
    }
    war.explode(x, y, 30.0, 50.0);
    for game in [&mut war, &mut lost] {
        for _ in 0..4000 {
            game.step(Input { skip: matches!(game.phase, Phase::Turn { .. }), ..none() });
        }
        assert!(game.finished().is_some());
    }
    assert!(war.won(0) && war.won(1) && war.boss.as_ref().unwrap().gone);
    assert!(!lost.won(0) && !lost.won(1));
}

/// O colega caiu: quem recebia o jogo assume dali, em qualquer momento, e ele vai até o fim.
#[test]
fn whoever_was_only_watching_can_take_over() {
    for (n, kind) in BOSSES.into_iter().enumerate() {
        for stop in [500, 3300, 5200, 8100] {
            let make = || War::with_boss(kind, Level::Easy, 70 + n as u64, Rules::from_picks([1, 1, 0, 0]));
            let (mut host, mut guest) = (make(), make());
            let mut bot = Bot::new(Level::Normal, 9);
            for _ in 0..stop {
                let input = bot.input(&host);
                host.step(input);
                let seen = crate::warnet::state_json(&host, guest.holes.len());
                crate::warnet::apply(&mut guest, &seen).unwrap();
            }
            guest.adopt();
            let mut bot = Bot::new(Level::Normal, 10);
            for _ in 0..200_000 {
                if guest.finished().is_some() {
                    break;
                }
                let input = bot.input(&guest);
                guest.step(input);
            }
            assert!(guest.finished().is_some(), "{kind:?} parou em {stop}");
            assert!(guest.fighters.iter().all(|f| !f.swallowed()));
        }
    }
}

/// Com chefe, o robô continua pensando aos poucos.
#[test]
fn the_robot_still_thinks_a_little_at_a_time() {
    let worst = std::sync::atomic::AtomicU32::new(0);
    std::thread::scope(|s| {
        for kind in BOSSES {
            let worst = &worst;
            s.spawn(move || {
                let mut war = War::with_boss(kind, Level::Normal, 5, Rules::from_picks([4, 1, 1, 1, 2]));
                let mut bot = Bot::new(Level::Hard, 5);
                while war.finished().is_none() {
                    let breath = Breath::new();
                    let input = bot.input(&war);
                    worst.fetch_max(breath.spent(), std::sync::atomic::Ordering::Relaxed);
                    let breath = Breath::new();
                    war.step(input);
                    worst.fetch_max(breath.spent(), std::sync::atomic::Ordering::Relaxed);
                }
            });
        }
    });
    let worst = worst.into_inner();
    // (a mesma folga que o robô tem sem chefe)
    assert!(worst < 2 * breath::MAX, "{worst}");
}

/// O robô parceiro sai de onde o chefe marcou, quase sempre.
#[test]
fn the_robot_leaves_the_marks() {
    let (mut marked, mut out) = (0, 0);
    for kind in BOSSES {
        for seed in 0..6 {
            let mut war = War::with_boss(kind, Level::Easy, seed, Rules::default());
            let mut bot = Bot::new(Level::Normal, seed);
            while war.turn < 9 && war.finished().is_none() {
                let (turn, who) = (war.turn, war.active);
                let was = war.marked(war.acting().x, war.acting().y);
                while war.turn == turn && !war.boss_busy() && war.finished().is_none() {
                    let input = bot.input(&war);
                    war.step(input);
                }
                if was && war.fighters[who].alive {
                    marked += 1;
                    let f = &war.fighters[who];
                    out += i32::from(war.boss.as_ref().is_none_or(|b| !b.threat(&war, f.x, f.y)));
                }
                while war.boss_busy() {
                    war.step(none());
                }
            }
        }
    }
    println!("marcado {marked} vezes, saiu {out}");
    assert!(marked > 15 && out * 10 >= marked * 6, "{out} de {marked}");
}
