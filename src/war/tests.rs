//! Os testes das regras da guerra.

use super::arms::AMMO;
use super::body::step_along;
use super::mull::land_at;
use super::things::MAX_CRATES;
use super::*;
use crate::warmap::PLACES as MAPS;

const MAX_HP: i32 = 100;
const W: i32 = 640;
const H: i32 = 340;

/// Só o terreno, guardado: as contas do teste dos presos pedem muitas vezes.
fn war_world(map: Map, seed: u64) -> std::rc::Rc<World> {
    thread_local!(static LAST: std::cell::RefCell<Option<(Map, u64, std::rc::Rc<World>)>> = const { std::cell::RefCell::new(None) });
    LAST.with_borrow_mut(|last| {
        if last.as_ref().is_none_or(|l| (l.0, l.1) != (map, seed)) {
            *last = Some((map, seed, std::rc::Rc::new(War::new(map, seed).world)));
        }
        last.as_ref().unwrap().2.clone()
    })
}

pub(super) fn none() -> Input {
    Input::default()
}

/// Campo liso (chão em y = 200), só com quem o teste puser.
pub(super) fn flat() -> War {
    let mut war = War::new(Map::Isles, 7);
    war.world.land = Land::empty(W, H);
    war.world.land.rect(0, 200, W, H - 200, 1);
    war.world.sea = H as f32 - SEA;
    war.props.clear();
    for (i, f) in war.fighters.iter_mut().enumerate() {
        f.x = 60.0 + i as f32 * 90.0;
        f.y = 200.0;
        f.grounded = true;
        f.dir = 1.0;
    }
    war.active = 0;
    war.wind = 0.0;
    // depois da primeira rodada: todas as armas valem
    war.turn = 3;
    for w in [Weapon::Cat, Weapon::Strike, Weapon::Undo] {
        // como se já tivesse pegado uma caixa de cada
        war.ammo.iter_mut().for_each(|a| a[w.slot()] = 1);
    }
    war
}

pub(super) fn run(war: &mut War, n: usize, input: Input) {
    for _ in 0..n {
        war.step(input);
    }
}

pub(super) fn until_next_turn(war: &mut War) {
    let turn = war.turn;
    for _ in 0..2000 {
        if war.turn != turn || matches!(war.phase, Phase::Over { .. }) {
            return;
        }
        war.step(none());
    }
    panic!("o turno não acabou: {:?}", war.phase);
}

#[test]
fn everyone_starts_on_solid_ground_in_every_map() {
    let check = |map: Map| {
        for seed in 0..40 {
            let mut war = War::new(map, seed);
            run(&mut war, 60, none());
            for f in &war.fighters {
                assert!(f.alive && f.grounded && f.hp == MAX_HP, "{map:?} semente {seed}: {f:?}");
            }
            assert!(war.props.len() >= 5, "{map:?} semente {seed}: {}", war.props.len());
            assert!(war.props.iter().all(|p| p.fuse.is_none()), "ninguém nasce em cima de mina");
        }
    };
    std::thread::scope(|s| MAPS.iter().for_each(|&map| drop(s.spawn(move || check(map)))));
}

#[test]
fn the_same_seed_makes_the_same_map() {
    for map in MAPS {
        assert!(War::new(map, 5).world.land == War::new(map, 5).world.land);
        assert!(War::new(map, 5).world.land != War::new(map, 6).world.land);
        assert_eq!(Map::from_code(map.code() as u64), Some(map));
    }
}

#[test]
fn a_mine_beeps_and_blows_and_a_barrel_goes_with_the_blast() {
    let mut war = flat();
    war.props = vec![
        Prop { thing: Thing::Mine, x: 90.0, y: 200.0, vy: 0.0, fuse: None, born: 0 },
        Prop { thing: Thing::Barrel, x: 108.0, y: 200.0, vy: 0.0, fuse: None, born: 0 },
    ];
    war.fighters[1].x = 400.0;
    run(&mut war, 60, none());
    assert_eq!(war.props.len(), 2);
    run(&mut war, 50, Input { right: true, ..none() });
    assert!(war.props[0].fuse.is_some());
    run(&mut war, 100, none());
    assert!(war.props.is_empty(), "o barril foi junto");
    assert!(war.fighters[0].hp < MAX_HP);
}

#[test]
fn the_air_strike_rains_where_the_mouse_is() {
    let mut war = flat();
    war.fighters[3].x = 500.0;
    run(&mut war, 2, Input { weapon: Some(Weapon::Strike), ..none() });
    war.step(Input { fire: true, ..none() });
    assert!(war.shells.is_empty(), "sem lugar não atira");
    war.step(none());
    war.step(Input { fire: true, target: Some((500.0, 190.0)), ..none() });
    assert_eq!(war.shells.len(), 5);
    until_next_turn(&mut war);
    assert!(war.fighters[3].hp < 80 && war.fighters[0].hp == MAX_HP);
    assert!(!war.has(0, Weapon::Strike));
    war.map = Map::Cave;
    assert!(!war.has(1, Weapon::Strike), "na caverna tem teto");
}

#[test]
fn teleport_goes_only_where_it_fits() {
    let mut war = flat();
    let click = |x, y| Input { fire: true, target: Some((x, y)), ..none() };
    run(&mut war, 2, Input { weapon: Some(Weapon::Teleport), ..none() });
    war.step(click(500.0, 250.0));
    assert_eq!(war.fighters[0].x, 60.0, "dentro da terra não");
    war.step(none());
    war.step(click(500.0, 190.0));
    assert_eq!(war.fighters[0].x, 500.0);
    until_next_turn(&mut war);
    assert!(war.fighters[0].grounded && war.fighters[0].hp == MAX_HP);
}

#[test]
fn the_jet_flies_and_the_turn_goes_on() {
    let mut war = flat();
    run(&mut war, 2, Input { weapon: Some(Weapon::Jet), ..none() });
    war.step(Input { fire: true, ..none() });
    war.step(none());
    assert!(war.jet.is_some());
    run(&mut war, 60, Input { up: true, right: true, ..none() });
    let f = war.acting();
    assert!(f.y < 160.0 && f.x > 75.0, "{f:?}");
    let mut steps = 0;
    while war.jet.is_some() {
        war.step(Input { up: true, ..none() });
        steps += 1;
    }
    assert!((60..300).contains(&steps), "o combustível acaba: {steps}");
    assert!(matches!(war.phase, Phase::Turn { .. }) && war.active == 0);
}

#[test]
fn the_statue_breaks_everything_down_to_the_sea() {
    let mut war = flat();
    war.ammo[0][Weapon::Statue.slot()] = 1;
    war.fighters.iter_mut().skip(1).for_each(|f| f.x = 60.0);
    run(&mut war, 2, Input { weapon: Some(Weapon::Statue), ..none() });
    war.step(Input { fire: true, target: Some((400.0, 100.0)), ..none() });
    until_next_turn(&mut war);
    assert!((200..H).all(|y| !war.world.land.at(400, y)));
}

#[test]
fn the_moon_is_light() {
    let hop = |map: Map| {
        let mut war = flat();
        war.world.gravity = GRAVITY * map.gravity();
        war.step(Input { jump: true, ..none() });
        let mut top = 200.0f32;
        for _ in 0..80 {
            war.step(none());
            top = top.min(war.acting().y);
        }
        200.0 - top
    };
    assert!(hop(Map::Moon) > 1.7 * hop(Map::Snow));
}

#[test]
fn walks_jumps_and_climbs_small_steps() {
    let mut war = flat();
    for x in 80..W {
        for y in 197..200 {
            war.world.land.set(x, y, 1);
        }
    }
    run(&mut war, 60, Input { right: true, ..none() });
    let f = war.acting();
    assert!(f.x > 85.0 && f.y == 197.0, "{f:?}");
    war.step(Input { jump: true, ..none() });
    run(&mut war, 10, none());
    assert!(!war.acting().grounded && war.acting().y < 190.0);
    run(&mut war, 80, none());
    assert!(war.acting().grounded && war.acting().hp == MAX_HP, "pular não machuca");
}

/// Um pulo num degrau de altura `h`, a `gap` pixels dele. Subiu?
fn climbs(h: i32, gap: i32) -> bool {
    let mut war = flat();
    war.world.land.rect(300, 200 - h, 200, h, 1);
    war.fighters[0].x = (300 - HALF - 1 - gap) as f32;
    war.step(Input { jump: true, ..none() });
    run(&mut war, 80, none());
    assert!(war.acting().grounded);
    war.acting().y == (200 - h) as f32
}

#[test]
fn a_jump_next_to_a_step_climbs_it() {
    for h in [5, 10, 15, 20, 25] {
        for gap in [0, 2, 8, 16, 24] {
            assert!(climbs(h, gap), "degrau de {h} a {gap}");
        }
    }
    assert!(!climbs(35, 4));
}

/// Aperta Enter, espera `wait` passos e aperta de novo; devolve (altura, quanto andou).
fn double(war: &mut War, wait: usize) -> (f32, f32) {
    let (x, y) = (war.acting().x, war.acting().y);
    let jump = Input { jump: true, ..none() };
    war.step(jump);
    run(war, wait, none());
    war.step(jump);
    let mut top = y;
    for _ in 0..200 {
        war.step(none());
        top = top.min(war.acting().y);
    }
    assert!(war.acting().grounded && war.acting().hp == MAX_HP && war.acting().flip_at.is_none());
    (y - top, war.acting().x - x)
}

#[test]
fn two_enters_make_a_backflip_as_high_no_matter_how_fast() {
    for map in [Map::Isles, Map::Moon] {
        let results: Vec<(f32, f32)> = [1, 5, 9, 13]
            .map(|wait| {
                let mut war = flat();
                war.world.gravity = GRAVITY * map.gravity();
                war.fighters[0].x = 200.0;
                double(&mut war, wait)
            })
            .to_vec();
        for (up, along) in &results {
            let want = 190.0 * 190.0 / (2.0 * GRAVITY * map.gravity());
            assert!((up - want).abs() < 4.0, "{map:?} {results:?}");
            assert!((*along + 28.0 / map.gravity()).abs() < 8.0, "{map:?} {results:?}");
        }
    }
    // devagar demais: é só outro pedido de pulo, e não vira mortal
    let mut war = flat();
    assert!(double(&mut war, 25).1 > 40.0);
}

#[test]
fn the_straight_jump_goes_up_and_lands_in_place() {
    let mut war = flat();
    war.step(Input { hop: true, ..none() });
    let mut top = 200.0f32;
    for _ in 0..90 {
        war.step(none());
        top = top.min(war.acting().y);
    }
    assert!((36.0..44.0).contains(&(200.0 - top)), "{top}");
    assert!(war.acting().grounded && war.acting().x == 60.0);
}

#[test]
fn a_tap_only_turns_and_the_walk_speeds_up_and_brakes() {
    let mut war = flat();
    let left = Input { left: true, ..none() };
    run(&mut war, 4, left);
    assert!(war.acting().dir == -1.0 && war.acting().x == 60.0);
    run(&mut war, 4, none());
    war.fighters[0].x = 300.0;
    run(&mut war, 63, left);
    let far = 300.0 - war.acting().x;
    assert!((25.0..31.0).contains(&far), "{far}");
    let x = war.acting().x;
    run(&mut war, 10, none());
    assert!((0.1..3.0).contains(&(x - war.acting().x)), "freia logo");
}

#[test]
fn braking_never_slides_off_the_edge() {
    for x in 0..12 {
        let mut war = flat();
        war.world.land = Land::empty(W, H);
        war.world.land.rect(0, 200, 120, 20, 1);
        war.fighters[0].x = 100.0;
        run(&mut war, 18 + x, Input { right: true, ..none() });
        if war.acting().grounded {
            run(&mut war, 20, none());
            assert!(war.acting().grounded, "{x}: {:?}", war.acting());
        }
    }
}

#[test]
fn slopes_are_slower() {
    let up = |slope: i32| {
        let mut war = flat();
        for x in 70..200 {
            let t = ((x - 70) * slope).min(150);
            war.world.land.rect(x, 200 - t, 1, t, 1);
        }
        run(&mut war, 90, Input { right: true, ..none() });
        war.acting().x - 60.0
    };
    assert!(up(0) > up(1) * 1.2 && up(1) > up(3) * 1.2, "{} {} {}", up(0), up(1), up(3));
    assert!(up(3) > 10.0);
}

#[test]
fn jumps_asked_a_little_late_or_early_still_work() {
    // já saiu da beirada
    let mut war = flat();
    war.world.land = Land::empty(W, H);
    war.world.land.rect(0, 200, 90, 20, 1);
    war.world.land.rect(100, 260, 300, 20, 1);
    while war.acting().grounded {
        war.step(Input { right: true, ..none() });
    }
    run(&mut war, 2, none());
    war.step(Input { jump: true, ..none() });
    assert!(war.acting().vy < -100.0);
    // ainda não tocou o chão
    let mut war = flat();
    war.step(Input { hop: true, ..none() });
    while war.acting().vy < 130.0 {
        war.step(none());
    }
    war.step(Input { hop: true, ..none() });
    assert!(war.acting().vy > 0.0);
    run(&mut war, 9, none());
    assert!(war.resting() && war.acting().vy == 0.0, "pediu cedo demais: ainda está se ajeitando");
    run(&mut war, 60, none());
    assert!(war.acting().grounded, "e o pedido velho não vale mais");
    // longe do chão e muito tempo depois da beirada: nada
    let mut war = flat();
    war.fighters[0].y = 60.0;
    war.fighters[0].grounded = false;
    run(&mut war, 20, none());
    war.step(Input { jump: true, ..none() });
    assert!(war.acting().vy > 0.0);
}

#[test]
fn a_jump_asks_for_a_pause_and_a_small_step_does_not() {
    let mut war = flat();
    war.step(Input { jump: true, ..none() });
    while !war.acting().grounded {
        war.step(none());
    }
    // não anda, mas vira e mira
    let (x, aim) = (war.acting().x, war.acting().aim);
    run(&mut war, 20, Input { left: true, up: true, ..none() });
    assert!(war.resting() && war.acting().x == x && war.acting().dir < 0.0 && war.acting().aim > aim);
    // pulo pedido no fim da pausa sai assim que ela acaba
    war.step(Input { hop: true, ..none() });
    assert!(war.acting().grounded);
    run(&mut war, 12, none());
    assert!(!war.acting().grounded);
    // descer um degrau andando não para ninguém
    let mut war = flat();
    war.world.land = Land::empty(W, H);
    war.world.land.rect(0, 200, 90, 60, 1);
    war.world.land.rect(90, 215, 300, 45, 1);
    run(&mut war, 130, Input { right: true, ..none() });
    assert!(war.acting().y == 215.0 && war.acting().x > 105.0, "{}", war.acting().x);
    // pular sem parar quase não compensa
    let far = |jump: bool| {
        let mut war = flat();
        for _ in 0..400 {
            // um toque por pulo (dois seguidos dão o mortal)
            let press = jump && war.acting().grounded && !war.prev.jump;
            war.step(Input { right: true, jump: press, ..none() });
        }
        war.acting().x - 60.0
    };
    assert!(far(true) > far(false) && far(true) < far(false) * 1.4, "{} {}", far(true), far(false));
}

#[test]
fn after_the_shot_there_is_time_to_run_but_not_forever() {
    let shot = |after: Input| {
        let mut war = flat();
        war.fighters[0].aim = 60.0;
        throw(&mut war, Weapon::Bazooka, 30);
        let turn = war.turn;
        let mut n = 0;
        while war.phase == Phase::Flying {
            war.step(after);
            n += 1;
        }
        assert_eq!(war.turn, turn);
        (n as u64 * STEP_MS, war.fighters[0].x)
    };
    let (still, x) = shot(none());
    let (ran, far) = shot(Input { right: true, ..none() });
    assert_eq!(x, 60.0);
    assert!(far > 140.0 && ran <= moves::RETREAT_MS + 100, "{far} {ran}");
    assert!(still + 300 < ran, "parado, a vez acaba com o tiro: {still} {ran}");
    // quem se machucou não foge
    let mut war = flat();
    throw(&mut war, Weapon::Bazooka, 30);
    war.hurt(0, 5);
    let x = war.fighters[0].x;
    run(&mut war, 30, Input { right: true, ..none() });
    assert_eq!(war.fighters[0].x, x);
}

#[test]
fn the_robot_climbs_a_tall_wall_with_a_backflip() {
    let mut war = flat();
    war.world.land.rect(100, 155, 400, 45, 1);
    for f in war.fighters.iter_mut().skip(1) {
        (f.x, f.y) = (400.0 + f.x / 10.0, 155.0);
    }
    war.fighters[0].x = 85.0;
    let mut bot = Bot::new(Level::Normal, 1);
    bot.turn = war.turn;
    bot.walk_until = war.now + 6000;
    for _ in 0..370 {
        let input = if bot.scale.is_some() { bot.input(&war) } else { bot.walk(&war) };
        war.step(input);
    }
    assert!(war.acting().y <= 155.0, "{:?}", war.acting());
}

#[test]
fn a_wall_stops_the_walk() {
    let mut war = flat();
    for y in 170..200 {
        war.world.land.set(80, y, 1);
    }
    run(&mut war, 100, Input { right: true, ..none() });
    assert!(war.acting().x < 80.0);
}

#[test]
fn holding_fires_harder_and_the_blast_digs() {
    let mut far = Vec::new();
    for hold in [20, 45] {
        let mut war = flat();
        war.fighters.truncate(6);
        war.fighters[0].aim = 45.0;
        for f in war.fighters.iter_mut().skip(1) {
            f.x = 620.0;
        }
        run(&mut war, 2, none());
        run(&mut war, hold, Input { fire: true, ..none() });
        war.step(none());
        assert_eq!(war.phase, Phase::Flying);
        while !war.shells.is_empty() {
            war.step(none());
        }
        let boom = war.effects.iter().find(|e| matches!(e.fx, Fx::Boom { .. })).expect("explodiu");
        assert!(!war.world.land.at(boom.x as i32, 203), "abriu buraco");
        assert!(!war.dirty.is_empty());
        far.push(boom.x);
    }
    assert!(far[1] > far[0] + 40.0, "{far:?}");
}

#[test]
fn holding_too_long_fires_by_itself_and_only_once() {
    let mut war = flat();
    run(&mut war, 2, none());
    run(&mut war, 100, Input { fire: true, ..none() });
    assert!(war.charge.is_none());
    assert!(war.shells.len() <= 1 && !matches!(war.phase, Phase::Turn { .. }));
}

#[test]
fn wind_pushes_the_bazooka_but_not_the_grenade() {
    let mut war = flat();
    war.fighters.iter_mut().skip(1).for_each(|f| f.x = 635.0);
    war.fighters[0].x = 250.0;
    war.fighters[0].aim = 70.0;
    let f = war.fighters[0].clone();
    let mut at = |weapon, wind| {
        war.wind = wind;
        land_at(&war, &f, weapon, 0.5).unwrap().0
    };
    assert!(at(Weapon::Bazooka, 1.0) > at(Weapon::Bazooka, -1.0) + 30.0);
    assert_eq!(at(Weapon::Grenade, 1.0), at(Weapon::Grenade, -1.0));
}

#[test]
fn turns_alternate_between_teams_and_members() {
    let mut war = flat();
    war.next = [1, 0];
    let mut order = vec![war.active];
    for _ in 0..6 {
        war.step(Input { skip: true, ..none() });
        until_next_turn(&mut war);
        order.push(war.active);
    }
    assert_eq!(order, [0, 3, 1, 4, 2, 5, 0]);
}

#[test]
fn time_runs_out() {
    let mut war = flat();
    let steps = (war.rules.turn_ms() / STEP_MS) as usize + 2;
    run(&mut war, steps, none());
    assert!(!matches!(war.phase, Phase::Turn { .. }));
}

#[test]
fn shove_throws_the_neighbour_into_the_sea() {
    let mut war = flat();
    for x in 85..W {
        for y in 0..H {
            war.world.land.set(x, y, 0);
        }
    }
    war.fighters[3].x = 72.0;
    war.fighters.iter_mut().enumerate().filter(|(i, _)| ![0, 3].contains(i)).for_each(|(_, f)| f.x = 20.0);
    run(&mut war, 2, Input { weapon: Some(Weapon::Shove), ..none() });
    war.step(Input { fire: true, ..none() });
    until_next_turn(&mut war);
    assert!(!war.fighters[3].alive);
    assert!(war.fighters[0].alive);
}

#[test]
fn the_cat_bomb_walks_to_the_enemy_and_is_only_one() {
    let mut war = flat();
    war.fighters[3].x = 140.0;
    run(&mut war, 2, Input { weapon: Some(Weapon::Cat), ..none() });
    war.step(Input { fire: true, ..none() });
    until_next_turn(&mut war);
    assert!(war.fighters[3].hp < 50, "{}", war.fighters[3].hp);
    assert_eq!(war.fighters[0].hp, MAX_HP);
    war.active = 1;
    war.phase = Phase::Turn { until: war.now + war.rules.turn_ms() };
    war.step(Input { weapon: Some(Weapon::Cat), ..none() });
    assert_ne!(war.weapon, Weapon::Cat, "só um por time");
}

pub(super) fn throw(war: &mut War, weapon: Weapon, hold: usize) {
    run(war, 2, Input { weapon: Some(weapon), ..none() });
    run(war, hold, Input { fire: true, ..none() });
    war.step(none());
}

#[test]
fn the_bird_dives_when_told() {
    let mut war = flat();
    war.fighters[0].aim = 50.0;
    war.fighters[3].x = 620.0;
    throw(&mut war, Weapon::Bird, 40);
    assert_eq!(war.shells.len(), 1);
    run(&mut war, 25, none());
    let x = war.shells[0].x;
    war.step(Input { fire: true, ..none() });
    assert!(war.shells[0].dive);
    while !war.shells.is_empty() {
        war.step(none());
    }
    let boom = war.effects.iter().find(|e| matches!(e.fx, Fx::Boom { .. })).unwrap();
    assert!((boom.x - x).abs() < 8.0, "caiu reto: {} {x}", boom.x);
    assert_eq!(war.ammo[0][Weapon::Bird.slot()], AMMO[Weapon::Bird.slot()] - 1);
}

#[test]
fn the_triple_bomb_blows_up_four_times() {
    let mut war = flat();
    war.fighters.iter_mut().skip(1).for_each(|f| f.x = 620.0);
    throw(&mut war, Weapon::Triple, 40);
    let mut booms = 0;
    while war.phase == Phase::Flying {
        war.step(none());
        booms += war.effects.iter().filter(|e| e.at == war.now && matches!(e.fx, Fx::Boom { .. })).count();
    }
    assert_eq!(booms, 4);
}

#[test]
fn dynamite_gives_time_to_run() {
    let mut war = flat();
    war.fighters[3].x = 66.0;
    war.fighters[1].x = 400.0;
    throw(&mut war, Weapon::Dynamite, 1);
    run(&mut war, 200, Input { right: true, ..none() });
    while !war.shells.is_empty() {
        war.step(none());
    }
    assert_eq!(war.fighters[0].hp, MAX_HP);
    assert!(war.fighters[3].hp < 60);
}

#[test]
fn crates_land_heal_arm_and_explode() {
    let mut war = flat();
    war.fighters[0].hp = 90;
    war.fighters[1].hp = 20;
    for (i, loot) in [(0, Loot::Health), (1, Loot::Health), (2, Loot::Weapon(Weapon::Cat))] {
        war.crates.push(Crate { x: war.fighters[i].x, y: 150.0, loot, grounded: false });
    }
    war.crates.push(Crate { x: 500.0, y: 150.0, loot: Loot::Health, grounded: false });
    run(&mut war, 100, none());
    assert_eq!((war.fighters[0].hp, war.fighters[1].hp), (MAX_HP, 50));
    assert_eq!(war.ammo[0][Weapon::Cat.slot()], 2);
    assert_eq!(war.crates.len(), 1);
    assert!(war.crates[0].grounded && war.crates[0].y == 200.0);
    // terra some embaixo: a caixa desce; explosão perto: vai junto
    war.explode(520.0, 200.0, 18.0, 10.0);
    assert!(war.crates.is_empty());
    assert_eq!(war.effects.iter().filter(|e| matches!(e.fx, Fx::Boom { .. })).count(), 2);
    war.world.land = Land::empty(W, H);
    war.crates.push(Crate { x: 300.0, y: 300.0, loot: Loot::Health, grounded: false });
    run(&mut war, 100, none());
    assert!(war.crates.is_empty(), "afundou");
}

#[test]
fn crates_do_show_up() {
    let mut war = flat();
    let mut seen = 0;
    for _ in 0..14 {
        war.step(Input { skip: true, ..none() });
        until_next_turn(&mut war);
        seen = seen.max(war.crates.len());
    }
    assert!((1..=MAX_CRATES).contains(&seen));
}

#[test]
fn giving_up_loses() {
    let mut war = flat();
    war.forfeit(1);
    assert!(matches!(war.phase, Phase::Over { winner: Some(0), .. }));
}

#[test]
fn falling_far_hurts_and_leaving_the_map_kills() {
    let mut war = flat();
    war.fighters[1].y = 40.0;
    war.fighters[1].grounded = false;
    war.fighters[2].x = W as f32 + 30.0;
    war.fighters[2].grounded = false;
    run(&mut war, 120, none());
    assert!(war.fighters[1].grounded && war.fighters[1].hp < MAX_HP);
    assert!(!war.fighters[2].alive);
}

#[test]
fn killing_a_team_ends_the_war() {
    let mut war = flat();
    for i in 3..6 {
        war.fighters[i].hp = 0;
    }
    war.step(Input { skip: true, ..none() });
    for _ in 0..1000 {
        war.step(none());
    }
    assert!(matches!(war.phase, Phase::Over { winner: Some(0), .. }));
    assert_eq!(war.finished(), Some(Some(0)));
}

/// Computador contra computador: sempre acaba, com os dois lados ganhando às vezes.
#[test]
fn bots_always_finish_the_war() {
    let mut wins = [0; 3];
    for seed in 0..MAPS.len() as u64 {
        let mut war = War::new(MAPS[seed as usize], seed);
        let mut bot = Bot::new(Level::Normal, seed);
        let mut steps = 0;
        while !matches!(war.phase, Phase::Over { .. }) {
            let input = bot.input(&war);
            war.step(input);
            steps += 1;
            assert!(steps < 200_000, "semente {seed} não acaba");
        }
        assert!(war.turn < 60, "{} turnos", war.turn);
        let Phase::Over { winner, .. } = war.phase else { unreachable!() };
        wins[winner.unwrap_or(2)] += 1;
    }
    eprintln!("vitórias: {wins:?}");
}

#[test]
fn every_set_of_rules_makes_a_whole_war() {
    for (seed, picks) in [[0, 2, 0, 2, 2], [3, 0, 1, 0, 1], [1, 1, 3, 1, 0], [3, 2, 0, 2, 2], [4, 2, 0, 2, 2]].into_iter().enumerate() {
        let rules = Rules::from_picks(picks);
        let mut war = War::with_rules(MAPS[seed * 2], seed as u64, rules);
        assert_eq!(war.fighters.len(), rules.team() * 2);
        assert!(war.fighters.iter().all(|f| f.hp == rules.hp()));
        let mut bot = Bot::new(Level::Normal, seed as u64);
        for _ in 0..250_000 {
            let input = bot.input(&war);
            war.step(input);
            let known = |w: Weapon| w.slot() >= WEAPONS.len() || rules.allows(w);
            assert!(war.shells.iter().all(|s| known(s.weapon)));
            assert!(war.crates.iter().all(|c| !matches!(c.loot, Loot::Weapon(w) if !known(w))));
        }
        assert!(matches!(war.phase, Phase::Over { .. }), "{picks:?} não acaba");
        assert!(war.score(0) <= 500 + 3 * crate::war::MAX_TEAM as u32 * 150 + 400);
    }
}

/// Usa uma ferramenta (as que não acabam com a vez).
pub(super) fn tool(war: &mut War, weapon: Weapon, aim: f32) {
    war.fighters[war.active].aim = aim;
    run(war, 2, Input { weapon: Some(weapon), ..none() });
    assert_eq!(war.weapon, weapon);
    war.step(Input { fire: true, ..none() });
    war.step(none());
    assert!(matches!(war.phase, Phase::Turn { .. }), "a vez continua");
}

#[test]
fn a_wall_stands_stops_shots_and_keeps_the_turn() {
    let mut war = flat();
    run(&mut war, 2, Input { weapon: Some(Weapon::Wall), ..none() });
    // longe demais, dentro da terra e em cima de alguém não dá
    assert!(!war.can_build(400.0, 180.0) && !war.can_build(90.0, 230.0) && !war.can_build(60.0, 192.0));
    war.step(Input { fire: true, target: Some((80.0, 186.0)), ..none() });
    war.step(none());
    assert!(matches!(war.phase, Phase::Turn { .. }) && war.ammo[0][Weapon::Wall.slot()] == 1);
    assert!(war.world.land.at(80, 180) && war.world.land.at(80, 199) && !war.world.land.at(90, 190));
    run(&mut war, 200, Input { right: true, ..none() });
    assert!(war.fighters[0].x < 80.0, "não atravessa");
    // a explosão derruba
    war.explode(80.0, 186.0, 24.0, 10.0);
    assert!(!war.world.land.at(80, 186));
}

#[test]
fn the_drill_digs_a_tunnel_wide_enough_to_walk_back() {
    let mut war = flat();
    tool(&mut war, Weapon::Drill, -30.0);
    run(&mut war, 100, none());
    assert!(war.drill.is_none());
    let deep = war.fighters[0].y;
    assert!(deep > 215.0 && war.fighters[0].x > 90.0, "{deep}");
    // Espaço para no meio
    let mut war = flat();
    tool(&mut war, Weapon::Drill, -30.0);
    run(&mut war, 20, none());
    war.step(Input { fire: true, ..none() });
    assert!(war.drill.is_none() && war.fighters[0].x < 90.0);
}

#[test]
fn the_fan_sets_the_wind_for_three_turns() {
    let mut war = flat();
    war.fighters[0].dir = -1.0;
    run(&mut war, 2, Input { weapon: Some(Weapon::Fan), ..none() });
    run(&mut war, 200, Input { fire: true, ..none() });
    assert!(matches!(war.phase, Phase::Turn { .. }) && war.wind == -1.0, "{}", war.wind);
    for _ in 0..2 {
        war.step(Input { skip: true, ..none() });
        until_next_turn(&mut war);
        assert_eq!(war.wind, -1.0);
    }
    war.step(Input { skip: true, ..none() });
    until_next_turn(&mut war);
    assert_ne!(war.wind, -1.0);
    assert!(!War::new(Map::Moon, 1).has(0, Weapon::Fan), "na lua não venta");
}

/// Campo liso com estas opções na regra maluca.
fn twisted(n: u64) -> War {
    let mut war = flat();
    war.rules = Rules::from_picks([2, 1, 1, 1, 1, n]);
    war
}

/// De uma torre, com e sem guarda-chuva: devagar, sem se machucar, e para onde o vento vai.
#[test]
fn the_umbrella_falls_slowly_and_follows_the_wind() {
    let drop = |open: bool, wind: f32| {
        let mut war = flat();
        (war.wind, war.fighters[0].x) = (wind, 300.0);
        for f in war.fighters.iter_mut().skip(1) {
            f.x += if f.x > 200.0 { 100.0 } else { 0.0 };
        }
        // (aberto no chão, vale a vez toda)
        if open {
            run(&mut war, 2, none());
            run(&mut war, 1, Input { weapon: Some(Weapon::Umbrella), ..none() });
            run(&mut war, 1, Input { fire: true, ..none() });
            assert!(war.glide && matches!(war.phase, Phase::Turn { .. }));
        }
        let f = &mut war.fighters[0];
        (f.y, f.vy, f.grounded) = (60.0, 0.0, false);
        let mut n = 0;
        while !war.fighters[0].grounded && n < 600 {
            war.step(none());
            n += 1;
        }
        (n, war.fighters[0].x, war.fighters[0].hp, war.ammo[0][Weapon::Umbrella.slot()])
    };
    let (fast, _, hurt, _) = drop(false, 0.0);
    let (slow, x, hp, left) = drop(true, 0.0);
    assert!(slow > 3 * fast && hurt < MAX_HP && hp == MAX_HP && left == 1, "{fast} {slow} {hurt}");
    assert_eq!(x, 300.0);
    let ((_, right, hp, _), (_, west, ..)) = (drop(true, 1.0), drop(true, -1.0));
    assert!(right > 420.0 && west < 180.0 && hp == MAX_HP, "{west} {right}");
    // na vez do outro ele já fechou
    let mut war = flat();
    war.glide = true;
    until_next_turn(&mut war);
    assert!(!war.glide);
}

/// Reverter tapa o buraco igual ao que era, não enterra quem usa, e quem fica embaixo sai pulando.
#[test]
fn undo_brings_the_ground_back_and_can_bury_the_neighbour() {
    let mut war = flat();
    war.origin = Arc::new(war.world.land.clone());
    let whole = war.world.land.clone();
    war.dig(150.0, 205.0, 20.0);
    (war.fighters[0].x, war.fighters[1].x, war.fighters[1].y) = (90.0, 150.0, 225.0);
    run(&mut war, 2, none());
    run(&mut war, 1, Input { weapon: Some(Weapon::Undo), ..none() });
    assert!(!war.can_undo(400.0, 205.0), "longe demais");
    assert!(!war.can_undo(60.0, 230.0), "nada mudou ali");
    assert!(war.can_undo(150.0, 207.0) && war.undoes((150.0, 207.0), 150, 203));
    run(&mut war, 1, Input { fire: true, target: Some((150.0, 207.0)), ..none() });
    assert!(war.world.land == whole && matches!(war.phase, Phase::Turn { .. }));
    assert_eq!(war.ammo[0][Weapon::Undo.slot()], 0);
    // no próprio pé, não
    war.ammo[0][Weapon::Undo.slot()] = 1;
    war.dig(90.0, 200.0, 16.0);
    war.fighters[0].y = 216.0;
    assert!(!war.can_undo(90.0, 204.0));
    // o enterrado sai pulando
    assert!(war.world.blocked(war.fighters[1].x, war.fighters[1].y));
    war.active = 1;
    war.phase = Phase::Turn { until: war.now + 60_000 };
    for _ in 0..8 {
        run(&mut war, 60, none());
        run(&mut war, 2, Input { hop: true, ..none() });
    }
    run(&mut war, 90, none());
    assert_eq!(war.fighters[1].y, 200.0);
    assert!(war.fighters[1].alive && war.fighters[1].hp == MAX_HP);
}

#[test]
fn the_vampire_heals_with_what_it_takes() {
    let mut war = twisted(1);
    war.fighters[0].hp = 40;
    war.hurt(3, 50);
    assert_eq!((war.fighters[0].hp, war.fighters[3].hp), (80, 50));
    // nem de amigo, nem mais do que tem, nem passa do cheio
    war.hurt(1, 50);
    assert_eq!(war.fighters[0].hp, 80);
    war.hurt(3, 999);
    assert_eq!(war.fighters[0].hp, MAX_HP);
    let mut plain = flat();
    plain.fighters[0].hp = 40;
    plain.hurt(3, 50);
    assert_eq!(plain.fighters[0].hp, 40);
}

#[test]
fn without_the_king_the_team_is_out() {
    let mut war = twisted(2);
    assert_eq!((war.king(0), war.king(1), flat().king(1)), (Some(0), Some(3), None));
    // um plebeu: segue o jogo
    war.fighters[4].hp = 0;
    war.settle();
    until_next_turn(&mut war);
    assert!(matches!(war.phase, Phase::Turn { .. }));
    war.fighters[3].hp = 0;
    run(&mut war, 4000, none());
    assert!(matches!(war.phase, Phase::Over { winner: Some(0), .. }), "{:?}", war.phase);
    assert_eq!(war.alive(1), 1);
}

#[test]
fn light_and_gale_change_the_air() {
    let light = War::with_rules(Map::Isles, 7, Rules::from_picks([2, 1, 1, 1, 1, 3]));
    assert!((light.world.lift() - 0.55).abs() < 0.01 && War::new(Map::Isles, 7).world.lift() == 1.0);
    // na lua passa a ventar, e o ventilador serve
    let mut gale = War::with_rules(Map::Moon, 7, Rules::from_picks([2, 1, 1, 1, 1, 4]));
    gale.turn = 3;
    assert!(gale.has(0, Weapon::Fan) && !War::new(Map::Moon, 7).world.windy());
    let far = |n: u64| {
        let mut war = twisted(n);
        war.wind = 1.0;
        run(&mut war, 2, Input { hop: true, ..none() });
        run(&mut war, 90, none());
        war.fighters[0].x
    };
    assert!(far(4) > far(0) + 15.0, "{} {}", far(4), far(0));
}

/// Toda regra maluca, em todo mapa: a guerra anda e acaba.
#[test]
fn wars_with_crazy_rules_end() {
    std::thread::scope(|s| {
        for n in 1..5u64 {
            s.spawn(move || {
                for k in 0..2 {
                    let map = MAPS[(n as usize * 2 + k * 5) % MAPS.len()];
                    let mut war = War::with_rules(map, n + 40, Rules::from_picks([1, 0, 0, 0, 1, n]));
                    let mut bot = Bot::new(Level::Normal, n);
                    while war.finished().is_none() {
                        let input = bot.input(&war);
                        war.step(input);
                        assert!(war.now < 1_200_000, "{map:?} {n}: não acaba");
                    }
                }
            });
        }
    });
}

/// Na sua tela, de quatro em quatro vezes uma janela trava, avisa e fecha.
#[test]
fn a_stuck_window_closes_at_the_end_of_the_turn() {
    let list = [[100, 100, 260, 120], [420, 90, 240, 150], [700, 140, 200, 120]];
    let mut war = War::on_desk(Map::Desktop, &list, 5, Rules::default());
    assert_eq!(war.world.land.panes, list);
    let mut closed = 0;
    while war.turn < 13 && !matches!(war.phase, Phase::Over { .. }) {
        let (turn, panes, stuck) = (war.turn, war.world.land.panes.clone(), war.stuck_pane());
        assert_eq!(stuck.is_some(), turn % 4 == 0 && panes.len() > 1);
        assert_eq!(war.warning().is_some(), stuck.is_some());
        war.settle();
        until_next_turn(&mut war);
        if let Some(i) = stuck {
            closed += 1;
            assert!(!war.world.land.panes.contains(&panes[i]) && war.world.land.panes.len() + 1 == panes.len());
        } else {
            assert_eq!(war.world.land.panes, panes);
        }
    }
    assert_eq!(closed, 2, "a última nunca fecha");
    // Reverter traz de volta
    assert!(war.origin.at(110, 102));
}

#[test]
fn the_rope_holds_swings_and_lets_go() {
    let mut war = flat();
    // um teto, e um buraco no chão para atravessar
    war.world.land.rect(0, 100, W, 10, 1);
    for x in 75..190 {
        for y in 150..H {
            war.world.land.set(x, y, 0);
        }
    }
    for f in &mut war.fighters[1..] {
        f.x = 600.0;
    }
    let left = war.ammo[0][Weapon::Rope.slot()];
    tool(&mut war, Weapon::Rope, 60.0);
    let rope = war.rope.expect("prendeu");
    assert!((100.0..112.0).contains(&rope.y));
    assert_eq!(war.ammo[0][Weapon::Rope.slot()], left - 1);
    run(&mut war, 40, Input { up: true, right: true, ..none() });
    for _ in 0..400 {
        let (x, y) = war.acting().center();
        let r = war.rope.unwrap();
        assert!((x - r.x).hypot(y - r.y) < r.len + 4.0, "a corda não estica");
        assert!(war.acting().alive && war.acting().vx.is_finite());
        war.step(Input { right: war.acting().vx >= 0.0, left: war.acting().vx < 0.0, ..none() });
    }
    assert!(!war.acting().grounded);
    // solta e prende de novo no ar, sem gastar outra
    war.step(Input { fire: true, ..none() });
    assert!(war.rope.is_none());
    war.step(none());
    war.step(Input { fire: true, ..none() });
    assert!(war.rope.is_some());
    assert_eq!(war.ammo[0][Weapon::Rope.slot()], left - 1);
    // o teto some: cai (com quina ou sem)
    war.world.land.rect(0, 100, W, 10, 0);
    for y in 100..110 {
        for x in 0..W {
            war.world.land.set(x, y, 0);
        }
    }
    war.step(none());
    assert!(war.rope.is_none());
}

/// Cada situação vira a notícia certa.
#[test]
fn the_news_tell_what_happened() {
    let told = |go: &dyn Fn(&mut War)| {
        let mut war = flat();
        war.rename(0, &["Ana".into(), " ".into()]);
        go(&mut war);
        until_next_turn(&mut war);
        (war.news.map(|n| (n.talk, n.foe)), war)
    };
    let blast = |x: f32, dmg: f32| move |war: &mut War| {
        war.tally.fired = true;
        war.explode(x, 195.0, 20.0, dmg);
        war.phase = Phase::Flying;
    };
    let (own, war) = told(&blast(60.0, 30.0));
    assert_eq!(own, Some((Talk::OwnFoot, 0)));
    let news = war.news.unwrap();
    assert!(news.feed(&war).contains("Ana") && !news.feed(&war).contains('{'));
    assert_eq!(news.speech(&war).map(|s| s.0), Some(0));
    assert_eq!(war.fighters[1].name, "Pipoca", "nome vazio não vale");
    assert_eq!(told(&blast(150.0, 30.0)).0, Some((Talk::Friend, 1)));
    assert_eq!(told(&blast(330.0, 80.0)).0, Some((Talk::Ouch, 3)));
    assert_eq!(told(&blast(330.0, 300.0)).0, Some((Talk::Kill, 3)));
    assert_eq!(told(&blast(60.0, 300.0)).0, Some((Talk::OwnGoal, 0)));
    assert_eq!(told(&blast(20.0, 1.0)).0.map(|n| n.0), Some(Talk::Miss));
    assert_eq!(told(&|w| w.step(Input { skip: true, ..none() })).0, None, "passou a vez: sem notícia");
    let swim = told(&|w| {
        (w.fighters[3].x, w.fighters[3].grounded) = (-60.0, false);
        run(w, 2, none());
        w.step(Input { skip: true, ..none() });
    });
    assert_eq!(swim.0, Some((Talk::Swim, 3)));
    // quem a maré levou não entra na conta de ninguém
    let tide = told(&|w| {
        w.world.sea = 190.0;
        w.fighters[0].y = 180.0;
        w.world.land.rect(50, 180, 20, 20, 1);
        run(w, 3, none());
        w.step(Input { skip: true, ..none() });
    });
    assert_eq!(tide.0, None);
}

/// A granada explode no tempo escolhido, e a escolha volta ao normal na outra vez.
#[test]
fn the_grenade_fuse_is_chosen() {
    for fuse in FUSES {
        let mut war = flat();
        war.step(Input { weapon: Some(Weapon::Grenade), fuse, ..none() });
        assert_eq!(war.fuse, fuse);
        run(&mut war, 20, Input { fire: true, ..none() });
        war.step(none());
        let (at, mut steps) = (fuse as u64 * 1000, 0);
        assert_eq!(war.shells[0].fuse, at);
        while !war.shells.is_empty() {
            war.step(none());
            steps += 1;
        }
        assert!((steps * STEP_MS).abs_diff(at) <= 2 * STEP_MS, "{fuse}: {steps}");
        until_next_turn(&mut war);
        assert_eq!(war.fuse, 3);
    }
    let mut war = flat();
    war.step(Input { fuse: 9, ..none() });
    assert_eq!(war.fuse, 3);
}

/// Dois tiros retos, sem vento; entre um e outro não dá para trocar de arma.
#[test]
fn the_shotgun_shoots_twice() {
    let mut war = flat();
    war.wind = 1.0;
    war.fighters[0].aim = 0.0;
    let foe = (1..war.fighters.len()).min_by(|a, b| war.fighters[*a].x.total_cmp(&war.fighters[*b].x)).unwrap();
    let had = war.ammo[0][Weapon::Shotgun.slot()];
    let shoot = |war: &mut War| {
        war.step(Input { weapon: Some(Weapon::Shotgun), ..none() });
        war.step(Input { fire: true, ..none() });
        war.step(none());
    };
    shoot(&mut war);
    assert_eq!(war.fighters[foe].hp, MAX_HP - 25);
    assert!(war.half_done() && matches!(war.phase, Phase::Turn { .. }));
    assert_eq!(war.ammo[0][Weapon::Shotgun.slot()], had - 1);
    war.step(Input { weapon: Some(Weapon::Bazooka), ..none() });
    assert_eq!(war.weapon, Weapon::Shotgun);
    run(&mut war, 120, none());
    shoot(&mut war);
    assert_eq!(war.fighters[foe].hp, MAX_HP - 50);
    assert!(!war.half_done() && !matches!(war.phase, Phase::Turn { .. }));
    assert_eq!(war.ammo[0][Weapon::Shotgun.slot()], had - 1);

    // a terra protege
    let mut war = flat();
    war.fighters[0].aim = 0.0;
    war.world.land.rect(100, 150, 8, 50, 1);
    shoot(&mut war);
    assert!(war.fighters.iter().all(|f| f.hp == MAX_HP));
    assert!(!war.world.land.at(101, 192));
}

/// O que faz estrago fácil só na segunda rodada.
#[test]
fn the_sure_shots_wait_for_the_second_round() {
    let mut war = flat();
    for turn in 1..=3 {
        war.turn = turn;
        for w in [Weapon::Cat, Weapon::Strike, Weapon::Triple, Weapon::Dynamite, Weapon::Teleport, Weapon::Mole] {
            assert_eq!(war.has(0, w), turn > 2, "{turn} {w:?}");
        }
        assert!(war.has(0, Weapon::Bazooka) && war.has(0, Weapon::Shotgun));
    }
}

#[test]
fn some_weapons_only_come_in_crates_and_they_come_more_often() {
    let mut war = War::new(Map::Isles, 5);
    let only = [Weapon::Cat, Weapon::Strike, Weapon::Statue, Weapon::Undo, Weapon::Stink, Weapon::Pigeon, Weapon::Cooker];
    assert!(WEAPONS.iter().all(|w| w.crate_only() == only.contains(w) && (war.ammo[0][w.slot()] == 0) == only.contains(w)));
    let mut seen = [0; WEAPONS.len()];
    for _ in 0..4000 {
        war.crates.clear();
        war.drop_crate();
        if let Some(Loot::Weapon(w)) = war.crates.first().map(|c| c.loot) {
            seen[w.slot()] += 1;
        }
    }
    let n = |w: Weapon| seen[w.slot()];
    assert!(WEAPONS.iter().all(|w| (n(*w) > 0) == (AMMO[w.slot()] != ENDLESS)), "{seen:?}");
    assert!(n(Weapon::Cat) > 3 * n(Weapon::Rope) && n(Weapon::Strike) > 3 * n(Weapon::Rope) && n(Weapon::Statue) * 3 < n(Weapon::Cat), "{seen:?}");
}

/// Pendurado na corda dá para largar a dinamite, e a corda continua presa.
#[test]
fn grenades_drop_from_the_rope() {
    let mut war = flat();
    war.world.land.rect(0, 100, W, 10, 1);
    war.fighters[0].aim = 80.0;
    war.step(Input { weapon: Some(Weapon::Rope), ..none() });
    war.step(Input { fire: true, ..none() });
    run(&mut war, 40, Input { up: true, ..none() });
    assert!(war.rope.is_some() && !war.fighters[0].grounded);
    war.step(Input { weapon: Some(Weapon::Dynamite), ..none() });
    assert!(war.rope.is_some());
    war.step(Input { fire: true, ..none() });
    assert_eq!(war.shells.len(), 1);
    assert!(war.rope.is_some());
    // Espaço de novo solta a corda
    run(&mut war, 5, none());
    war.step(Input { fire: true, ..none() });
    assert!(war.rope.is_none());
    // e outra arma não: trocar solta
    let mut war = flat();
    war.world.land.rect(0, 100, W, 10, 1);
    war.fighters[0].aim = 80.0;
    war.step(Input { weapon: Some(Weapon::Rope), ..none() });
    war.step(Input { fire: true, ..none() });
    run(&mut war, 40, Input { up: true, ..none() });
    war.step(Input { weapon: Some(Weapon::Bazooka), ..none() });
    assert!(war.rope.is_none());
}

/// O aviso diz exatamente até onde a água chega, e ela sobe cada vez mais.
#[test]
fn the_tide_warns_first_and_speeds_up() {
    let mut war = flat();
    war.rules.set(0, 3);
    let start = war.rules.tide_turn(war.map);
    war.turn = 1;
    assert_eq!(war.tide_mark(), None);
    let round = 2 * war.alive(war.acting().team) as u32;
    war.turn = start - 1;
    let line = war.tide_mark().unwrap();
    let (mut last, mut sea) = (0.0, war.sea_goal);
    for n in 0..round {
        war.turn += 1;
        war.raise_tide();
        let up = sea - war.sea_goal;
        assert!(up > last || up == 14.0, "{n}: {up}");
        assert!(n > 0 || up == 5.0);
        (last, sea) = (up, war.sea_goal);
    }
    assert_eq!(war.sea_goal, line);
    // sobe aos poucos, sem pular
    let before = war.world.sea;
    war.move_tide();
    assert!(before - war.world.sea < 0.5);
    for _ in 0..1000 {
        war.move_tide();
    }
    assert_eq!(war.world.sea, line);
}

/// Shift mira devagar, e o jogo lembra o último tiro.
#[test]
fn fine_aim_and_the_last_shot_mark() {
    let tilt = |fine| {
        let mut war = flat();
        war.fighters[0].aim = 0.0;
        run(&mut war, 20, Input { up: true, fine, ..none() });
        war.fighters[0].aim
    };
    assert!(tilt(true) > 0.5 && tilt(true) < tilt(false) / 5.0);
    let mut war = flat();
    war.fighters[0].aim = 33.0;
    war.step(none());
    run(&mut war, 30, Input { fire: true, ..none() });
    war.step(none());
    let mark = war.fighters[0].mark.unwrap();
    assert_eq!((mark.aim, mark.dir), (33.0, 1.0));
    assert!(mark.power > 0.1 && mark.power < 1.0);
    until_next_turn(&mut war);
    assert_eq!(war.fighters[0].mark, Some(mark));
    assert!(war.fighters[1..].iter().all(|f| f.mark.is_none()));
}

/// Medido com a física do jogo, e não com a conta do gerador: ninguém nasce preso, em mapa nenhum.
#[test]
fn nobody_starts_trapped() {
    let roam = |map: Map, seed: u64| {
        let mut war = War::new(map, seed);
        war.props.clear();
        run(&mut war, 80, none());
        let starts: Vec<(f32, f32)> = war.fighters.iter().map(|f| (f.x.round(), f.y)).collect();
        war.active = 0;
        let mut hop = |x: f32, y: f32, vx: f32, vy: f32| {
            let f = &mut war.fighters[0];
            (f.x, f.y, f.vx, f.vy, f.grounded, f.alive, f.hp) = (x, y, vx, vy, false, true, MAX_HP);
            for _ in 0..500 {
                war.move_fighter(0);
                if war.fighters[0].grounded || !war.fighters[0].alive {
                    break;
                }
            }
            let f = &war.fighters[0];
            (f.alive && f.hp == MAX_HP).then_some((f.x.round() as i32, f.y.round() as i32))
        };
        for start in starts {
            let mut seen = std::collections::HashSet::from([(start.0 as i32, start.1 as i32)]);
            let mut todo: Vec<(i32, i32)> = seen.iter().copied().collect();
            let mut columns = std::collections::HashSet::new();
            while let Some((x, y)) = todo.pop() {
                columns.insert(x);
                if columns.len() > 120 {
                    break;
                }
                let (xf, yf) = (x as f32, y as f32);
                for dir in [-1.0, 1.0] {
                    let walked = step_along(&war_world(map, seed), xf, yf, dir).and_then(|(x, y)| hop(x, y, 0.0, 0.0));
                    let jumps = (x % 3 == 0).then(|| [hop(xf, yf, JUMP_VX * dir, -JUMP_VY), hop(xf, yf, moves::FLIP_VX * dir, -moves::FLIP_VY)]);
                    for to in std::iter::once(walked).chain(jumps.into_iter().flatten()).flatten() {
                        if seen.insert(to) {
                            todo.push(to);
                        }
                    }
                }
            }
            assert!(columns.len() > 120, "{map:?} semente {seed}: preso em {start:?}, anda só {} px", columns.len());
        }
    };
    std::thread::scope(|s| MAPS.iter().for_each(|&map| drop(s.spawn(move || (0..24).for_each(|seed| roam(map, seed * 7 + 1))))));
}

/// Os dois times começam na mesma altura, em média.
#[test]
fn nobody_is_born_on_top_of_another() {
    std::thread::scope(|all| {
        for part in 0..4 {
            all.spawn(move || {
                for map in crate::warmap::PLACES {
                    for seed in (0..24).filter(|s| s % 4 == part) {
                        let land = crate::warmap::generate(map, seed);
                        for size in 0..crate::war::MAX_TEAM as u64 {
                            let war = War::on_land(map, land.clone(), seed, Rules::from_picks([size, 1, 1, 1, 1, 0]));
                            for (i, a) in war.fighters.iter().enumerate() {
                                for b in &war.fighters[i + 1..] {
                                    let far = (a.x - b.x).hypot(a.y - b.y);
                                    assert!(far >= 12.0, "{map:?} semente {seed}, {} por time: {} e {} a {far} px", war.fighters.len() / 2, a.name, b.name);
                                }
                            }
                        }
                    }
                }
            });
        }
    });
}

#[test]
fn teams_start_level() {
    for map in MAPS {
        for seed in 0..10 {
            let war = War::new(map, seed);
            let mean = |t: usize| war.fighters.iter().filter(|f| f.team == t).map(|f| f.y).sum::<f32>() / 3.0;
            assert!((mean(0) - mean(1)).abs() < 30.0, "{map:?} semente {seed}: {} e {}", mean(0), mean(1));
        }
    }
}

/// Passa a vez até o turno `turn` acabar e devolve as armas que o mapa soltou.
fn skip_through(war: &mut War, turn: u32) -> Vec<Weapon> {
    let mut seen = Vec::new();
    for i in 0..40_000 {
        if war.turn > turn || matches!(war.phase, Phase::Over { .. }) {
            break;
        }
        war.step(Input { skip: i % 2 == 0, ..none() });
        for s in &war.shells {
            if !seen.contains(&s.weapon) {
                seen.push(s.weapon);
            }
        }
    }
    assert!(war.turn > turn);
    seen
}

#[test]
fn the_volcano_warns_and_erupts_every_five_turns() {
    let mut war = War::new(Map::Volcano, 3);
    for turn in 1..=10 {
        assert_eq!(war.warning().is_some(), turn % 5 == 0);
        assert_eq!(skip_through(&mut war, turn).contains(&Weapon::Ember), turn % 5 == 0, "{turn}");
    }
}

#[test]
fn the_printer_leaves_sheets_to_stand_on() {
    let mut war = War::new(Map::Office, 3);
    assert!(skip_through(&mut war, 2).is_empty() && war.holes.is_empty());
    assert_eq!(skip_through(&mut war, 3), [Weapon::Paper]);
    let (x, y, r) = war.holes[0];
    assert_eq!(r, wild::SHEET);
    assert!(war.world.support(x, y.floor()) && !war.world.blocked(x, y.floor()));
    // sem impressora, sem papel
    let (px, py) = war.world.land.spot(warmap::Spot::Printer).unwrap();
    war.world.land.carve(px as f32, py as f32, 12.0);
    assert!(skip_through(&mut war, 6).is_empty());
}

#[test]
fn a_blast_high_on_the_snow_starts_an_avalanche() {
    let mut war = flat();
    war.map = Map::Snow;
    // um morro de 45 graus, com o pico em x = 300
    for x in 120..480 {
        let top = 120 + (x - 300i32).abs().min(80);
        war.world.land.rect(x, top, 1, H - top, 1);
    }
    war.world.land.rect(240, 165, 120, 17, warmap::BACK);
    for (i, f) in war.fighters.iter_mut().enumerate() {
        (f.x, f.y) = (560.0 + 12.0 * i as f32, 200.0);
    }
    war.fighters[3].x = 420.0;
    war.explode(300.0, 122.0, 15.0, 50.0);
    let snow = |w: &War| w.shells.iter().filter(|s| s.weapon == Weapon::Snow).count();
    assert_eq!(snow(&war), 5);
    // uma caverna no meio do morro não atrapalha; e é só uma avalanche por vez
    war.explode(300.0, 135.0, 15.0, 50.0);
    assert_eq!(snow(&war), 5);
    run(&mut war, 500, none());
    assert!(war.shells.is_empty());
    assert!(war.fighters[3].hp < MAX_HP, "a neve rolou até ele");
    // embaixo, nada
    war.turn += 1;
    war.explode(100.0, 240.0, 15.0, 50.0);
    assert_eq!(snow(&war), 0);
}

#[test]
fn stalactites_hang_until_the_roof_shakes() {
    let mut war = flat();
    war.world.land.rect(0, 80, W, 10, 1);
    let spike = |x: f32| Prop { thing: Thing::Spike, x, y: 102.0, vy: 0.0, fuse: None, born: 0 };
    war.props = vec![spike(war.fighters[1].x), spike(560.0)];
    run(&mut war, 100, none());
    assert_eq!(war.props.len(), 2);
    war.explode(war.fighters[1].x + 60.0, 95.0, 10.0, 5.0);
    run(&mut war, 120, none());
    assert_eq!(war.props, [spike(560.0)]);
    assert_eq!(war.fighters[1].hp, MAX_HP - 25);
    // e cai se a terra em cima sumir
    war.world.land.carve(560.0, 85.0, 9.0);
    run(&mut war, 200, none());
    assert!(war.props.is_empty());
}

#[test]
fn a_hit_rocket_takes_off_and_comes_down_hard() {
    let mut war = flat();
    war.props = vec![Prop { thing: Thing::Rocket, x: 500.0, y: 200.0, vy: 0.0, fuse: None, born: 0 }];
    run(&mut war, 60, none());
    assert_eq!(war.props.len(), 1);
    war.explode(490.0, 190.0, 10.0, 5.0);
    assert!(war.props.is_empty() && war.shells[0].weapon == Weapon::Rocket);
    let mut top = 200.0f32;
    while !war.shells.is_empty() {
        top = top.min(war.shells[0].y);
        war.step(none());
    }
    assert!(top < 60.0, "{top}");
    assert!(war.holes.iter().any(|h| h.2 == 26.0));
}

#[test]
fn cactus_pricks_and_throws_back() {
    let mut war = flat();
    war.map = Map::Desert;
    let x = war.fighters[0].x;
    war.world.land.rect(x as i32 + 20, 184, 5, 16, warmap::THORN);
    run(&mut war, 60, Input { right: true, ..none() });
    assert_eq!(war.fighters[0].hp, MAX_HP - 8);
    run(&mut war, 200, none());
    assert_eq!(war.fighters[0].hp, MAX_HP - 8, "uma espetada só");
    assert!(war.fighters[0].x < x + 10.0);
}

#[test]
fn the_boat_floats_up_with_the_tide_and_carries_people() {
    let mut war = War::new(Map::Isles, 4);
    let (x, sea) = war.world.land.spot(warmap::Spot::Boat).unwrap();
    let deck = |w: &War| (0..H + 20).find(|&y| w.world.land.mat(x + 12, y) == warmap::WOOD).unwrap();
    let was = deck(&war);
    assert_eq!(was, sea - 5);
    let f = &mut war.fighters[0];
    (f.x, f.y, f.grounded) = (x as f32 + 12.0, was as f32, true);
    war.props = vec![Prop { thing: Thing::Barrel, x: x as f32 - 12.0, y: was as f32, vy: 0.0, fuse: None, born: 0 }];
    war.sea_goal -= 30.0;
    run(&mut war, 250, none());
    assert_eq!(deck(&war), was - 30);
    assert_eq!(war.props[0].y, was as f32 - 30.0);
    assert_eq!((war.fighters[0].alive, war.fighters[0].y), (true, was as f32 - 30.0));
}

/// Pular na boca do buraco de minhoca leva para a outra, e de lá se volta; com a saída cavada, é um pulo comum.
#[test]
fn the_wormhole_links_the_cave_and_the_asteroid() {
    for seed in 0..12 {
        let mut war = War::new(Map::Moon, seed);
        let ends: Vec<_> = war.world.land.spots.iter().filter(|s| s.0 == warmap::Spot::Portal).copied().collect();
        assert_eq!(ends.len(), 2, "{seed}");
        assert!(ends[0].2 - ends[1].2 > 120, "{seed}: {ends:?}");
        war.props.clear();
        let me = war.active;
        for (from, to) in [(ends[0], ends[1]), (ends[1], ends[0])] {
            war.phase = Phase::Turn { until: war.now + 60_000 };
            let f = &mut war.fighters[me];
            (f.x, f.y, f.vx, f.vy, f.grounded) = (from.1 as f32, from.2 as f32, 0.0, 0.0, false);
            run(&mut war, 80, none());
            war.step(Input { jump: true, ..none() });
            let f = war.acting();
            assert!((f.x - to.1 as f32).abs() < 1.0 && (f.y - to.2 as f32).abs() <= 8.0, "{seed}: {:?} {to:?}", (f.x, f.y));
            run(&mut war, 60, none());
            assert_eq!(war.acting().hp, war.rules.hp());
        }
        war.dig(ends[1].1 as f32, ends[1].2 as f32 + 4.0, 24.0);
        assert!(!war.ride(), "{seed}: a saída sumiu");
    }
}

/// Pular num respiro joga bem mais alto que um pulo, sem machucar na volta; e serve de novo na outra vez.
#[test]
fn steam_throws_you_up_and_the_fall_is_free() {
    for seed in 0..12 {
        let mut war = War::new(Map::Volcano, seed);
        let springs: Vec<_> = war.world.land.spots.iter().filter(|s| s.0 == warmap::Spot::Spring).copied().collect();
        assert!(springs.len() >= 3, "{seed}: {springs:?}");
        for p in springs {
            war.props.clear();
            let me = war.active;
            war.phase = Phase::Turn { until: war.now + 60_000 };
            let f = &mut war.fighters[me];
            (f.x, f.y, f.vx, f.vy, f.hp, f.grounded) = (p.1 as f32, p.2 as f32, 0.0, 0.0, 100, false);
            (0..60).for_each(|_| war.step(Input::default()));
            assert_eq!(war.pad(war.acting()).map(|s| (s.1, s.2)), Some((p.1, p.2)), "{seed} {p:?} {:?}", (war.acting().x, war.acting().y));
            // para um dos lados, pelo menos, o caminho é livre
            let rise = [-1.0, 1.0].map(|dir| {
                let mut war = war.clone();
                war.fighters[me].dir = dir;
                let (from, mut top) = (war.acting().y, f32::MAX);
                war.step(Input { jump: true, ..Input::default() });
                for _ in 0..500 {
                    war.step(Input::default());
                    top = top.min(war.fighters[me].y);
                    if war.fighters[me].grounded || !war.fighters[me].alive {
                        break;
                    }
                }
                assert!(war.fighters[me].hp == 100 || !war.fighters[me].alive, "{seed} {p:?}: {}", war.fighters[me].hp);
                from - top
            });
            assert!(rise[0].max(rise[1]) > 100.0, "{seed} {p:?}: subiu {rise:?}");
        }
    }
}

#[test]
fn stunts_are_only_done_when_they_pay_off() {
    let play = |seed: u64| {
        let (mut war, mut bot, mut done) = (War::new(MAPS[seed as usize % MAPS.len()], seed), Bot::new(Level::Hard, seed), 0);
        while !matches!(war.phase, Phase::Over { .. }) {
            let had = bot.stunt.is_some();
            let input = bot.input(&war);
            let (i, hp) = (war.active, war.acting().hp);
            war.step(input);
            if had {
                // a manobra foi ensaiada: não machuca
                assert!(war.fighters[i].hp >= hp);
            } else if bot.stunt.is_some() {
                done += 1;
            }
        }
        done
    };
    let done: i32 = std::thread::scope(|s| {
        let games: Vec<_> = (0..16).map(|seed| s.spawn(move || play(seed))).collect();
        games.into_iter().map(|g| g.join().unwrap()).sum()
    });
    assert!(done > 0, "nunca usou uma ferramenta");
}

/// Pensar não segura a janela: cada chamada faz só um pouco do trabalho (contado, porque o relógio do CI
/// varia), mesmo com cinco por time e fartura de armas. E contado assim dá sempre a mesma partida.
#[test]
fn the_robot_thinks_a_little_at_a_time() {
    use super::breath::{Breath, MAX};
    let play = |map: Map, seed: u64| {
        let mut war = War::with_rules(map, seed, Rules::from_picks([4, 1, 1, 1, 2]));
        let mut bots = [Bot::new(Level::Hard, seed), Bot::new(Level::Normal, seed + 9)];
        let mut most = 0;
        while war.turn < 24 && !matches!(war.phase, Phase::Over { .. }) {
            let breath = Breath::new();
            let input = bots[war.acting().team].input(&war);
            most = most.max(breath.spent());
            war.step(input);
        }
        (most, war.now, war.holes)
    };
    std::thread::scope(|s| {
        for map in [Map::Park, Map::Jungle, Map::Moon, Map::Desert] {
            s.spawn(move || {
                let (most, now, holes) = play(map, 2);
                // o que não dá para parar no meio (um tiro, um ensaio de manobra) passa um pouco da conta
                assert!((MAX..MAX * 2).contains(&most), "{map:?}: {most} de trabalho numa chamada só");
                if map == Map::Desert {
                    let again = play(map, 2);
                    assert!(again.1 == now && again.2 == holes, "a mesma semente deu outra partida");
                }
            });
        }
    });
}

/// O que ele já pensou não vale mais se alguém saiu do lugar enquanto isso.
#[test]
fn the_robot_thinks_again_when_something_moves() {
    let mut war = flat();
    for f in war.fighters.iter_mut().skip(1) {
        f.x = 60.0;
    }
    let foe = war.fighters.iter().position(|f| f.team == 1).unwrap();
    war.fighters[foe].x = 330.0;
    let mut bot = Bot::new(Level::Hard, 4);
    while matches!(war.phase, Phase::Turn { .. }) {
        if war.now == 50 * STEP_MS {
            // (já sabia o tiro, e ainda não era hora de atirar)
            war.fighters[foe].x = 250.0;
        }
        let input = bot.input(&war);
        war.step(input);
    }
    until_next_turn(&mut war);
    assert!(war.fighters[foe].hp < 100 || !war.fighters[foe].alive, "atirou onde ele estava");
}

/// O difícil ganha do fácil na maioria das vezes, e pensar não trava a tela.
#[test]
#[ignore = "estatística: cargo test --release bot_levels -- --ignored --nocapture"]
fn bot_levels() {
    let (mut hard, mut slowest, mut turns) = (0, 0, 0);
    let mut used = [0; WEAPONS.len()];
    for seed in 0..30u64 {
        let mut war = War::new(MAPS[seed as usize % MAPS.len()], seed);
        let mut bots = [Bot::new(Level::Hard, seed), Bot::new(Level::Easy, seed + 99)];
        while !matches!(war.phase, Phase::Over { .. }) {
            let t = std::time::Instant::now();
            let input = bots[war.acting().team].input(&war);
            slowest = slowest.max(t.elapsed().as_micros());
            let before = war.phase;
            war.step(input);
            if before != war.phase && war.phase == Phase::Flying {
                used[war.weapon.slot()] += 1;
            }
        }
        turns += war.turn;
        hard += u32::from(matches!(war.phase, Phase::Over { winner: Some(0), .. }));
    }
    eprintln!("difícil {hard}/30, média de {} turnos, pensar no máximo {slowest} µs", turns / 30);
    eprintln!("tiros por arma: {used:?}");
    assert!(hard > 20);
}

/// Quanto cada arma rende na mão do computador, quanto dura a partida e quem ganha.
#[test]
#[ignore = "estatística: GAMES=200 cargo test --release weapon_stats -- --ignored --nocapture"]
fn weapon_stats() {
    #[derive(Default, Clone)]
    struct Tab {
        turns: Vec<u32>,
        first: u32,
        crates: usize,
        dead: u32,
        wet: u32,
        poison: i32,
        /// Por arma: usos, estrago nos outros e no próprio time.
        by: [[i32; 3]; WEAPONS.len()],
    }
    fn game(seed: u64, tab: &mut Tab) {
        let mut war = War::new(MAPS[seed as usize % MAPS.len()], seed);
        let opener = war.acting().team;
        let mut bots = [Bot::new(Level::Normal, seed), Bot::new(Level::Normal, seed + 99)];
        let mut used = None;
        while !matches!(war.phase, Phase::Over { .. }) {
            let input = bots[war.acting().team].input(&war);
            let (was, team, weapon) = (war.phase, war.acting().team, war.weapon);
            let (turn, crates) = (war.turn, war.crates.len());
            let before: Vec<_> = war.fighters.iter().map(|f| (f.hp, f.alive, f.poison)).collect();
            let laid = |war: &War| war.props.iter().filter(|p| p.born > 0).count();
            let mines = laid(&war);
            war.step(input);
            tab.crates += war.crates.len().saturating_sub(crates);
            if used.is_none() && was != war.phase && war.phase == Phase::Flying || war.barrels > 0 && used.is_none() {
                used = Some(weapon.slot());
                tab.by[weapon.slot()][0] += 1;
            }
            let boom = laid(&war) < mines;
            for (f, (hp, alive, poison)) in war.fighters.iter().zip(before) {
                let lost = hp - f.hp;
                if alive && !f.alive {
                    tab.dead += 1;
                    tab.wet += u32::from(lost > 0);
                }
                if lost <= 0 {
                } else if f.poison < poison {
                    tab.poison += lost;
                } else if let Some(w) = if boom { Some(Weapon::Mine.slot()) } else { used } {
                    let mine = if boom { false } else { f.team == team };
                    tab.by[w][if mine { 2 } else { 1 }] += lost;
                }
            }
            if war.turn != turn {
                used = None;
            }
        }
        tab.turns.push(war.turn);
        tab.first += u32::from(matches!(war.phase, Phase::Over { winner: Some(w), .. } if w == opener));
    }
    let games: u64 = std::env::var("GAMES").ok().and_then(|g| g.parse().ok()).unwrap_or(100);
    let next = std::sync::atomic::AtomicU64::new(0);
    let tabs: Vec<Tab> = std::thread::scope(|s| {
        let work = || {
            let mut tab = Tab::default();
            loop {
                let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if seed >= games {
                    return tab;
                }
                game(seed, &mut tab);
            }
        };
        let all: Vec<_> = (0..std::thread::available_parallelism().map_or(2, |n| n.get())).map(|_| s.spawn(work)).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let mut turns: Vec<u32> = tabs.iter().flat_map(|t| t.turns.clone()).collect();
    turns.sort();
    let (n, mean) = (turns.len(), turns.iter().sum::<u32>() as f32 / turns.len() as f32);
    let sum = |f: &dyn Fn(&Tab) -> u32| tabs.iter().map(f).sum::<u32>();
    eprintln!("{n} partidas: {mean:.1} vezes (de {} a {}), quem começa ganha {}", turns[n / 10], turns[n * 9 / 10], sum(&|t| t.first));
    eprintln!("caixas por partida {:.1}, na água {} de {}, veneno {}", sum(&|t| t.crates as u32) as f32 / n as f32, sum(&|t| t.wet), sum(&|t| t.dead), sum(&|t| t.poison as u32));
    for w in WEAPONS {
        let k = [0, 1, 2].map(|i| tabs.iter().map(|t| t.by[w.slot()][i]).sum::<i32>());
        if k[0] > 0 {
            eprintln!("{:<18} {:>5} usos, tira {:>5.1}, em si {:>4.1}", w.name(), k[0], k[1] as f32 / k[0] as f32, k[2] as f32 / k[0] as f32);
        }
    }
    assert!((16.0..32.0).contains(&mean), "a partida ficou curta ou comprida demais");
}

/// Quanto o computador segura a janela: a pior chamada de `input` em cada mapa.
#[test]
#[ignore = "relógio: CARGO_PROFILE_TEST_OPT_LEVEL=s cargo test bot_pace -- --ignored --nocapture"]
fn bot_pace() {
    // a mesma partida três vezes, ficando com o menor tempo de cada chamada: tira o que é do sistema
    let play = |map: Map| {
        let (mut war, mut bots) = (War::new(map, 1), [Bot::new(Level::Normal, 1), Bot::new(Level::Normal, 10)]);
        // de cada chamada: em que vez foi e quanto levou (µs)
        let (mut calls, mut waits) = (Vec::new(), Vec::new());
        while !matches!(war.phase, Phase::Over { .. }) {
            let t = std::time::Instant::now();
            let input = bots[war.acting().team].input(&war);
            calls.push((war.turn, t.elapsed().as_micros()));
            let was = war.phase;
            war.step(input);
            if matches!(was, Phase::Turn { .. }) && war.phase == Phase::Flying {
                waits.push(war.now - war.turn_at);
            }
        }
        (calls, waits)
    };
    for map in [Map::Park, Map::Jungle, Map::Moon, Map::Isles, Map::Volcano, Map::Cheese] {
        let (mut calls, mut waits) = play(map);
        for _ in 0..2 {
            calls.iter_mut().zip(play(map).0).for_each(|(a, b)| a.1 = a.1.min(b.1));
        }
        waits.sort();
        let turns = calls.last().map_or(0, |c| c.0);
        let slow = |us: u128| (1..=turns).filter(|t| calls.iter().any(|c| c.0 == *t && c.1 > us)).count();
        let top = calls.iter().map(|c| c.1).max().unwrap_or(0) as f32 / 1000.0;
        let wait = waits.get(waits.len() / 2).unwrap_or(&0);
        eprintln!("{:<8} pior {top:>5.1} ms; vezes com chamada de mais de 33 ms: {}, de 8 ms: {}, de {turns}; tiro aos {wait} ms (mediana)", map.name(), slow(33_000), slow(8_000));
    }
}
