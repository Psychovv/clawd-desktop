//! A guerra de sempre não muda: partidas inteiras de robô contra robô, comparadas com números gravados
//! antes de o chefão existir. Se um destes mudar, a mesma semente virou outra partida: o replay, o mapa
//! do dia e quem está com a versão anterior deixam de bater.

use super::reel::Reel;
use super::*;


/// Um resumo de tudo o que dá para ver no jogo.
fn digest(sum: &mut u64, war: &War) {
    let mut add = |n: u64| *sum = (*sum ^ n).wrapping_mul(0x0100_0000_01b3).rotate_left(5);
    [u64::from(war.turn), war.active as u64, war.now, war.holes.len() as u64, war.wind.to_bits().into(), war.world.sea.to_bits().into()].into_iter().for_each(&mut add);
    for f in &war.fighters {
        [f.x.to_bits().into(), f.y.to_bits().into(), f.hp as u64, u64::from(f.alive), f.aim.to_bits().into(), f.shield as u64].into_iter().for_each(&mut add);
    }
    for h in &war.holes {
        [h.0, h.1, h.2].into_iter().for_each(|v| add(v.to_bits().into()));
    }
    war.crates.iter().for_each(|c| add(c.x.to_bits().into()));
    war.props.iter().for_each(|p| add(p.x.to_bits().into()));
    war.ammo.iter().flatten().for_each(|n| add((*n).into()));
}

/// Joga até o fim e devolve o turno em que acabou, quem ganhou, o resumo e o melhor lance (quem e quanto).
fn whole(mut war: War, seed: u64) -> (u32, usize, u64, (usize, i32)) {
    let mut bots = [Bot::new(Level::Normal, seed), Bot::new(Level::Hard, seed + 1)];
    let (mut sum, mut turn, mut reel) = (0xcbf2_9ce4_8422_2325, 0, Reel::default());
    while war.finished().is_none() {
        if war.turn != turn {
            turn = war.turn;
            digest(&mut sum, &war);
        }
        let input = bots[war.acting().team].input(&war);
        reel.keys(&war, input);
        war.step(input);
    }
    reel.look(&war);
    digest(&mut sum, &war);
    let best = reel.stats.best.map_or((9, 0), |b| (b.who, b.dealt));
    (war.turn, war.finished().flatten().unwrap_or(9), sum, best)
}

fn games() -> Vec<(War, u64)> {
    let rules = |picks: [u64; 6]| Rules::from_picks(picks);
    vec![
        (War::with_rules(Map::Jungle, 3, Rules::default()), 3),
        (War::with_rules(Map::Park, 8, Rules::default()), 8),
        (War::with_rules(Map::Office, 5, Rules::default()), 5),
        (War::with_rules(Map::Isles, 21, rules([4, 1, 1, 1, 2, 1])), 21),
        (War::with_rules(Map::Snow, 14, rules([1, 1, 0, 0, 1, 2])), 14),
        (daily::war(2026_1224), 1),
    ]
}

/// O sorteio, sem jogar: não depende do seno do sistema, então vale em qualquer PC.
#[test]
fn the_same_seed_still_deals_the_same_war() {
    let sums: Vec<u64> = games()
        .into_iter()
        .map(|(war, _)| {
            let mut sum = 0;
            digest(&mut sum, &war);
            sum
        })
        .collect();
    assert_eq!(sums, DEALT);
}

/// A partida toda. (A mira usa o seno do sistema: em outro sistema a conta sai um fio diferente.)
#[cfg(target_os = "linux")]
#[test]
fn the_same_war_still_ends_the_same_way() {
    let ends: Vec<_> = std::thread::scope(|s| games().into_iter().map(|(war, seed)| s.spawn(move || whole(war, seed))).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).collect());
    assert_eq!(ends, PLAYED);
}

const DEALT: [u64; 6] = [14075625149331060859, 16717315683611922702, 779221391586334728, 17757750865047017459, 3891520017444778095, 16573369432207968477];
#[cfg(target_os = "linux")]
const PLAYED: [(u32, usize, u64, (usize, i32)); 6] = [
    (21, 1, 9431574364020880864, (4, 62)),
    (22, 1, 1947808999798331133, (4, 50)),
    (27, 0, 476126819273937349, (2, 100)),
    (32, 0, 13701002336096689774, (1, 100)),
    (9, 1, 5740937294143837465, (2, 50)),
    (20, 0, 5379223193180231967, (1, 63)),
];
