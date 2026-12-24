//! A Guerra de Clawds pela rede. Quem convidou roda o jogo e manda como tudo está, umas 60 vezes
//! por segundo; quem aceitou manda as teclas e onde o mouse está. Nada disso tem confirmação: o
//! próximo pacote já corrige. A terra não vai inteira: os dois geram a mesma e só os buracos
//! viajam, até o outro lado dizer que já tem.
//!
//! Posições vão em décimos de pixel do sprite. Tudo o que chega é conferido: número absurdo vira
//! um válido, pacote torto é ignorado.

use serde_json::{json, Value};

use crate::war::boss::{Act, MAX_MARKS};
use crate::war::{Bend, Boost, Boss, Crate, Effect, Fighter, Fx, Gulp, Input, Loot, Mark, News, Phase, Prop, Rope, Shell, Talk, Thing, War, Weapon, BOOSTS, JET_FUEL, BENDS, MAX_PROPS, SHIELD, WEAPONS};

/// Quantos buracos e efeitos cabem num pacote.
const HOLES: usize = 12;
const EFFECTS: usize = 14;
const SHELLS: usize = 8;
/// Minas, barris, estalactites, o foguete e o ídolo, na ordem dos números.
const PROPS: usize = MAX_PROPS;
const THINGS: [Thing; 5] = [Thing::Barrel, Thing::Mine, Thing::Spike, Thing::Rocket, Thing::Idol];
/// Relógio do jogo maior que isso é bobagem.
const MAX_TIME: u64 = 1 << 40;

/// O que quem aceitou manda.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Order {
    pub input: Input,
    /// Quantos buracos ele já abriu na terra dele.
    pub holes: usize,
    /// De qual partida (`War::id`).
    pub game: u32,
}

fn t(x: f32) -> i64 {
    (x * 10.0).round() as i64
}

/// Lê uma lista de números curta.
struct Nums<'a>(&'a [Value]);

impl Nums<'_> {
    fn f(&self, i: usize, min: f32, max: f32) -> Option<f32> {
        Some((self.0.get(i)?.as_f64()? as f32).clamp(min, max))
    }

    /// Em décimos.
    fn tenth(&self, i: usize, min: f32, max: f32) -> Option<f32> {
        Some((self.0.get(i)?.as_f64()? as f32 / 10.0).clamp(min, max))
    }

    fn u(&self, i: usize, max: u64) -> Option<u64> {
        Some(self.0.get(i)?.as_u64()?.min(max))
    }
}

fn list<'a>(v: &'a Value, key: &str) -> Option<&'a Vec<Value>> {
    v.get(key)?.as_array()
}

pub fn order_json(o: &Order) -> Value {
    let i = &o.input;
    let keys = [i.left, i.right, i.up, i.down, i.jump, i.fire, i.skip, i.hop, i.fine].iter().enumerate().fold(0u16, |k, (n, on)| k | (*on as u16) << n);
    json!({ "k": keys, "w": i.weapon.map_or(0, |w| w.code() + 1), "h": o.holes, "g": o.game, "fu": i.fuse, "t": i.target.map(|(x, y)| [x as i32, y as i32]) })
}

pub fn order_from(v: &Value) -> Option<Order> {
    let k = v.get("k")?.as_u64()?;
    let on = |n: u8| k & (1 << n) != 0;
    let weapon = v.get("w")?.as_u64()?.checked_sub(1).and_then(|w| WEAPONS.get(w as usize).copied());
    let target = v.get("t").and_then(Value::as_array).and_then(|t| Some((Nums(t).f(0, -100.0, 5000.0)?, Nums(t).f(1, -1000.0, 5000.0)?)));
    Some(Order {
        input: Input { left: on(0), right: on(1), up: on(2), down: on(3), jump: on(4), fire: on(5), skip: on(6), hop: on(7), fine: on(8), fuse: v.get("fu").and_then(Value::as_u64).unwrap_or(0).min(9) as u8, weapon, target },
        holes: v.get("h")?.as_u64()?.min(1 << 20) as usize,
        game: v.get("g")?.as_u64()? as u32,
    })
}

/// Daqui para cima, a caixa é de efeito.
const BOOST: u8 = 200;

fn loot_code(l: Loot) -> u8 {
    match l {
        Loot::Health => 0,
        Loot::Weapon(w) => w.code() + 1,
        Loot::Boost(b) => BOOST + BOOSTS.iter().position(|k| *k == b).unwrap_or(0) as u8,
    }
}

fn loot_from(n: u64) -> Loot {
    match n {
        0 => Loot::Health,
        n if n >= BOOST as u64 => Loot::Boost(BOOSTS.get(n as usize - BOOST as usize).copied().unwrap_or(Boost::Shield)),
        n => Loot::Weapon(Weapon::from_code(n - 1)),
    }
}

/// O chefe: vida, lugar, o que marcou e o que está fazendo; e as marcas, uma atrás da outra.
fn boss_json(b: &Boss, now: u64) -> Value {
    let flags = (b.dir > 0.0) as u8 | (b.dizzy as u8) << 1 | (b.gone as u8) << 2 | ((b.poison > 0) as u8) << 3;
    let (act, age) = b.act.map_or((0, 0), |(a, age)| (a.code() + 1, age));
    let marks: Vec<i64> = b.marks.iter().take(MAX_MARKS).flat_map(|m| [t(m.0), t(m.1)]).collect();
    json!([[b.hp, t(b.x), t(b.y), flags, b.plan.code(), act, age, b.hurt_until.saturating_sub(now), b.leg.0, b.leg.1], marks])
}

/// O chefe como chegou. Golpe que não é dele, ou número que não existe: pacote torto.
fn boss_from(war: &War, old: &Boss, v: &Value, now: u64) -> Option<Boss> {
    let (w, h) = (war.world.land.w as f32, war.world.land.h as f32);
    let v = v.as_array()?;
    let (k, marks) = (Nums(v.first()?.as_array()?), v.get(1)?.as_array()?);
    let mut b = old.clone();
    let flags = k.u(3, 15)?;
    let mine = |a: &Act| a.of() == Some(b.kind);
    let plan = Act::from_code(k.u(4, 255)?).filter(mine)?;
    let act = match k.u(5, 255)? {
        0 => None,
        n => Some(Act::from_code(n - 1).filter(|a| mine(a) || *a == Act::Fall)?),
    };
    let last = war.world.land.rail.dots.len().saturating_sub(1) as u64;
    b.hp = k.u(0, b.full as u64)? as i32;
    (b.x, b.y) = (k.tenth(1, 0.0, w)?, k.tenth(2, -200.0, h)?);
    b.dir = if flags & 1 != 0 { 1.0 } else { -1.0 };
    (b.dizzy, b.gone, b.poison) = (flags & 2 != 0, flags & 4 != 0, u8::from(flags & 8 != 0));
    b.plan = plan;
    b.act = act.zip(Some(k.u(6, 20_000)?));
    b.hurt_until = now + k.u(7, 700)?;
    b.leg = (k.u(8, last)? as i32, k.u(9, last)? as i32);
    b.marks = marks.chunks_exact(2).take(MAX_MARKS).map(|m| Some((Nums(m).tenth(0, 0.0, w)?, Nums(m).tenth(1, -200.0, h)?))).collect::<Option<_>>()?;
    Some(b)
}

/// Tudo o que o outro PC precisa para desenhar o jogo. `known`: quantos buracos ele já tem.
pub fn state_json(war: &War, known: usize) -> Value {
    let ago = |at: u64| war.now.saturating_sub(at);
    let fighters: Vec<Value> = war
        .fighters
        .iter()
        .map(|f| {
            let flags = f.alive as u16 | (f.grounded as u16) << 1 | (f.walking as u16) << 2 | ((f.dir > 0.0) as u16) << 3 | (f.flip_at.is_some() as u16) << 4 | ((f.vy < 0.0) as u16) << 5 | (f.double as u16) << 6 | ((f.poison > 0) as u16) << 7 | (f.swallowed() as u16) << 8;
            json!([t(f.x), t(f.y), f.hp, f.aim.round() as i32, flags, f.hurt_until.saturating_sub(war.now), f.shield])
        })
        .collect();
    let shells: Vec<Value> =
        war.shells.iter().take(SHELLS).map(|s| json!([s.weapon.code(), t(s.x), t(s.y), s.vx as i32, s.vy as i32, s.age, s.owner, s.dive as u8, s.fuse / 100])).collect();
    let props: Vec<Value> = war
        .props
        .iter()
        .take(PROPS)
        .map(|p| {
            let mut v = vec![THINGS.iter().position(|k| *k == p.thing).unwrap_or(0) as i64, p.x as i64, p.y as i64, p.fuse.map_or(0, |f| f as i64 + 1)];
            // a mina que acabou de ser deixada ainda dorme
            v.extend((p.born == war.turn && p.born > 0).then_some(1));
            json!(v)
        })
        .collect();
    let crates: Vec<Value> = war.crates.iter().map(|c| json!([t(c.x), t(c.y), loot_code(c.loot), c.grounded as u8])).collect();
    let skip = war.effects.len().saturating_sub(EFFECTS);
    let effects: Vec<Value> = war.effects[skip..]
        .iter()
        .map(|e| {
            let (kind, n) = match e.fx {
                Fx::Boom { r } => (0, r as i32),
                Fx::Splash => (1, 0),
                Fx::Damage(d) => (2, d),
                Fx::Puff => (3, 0),
                Fx::Got(l) => (4, loot_code(l) as i32),
                Fx::Warp => (5, 0),
                Fx::Plane => (6, 0),
                Fx::Dust => (7, 0),
                Fx::Trace => (8, 0),
                Fx::Heal(n) => (9, n),
                Fx::Block(n) => (10, n),
                Fx::Gush => (11, 0),
                Fx::Idol => (12, 0),
                Fx::Gas { r } => (13, r as i32),
            };
            json!([kind, e.x as i32, e.y as i32, ago(e.at), n])
        })
        .collect();
    let phase = match war.phase {
        Phase::Turn { until } => json!([0, until.saturating_sub(war.now)]),
        Phase::Flying => json!([1, war.retreat.saturating_sub(war.now)]),
        Phase::Settle { .. } => json!([2, 0]),
        Phase::Over { winner, at } => json!([3, ago(at), winner.map_or(2, |w| w)]),
    };
    let from = known.min(war.holes.len());
    let mark = war.mark().map(|m| [(m.dir > 0.0) as i32, m.aim.round() as i32, (m.power * 100.0) as i32]);
    let holes: Vec<Value> = war.holes[from..].iter().take(HOLES).map(|&(x, y, r)| json!([t(x), t(y), t(r)])).collect();
    let news = war.news.filter(|n| ago(n.at) < 10_000).map(|n| [n.talk.code() as u64, n.who as u64, n.foe as u64, n.n as u64, ago(n.at)]);
    // o gancho (ou a última quina) e, atrás dele, as outras quinas
    let rope = war.rope.map(|r| war.bends.iter().rev().fold(vec![t(r.x), t(r.y)], |mut v, b| {
        v.extend([b.x as i64, b.y as i64]);
        v
    }));
    let mut out = json!({
        "g": war.id, "um": war.glide, "ns": news, "ro": rope, "dr": war.drill.is_some(), "tr": war.throws, "pk": war.picking,
        "now": war.now, "p": phase, "a": war.active, "tn": war.turn, "ta": ago(war.turn_at),
        "wp": war.weapon.code(), "c": war.charge.map_or(-1, |c| (c * 100.0) as i32), "wi": (war.wind * 100.0).round() as i32,
        "s": t(war.world.sea), "am": war.ammo, "f": fighters, "sh": shells, "cr": crates, "e": effects,
        "pr": props, "j": war.jet.map_or(-1, |j| (j * 100.0) as i32), "hf": from, "h": holes, "fu": war.fuse, "mk": mark, "sg": t(war.sea_goal), "bl": war.barrels,
    });
    if let Some(b) = &war.boss {
        out["b"] = boss_json(b, war.now);
    }
    out
}

/// Põe o jogo como quem convidou mandou. `None`: pacote torto, nada muda.
pub fn apply(war: &mut War, v: &Value) -> Option<()> {
    let (w, h) = (war.world.land.w as f32, war.world.land.h as f32);
    let (x0, x1, y0, y1) = (-300.0, w + 300.0, -3000.0, h + 300.0);
    let num = |k: &str| v.get(k).and_then(Value::as_f64);
    if v.get("g")?.as_u64()? != war.id as u64 {
        return None;
    }
    let now = v.get("now")?.as_u64()?.min(MAX_TIME);
    let ago = |ms: u64| now.saturating_sub(ms);

    let p = Nums(list(v, "p")?);
    let mut retreat = 0;
    let phase = match p.u(0, 3)? {
        0 => Phase::Turn { until: now + p.u(1, 600_000)? },
        1 => {
            retreat = now + p.u(1, 10_000)?;
            Phase::Flying
        }
        2 => Phase::Settle { since: now, calm: now },
        _ => Phase::Over { at: ago(p.u(1, 600_000)?), winner: Some(p.u(2, 2)? as usize).filter(|w| *w < 2) },
    };
    let (raw, n) = (list(v, "f")?, war.fighters.len());
    if raw.len() != n {
        return None;
    }
    let mut fighters: Vec<Fighter> = Vec::with_capacity(n);
    for (old, f) in war.fighters.iter().zip(raw) {
        let f = Nums(f.as_array()?);
        let flags = f.u(4, 511)?;
        let grounded = flags & 2 != 0;
        fighters.push(Fighter {
            mark: None,
            x: f.tenth(0, x0, x1)?,
            y: f.tenth(1, y0, y1)?,
            hp: f.u(2, war.rules.hp() as u64)? as i32,
            aim: f.f(3, -90.0, 90.0)?,
            alive: flags & 1 != 0,
            grounded,
            // só para o desenho: subindo ou descendo, o mortal e a hora em que tocou o chão
            vy: if flags & 32 != 0 { -1.0 } else { 1.0 },
            flip_at: (flags & 16 != 0).then(|| old.flip_at.unwrap_or(now)),
            landed_at: if grounded && !old.grounded { now } else { old.landed_at },
            walking: flags & 4 != 0,
            dir: if flags & 8 != 0 { 1.0 } else { -1.0 },
            hurt_until: now + f.u(5, 700)?,
            double: flags & 64 != 0,
            poison: u8::from(flags & 128 != 0),
            gulp: (flags & 256 != 0).then_some(Gulp::Belly),
            shield: f.u(6, SHIELD as u64)? as i32,
            ..old.clone()
        });
    }
    let mut shells = Vec::new();
    for s in list(v, "sh")?.iter().take(SHELLS) {
        let s = Nums(s.as_array()?);
        shells.push(Shell {
            weapon: Weapon::from_code(s.u(0, 255)?),
            x: s.tenth(1, x0, x1)?,
            y: s.tenth(2, y0, y1)?,
            vx: s.f(3, -2000.0, 2000.0)?,
            vy: s.f(4, -2000.0, 2000.0)?,
            age: s.u(5, 60_000)?,
            owner: s.u(6, n as u64 - 1)? as usize,
            dive: s.u(7, 1)? == 1,
            grounded: false,
            hits: 0,
            fuse: s.u(8, 200)? * 100,
            goal: (0.0, 0.0),
        });
    }
    let mut crates = Vec::new();
    for c in list(v, "cr")?.iter().take(8) {
        let c = Nums(c.as_array()?);
        crates.push(Crate { x: c.tenth(0, x0, x1)?, y: c.tenth(1, y0, y1)?, loot: loot_from(c.u(2, 255)?), grounded: c.u(3, 1)? == 1 });
    }
    let turn = v.get("tn")?.as_u64()?.min(u32::MAX as u64) as u32;
    let mut props = Vec::new();
    for p in list(v, "pr")?.iter().take(PROPS) {
        let p = Nums(p.as_array()?);
        let thing = THINGS[p.u(0, THINGS.len() as u64 - 1)? as usize];
        props.push(Prop { thing, x: p.f(1, x0, x1)?, y: p.f(2, y0, y1)?, vy: 0.0, fuse: p.u(3, 5000)?.checked_sub(1), born: if p.u(4, 1) == Some(1) { turn } else { 0 } });
    }
    let mut effects = Vec::new();
    for e in list(v, "e")?.iter().take(EFFECTS) {
        let e = Nums(e.as_array()?);
        let fx = match e.u(0, 13)? {
            0 => Fx::Boom { r: e.f(4, 1.0, 40.0)? },
            1 => Fx::Splash,
            2 => Fx::Damage(e.u(4, 999)? as i32),
            3 => Fx::Puff,
            5 => Fx::Warp,
            6 => Fx::Plane,
            7 => Fx::Dust,
            8 => Fx::Trace,
            9 => Fx::Heal(e.u(4, 999)? as i32),
            11 => Fx::Gush,
            12 => Fx::Idol,
            13 => Fx::Gas { r: e.f(4, 1.0, 40.0)? },
            10 => Fx::Block(e.u(4, 999)? as i32),
            _ => Fx::Got(loot_from(e.u(4, 255)?)),
        };
        effects.push(Effect { fx, x: e.f(1, x0, x1)?, y: e.f(2, y0, y1)?, at: ago(e.u(3, 5000)?) });
    }
    let mut ammo = war.ammo;
    for (team, a) in ammo.iter_mut().zip(list(v, "am")?) {
        let a = Nums(a.as_array()?);
        for (i, left) in team.iter_mut().enumerate() {
            *left = a.u(i, 255)? as u8;
        }
    }
    let jet = Some(num("j")? as f32 / 100.0).filter(|j| *j >= 0.0).map(|j| j.min(JET_FUEL));
    let news = list(v, "ns").and_then(|k| {
        let k = Nums(k);
        let i = |at: usize| k.u(at, n as u64 - 1).map(|i| i as usize);
        Some(News { talk: Talk::from_code(k.u(0, 255)?)?, who: i(1)?, foe: i(2)?, n: k.u(3, 255)? as u8, at: ago(k.u(4, 10_000)?) })
    });
    let rope = list(v, "ro").and_then(|k| Some(Rope { x: Nums(k).tenth(0, x0, x1)?, y: Nums(k).tenth(1, y0, y1)?, len: 0.0 }));
    let bends = match list(v, "ro").filter(|_| rope.is_some()) {
        Some(k) => (1..=BENDS).rev().filter_map(|i| Some(Bend::seen(Nums(k).f(2 * i, x0, x1)?, Nums(k).f(2 * i + 1, y0, y1)?))).collect(),
        None => Vec::new(),
    };
    let picking = v.get("pk").and_then(Value::as_bool).unwrap_or(false);
    let drill = v.get("dr").and_then(Value::as_bool).unwrap_or(false).then_some(1.0);
    let glide = v.get("um").and_then(Value::as_bool).unwrap_or(false);
    let throws = v.get("tr").and_then(Value::as_u64).unwrap_or(0).min(9) as u8;
    let fuse = v.get("fu")?.as_u64()?.min(9) as u8;
    let barrels = v.get("bl")?.as_u64()?.min(9) as u8;
    let sea_goal = (num("sg")? as f32 / 10.0).clamp(-1000.0, h);
    let mark = match v.get("mk")?.as_array() {
        Some(m) => Some(Mark { dir: if Nums(m).u(0, 1)? == 1 { 1.0 } else { -1.0 }, aim: Nums(m).f(1, -90.0, 90.0)?, power: Nums(m).f(2, 0.0, 100.0)? / 100.0 }),
        None => None,
    };
    let first = v.get("hf")?.as_u64()? as usize;
    let mut holes = Vec::new();
    for hole in list(v, "h")?.iter().take(HOLES) {
        let k = Nums(hole.as_array()?);
        holes.push((k.tenth(0, x0, x1)?, k.tenth(1, y0, y1)?, k.tenth(2, -5.0, 40.0)?));
    }
    let active = (v.get("a")?.as_u64()? as usize).min(n - 1);
    let turn_at = ago(v.get("ta")?.as_u64()?);
    let weapon = Weapon::from_code(v.get("wp")?.as_u64()?);
    let charge = Some(num("c")? as f32 / 100.0).filter(|c| *c >= 0.0).map(|c| c.min(1.0));
    let wind = (num("wi")? as f32 / 100.0).clamp(-1.0, 1.0);
    let sea = (num("s")? as f32 / 10.0).clamp(-100.0, h);

    let boss = match &war.boss {
        Some(b) => Some(boss_from(war, b, v.get("b")?, now)?),
        None => None,
    };

    // conferido: agora vale
    for (i, &(x, y, r)) in holes.iter().enumerate() {
        if first.checked_add(i) == Some(war.holes.len()) {
            war.dig(x, y, r);
        }
    }
    if boss.is_some() {
        war.boss = boss;
        war.embody();
    }
    war.now = now;
    war.phase = phase;
    war.fighters = fighters;
    war.shells = shells;
    war.crates = crates;
    war.effects = effects;
    war.ammo = ammo;
    war.props = props;
    war.jet = jet;
    war.news = news;
    war.rope = rope;
    war.bends = bends;
    war.picking = picking;
    let moved = war.turn != turn || war.active != active;
    war.drill = drill;
    war.throws = throws;
    war.glide = glide;
    war.world.sea = sea;
    war.active = active;
    war.retreat = retreat;
    (war.fuse, war.barrels, war.sea_goal) = (fuse, barrels, sea_goal);
    war.fighters[war.active].mark = mark;
    war.turn = turn;
    war.turn_at = turn_at;
    war.weapon = weapon;
    war.charge = charge;
    war.wind = wind;
    if moved {
        war.stand();
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::war::{Bot, Level};
    use crate::warmap::Map;

    fn start() -> War {
        on(Map::Volcano)
    }

    fn on(map: Map) -> War {
        // o pacote maior: cinco por time e fartura de armas
        War::with_rules(map, 11, crate::war::Rules::from_picks([4, 1, 1, 1, 2]))
    }

    /// Partida inteira em cada mapa, com a rede perdendo metade dos pacotes: o outro PC termina igual.
    #[test]
    fn the_other_screen_ends_up_the_same_even_losing_packets() {
        std::thread::scope(|s| crate::warmap::PLACES.iter().for_each(|&map| drop(s.spawn(move || same_on_both(map)))));
    }

    fn same_on_both(map: Map) {
        let mut host = on(map);
        let mut guest = on(map);
        assert!(host.world.land == guest.world.land);
        let mut bot = Bot::new(Level::Normal, 3);
        let mut rng = crate::rng::Rng::new(5);
        let (mut known, mut biggest) = (0, 0);
        for step in 0..400_000 {
            let input = bot.input(&host);
            host.step(input);
            assert!(host.props.len() <= PROPS, "{map:?}");
            if step % 2 == 0 {
                biggest = biggest.max(state_json(&host, known).to_string().len());
                let last = matches!(host.phase, Phase::Over { .. }) && host.finished().is_some();
                if last || rng.chance(0.5) {
                    let text = state_json(&host, known).to_string();
                    apply(&mut guest, &serde_json::from_str(&text).unwrap()).expect("pacote bom");
                }
                if rng.chance(0.5) {
                    known = guest.holes.len();
                }
            }
            if host.finished().is_some() && guest.finished().is_some() {
                break;
            }
        }
        assert!(host.finished().is_some() && host.finished() == guest.finished());
        assert!(host.world.land == guest.world.land, "mesmos buracos");
        assert_eq!(host.holes, guest.holes);
        for (a, b) in host.fighters.iter().zip(&guest.fighters) {
            assert!((a.x - b.x).abs() < 0.1 && a.hp == b.hp && a.alive == b.alive);
        }
        // cabe num pacote sem a rede precisar partir
        assert!(biggest < 1400, "{map:?}: {biggest} bytes");
    }

    /// Contra cada chefe, com dez Clawds e a rede perdendo metade dos pacotes: a vida dele, o que ele marcou e a
    /// terra terminam iguais, e o pacote continua cabendo.
    #[test]
    fn the_boss_travels() {
        use crate::war::{Kind, BOSSES};
        let both = |kind: Kind| {
            let make = || War::with_boss(kind, Level::Easy, 11, crate::war::Rules::from_picks([4, 1, 1, 1, 2]));
            let (mut host, mut guest) = (make(), make());
            let mut bot = Bot::new(Level::Normal, 3);
            let mut rng = crate::rng::Rng::new(5);
            let (mut known, mut biggest, mut acts) = (0, 0, std::collections::HashSet::new());
            for step in 0..400_000 {
                let input = bot.input(&host);
                host.step(input);
                if step % 2 == 0 {
                    let text = state_json(&host, known).to_string();
                    biggest = biggest.max(text.len());
                    if host.finished().is_some() || rng.chance(0.5) {
                        apply(&mut guest, &serde_json::from_str(&text).unwrap()).expect("pacote bom");
                        let (a, b) = (host.boss.as_ref().unwrap(), guest.boss.as_ref().unwrap());
                        assert_eq!((a.hp, a.plan, a.act, a.leg, a.gone, a.dizzy, a.marks.len()), (b.hp, b.plan, b.act, b.leg, b.gone, b.dizzy, b.marks.len()));
                        assert!((a.x - b.x).abs() < 0.1 && (a.y - b.y).abs() < 0.1 && a.dir == b.dir);
                        acts.extend(b.act.map(|a| a.0.code()));
                    }
                    if rng.chance(0.5) {
                        known = guest.holes.len();
                    }
                }
                if host.finished().is_some() && guest.finished().is_some() {
                    break;
                }
            }
            assert!(host.finished().is_some() && host.finished() == guest.finished() && host.won(1) == guest.won(1));
            assert!(host.world.land == guest.world.land, "mesmos buracos");
            assert!(acts.len() >= 3, "{kind:?}: {acts:?}");
            assert!(biggest < 1400, "{kind:?}: {biggest} bytes");
        };
        std::thread::scope(|s| BOSSES.iter().for_each(|&k| drop(s.spawn(move || both(k)))));
    }

    /// O bloco do chefe torto não muda nada, e golpe de outro chefe não passa.
    #[test]
    fn a_wild_boss_is_harmless() {
        use crate::war::Kind;
        let start = || War::with_boss(Kind::Cobra, Level::Normal, 4, crate::war::Rules::default());
        let good = state_json(&start(), 0);
        let mut war = start();
        assert!(apply(&mut war, &good).is_some());
        let mut bad = vec![json!(null), json!([]), json!([[], []]), json!([[1, 2], [3]]), json!("x")];
        // (o quinto número é o golpe marcado, e o sexto, o que ela está fazendo)
        for (at, n) in [(4, json!(Act::Leap.code())), (4, json!(99)), (5, json!(Act::Train.code() + 1)), (5, json!(77)), (0, json!("x")), (1, json!(null)), (6, json!(-4))] {
            let mut b = good["b"].clone();
            b[0][at] = n;
            bad.push(b);
        }
        for b in bad {
            let mut v = good.clone();
            v["b"] = b.clone();
            assert!(apply(&mut start(), &v).is_none(), "{b}");
        }
        let mut v = good.clone();
        v["b"][0] = json!([u64::MAX, 1e300, -1e300, 9999, Act::Bite.code(), 1, u64::MAX, u64::MAX, u64::MAX, u64::MAX]);
        v["b"][1] = json!([1e300, -1e300, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5]);
        assert!(apply(&mut war, &v).is_some());
        let b = war.boss.as_ref().unwrap();
        assert!(b.hp <= b.full && b.x.is_finite() && b.y.is_finite() && b.marks.len() <= MAX_MARKS && b.marks.iter().all(|m| m.0.is_finite() && m.1.is_finite()));
        // e o jogo continua andando, até na mão de quem assumiu
        war.adopt();
        (0..2000).for_each(|_| war.step(Input::default()));
        // numa guerra sem chefe, o bloco não quer dizer nada
        let mut calm = on(Map::Volcano);
        let mut v = state_json(&calm, 0);
        v["b"] = json!([1, 2, 3]);
        assert!(apply(&mut calm, &v).is_some() && calm.boss.is_none());
    }

    /// O que os mapas aprontam chega do outro lado: folha, barco, estalactite, foguete e brasas.
    #[test]
    fn the_surprises_travel() {
        let both = |map: Map, change: fn(&mut War)| {
            let (mut host, mut guest) = (on(map), on(map));
            change(&mut host);
            let text = state_json(&host, 0).to_string();
            apply(&mut guest, &serde_json::from_str(&text).unwrap()).unwrap();
            assert!(host.world.land == guest.world.land && host.holes == guest.holes, "{map:?}");
            let things = |w: &War| w.props.iter().map(|p| p.thing).collect::<Vec<_>>();
            assert_eq!(things(&host), things(&guest), "{map:?}");
            assert!(host.shells.iter().map(|s| s.weapon).eq(guest.shells.iter().map(|s| s.weapon)));
            guest
        };
        both(Map::Office, |w| w.dig(300.3, 100.7, -2.0));
        both(Map::Isles, |w| {
            let (x, y) = w.world.land.spot(crate::warmap::Spot::Boat).unwrap();
            (0..6).for_each(|k| w.dig(x as f32, (y - k) as f32, -3.0));
        });
        assert!(both(Map::Cave, |_| ()).props.iter().any(|p| p.thing == Thing::Spike));
        assert!(both(Map::Moon, |_| ()).props.iter().any(|p| p.thing == Thing::Rocket));
        const LOOSE: [Weapon; 7] = [Weapon::Ember, Weapon::Snow, Weapon::Rocket, Weapon::Paper, Weapon::Train, Weapon::Snake, Weapon::Boulder];
        let seen = both(Map::Volcano, |w| w.shells = LOOSE.map(|k| Shell::new(k, 300.0, 0)).to_vec());
        assert!(seen.shells.iter().map(|s| s.weapon).eq(LOOSE));
    }

    /// Escudo, dano em dobro e as caixas deles também.
    #[test]
    fn the_boosts_travel() {
        let (mut host, mut guest) = (start(), start());
        (host.fighters[1].shield, host.fighters[2].double) = (25, true);
        host.crates = [Loot::Health, Loot::Weapon(Weapon::Undo)].into_iter().chain(BOOSTS.map(Loot::Boost)).map(|loot| Crate { x: 90.0, y: 50.0, loot, grounded: false }).collect();
        host.effects.push(Effect { fx: Fx::Block(15), x: 10.0, y: 10.0, at: host.now });
        apply(&mut guest, &serde_json::from_str(&state_json(&host, 0).to_string()).unwrap()).unwrap();
        assert!(guest.fighters[1].shield == 25 && guest.fighters[2].double && !guest.fighters[1].double);
        assert!(host.crates.iter().map(|c| c.loot).eq(guest.crates.iter().map(|c| c.loot)));
        assert!(guest.effects.iter().any(|e| e.fx == Fx::Block(15)));
    }

    /// Parede, corda, furadeira e a notícia chegam do outro lado.
    #[test]
    fn the_tools_and_the_news_travel() {
        let (mut host, mut guest) = (start(), start());
        host.dig(300.3, 100.7, -1.0);
        host.rope = Some(Rope { x: 200.0, y: 50.0, len: 33.0 });
        host.drill = Some(12.0);
        host.throws = 3;
        host.news = Some(News { talk: Talk::Swim, who: 1, foe: 6, n: 2, at: host.now });
        let text = state_json(&host, 0).to_string();
        apply(&mut guest, &serde_json::from_str(&text).unwrap()).unwrap();
        assert!(host.world.land == guest.world.land && guest.world.land.at(300, 100));
        assert_eq!(guest.rope.map(|r| (r.x, r.y)), Some((200.0, 50.0)));
        assert!(guest.drill.is_some() && guest.throws == 3);
        assert_eq!(guest.news, host.news);
        assert_eq!(guest.news.unwrap().feed(&guest), host.news.unwrap().feed(&host));
    }

    /// A corda dobrada, a mina dormindo, o veneno e o Escolher o Clawd chegam iguais, e o pacote mais cheio
    /// ainda cabe.
    #[test]
    fn the_new_weapons_travel_and_the_packet_still_fits() {
        let (mut host, mut guest) = (on(Map::Jungle), on(Map::Jungle));
        host.turn = 7;
        host.rope = Some(Rope { x: 200.0, y: 50.0, len: 33.0 });
        host.bends = (0..BENDS).map(|i| Bend::seen(900.0 - i as f32, 400.0 + i as f32)).collect();
        host.picking = true;
        host.fighters[2].poison = 3;
        host.fighters[4].gulp = Some(Gulp::Belly);
        host.effects.push(Effect { fx: Fx::Gas { r: 20.0 }, x: 300.0, y: 200.0, at: host.now });
        host.effects.push(Effect { fx: Fx::Idol, x: 310.0, y: 210.0, at: host.now });
        host.props = (0..MAX_PROPS as u32).map(|i| Prop { thing: Thing::Mine, x: 900.0 - i as f32, y: 400.0, vy: 0.0, fuse: None, born: i }).collect();
        let text = state_json(&host, 0).to_string();
        assert!(text.len() < 1400, "{}", text.len());
        apply(&mut guest, &serde_json::from_str(&text).unwrap()).unwrap();
        let at = |w: &War| w.bends.iter().map(|b| (b.x, b.y)).collect::<Vec<_>>();
        assert_eq!(at(&guest), at(&host));
        assert!(guest.picking && guest.fighters[2].poison > 0 && guest.fighters[1].poison == 0);
        assert!(guest.effects.iter().any(|e| e.fx == Fx::Gas { r: 20.0 }));
        assert!(guest.effects.iter().any(|e| e.fx == Fx::Idol));
        // envenenado e engolido não se confundem
        assert!(guest.fighters[4].swallowed() && guest.fighters[4].poison == 0 && !guest.fighters[2].swallowed());
        assert_eq!(guest.props.len(), MAX_PROPS);
        assert!((0..MAX_PROPS).all(|i| (guest.props[i].born == guest.turn) == (i == 7)));
        // soltou: as quinas somem junto
        host.rope = None;
        apply(&mut guest, &state_json(&host, 0)).unwrap();
        assert!(guest.bends.is_empty());
    }

    /// O mortal, a poeira e o tempo de fugir também aparecem do outro lado.
    #[test]
    fn the_backflip_and_the_escape_travel() {
        let (mut host, mut guest) = (start(), start());
        for _ in 0..60 {
            host.step(Input::default());
        }
        let mut send = |host: &War| apply(&mut guest, &serde_json::from_str(&state_json(host, 0).to_string()).unwrap()).map(|_| guest.clone()).unwrap();
        for jump in [true, false, false, true] {
            host.step(Input { jump, ..Input::default() });
        }
        let seen = send(&host);
        assert!(seen.acting().flip_at.is_some() && seen.acting().vy < 0.0);
        assert!(seen.effects.iter().any(|e| e.fx == Fx::Dust));
        host.phase = Phase::Flying;
        host.retreat = host.now + 1234;
        let seen = send(&host);
        assert_eq!(seen.retreat, seen.now + 1234);
        // o pavio, o tiro que falta, a maré e a marca do último tiro
        (host.fuse, host.barrels, host.sea_goal) = (5, 1, 200.5);
        let mark = Some(Mark { dir: -1.0, aim: 42.0, power: 0.75 });
        host.fighters[host.active].mark = mark;
        let seen = send(&host);
        assert_eq!((seen.fuse, seen.barrels, seen.sea_goal, seen.mark()), (5, 1, 200.5, mark));
    }

    #[test]
    fn orders_round_trip() {
        let o = Order {
            input: Input { left: true, fire: true, skip: true, hop: true, fine: true, fuse: 4, weapon: Some(Weapon::Strike), target: Some((300.0, -5.0)), ..Input::default() },
            holes: 9,
            game: 77,
        };
        assert_eq!(order_from(&order_json(&o)), Some(o));
        assert_eq!(order_from(&order_json(&Order::default())), Some(Order::default()));
        assert!(order_from(&json!({ "k": 1 })).is_none());
        let odd = order_from(&json!({ "k": 255, "w": 99, "h": 0, "g": 3, "l": [] })).unwrap();
        assert_eq!(odd.input.weapon, None);
    }

    /// Lixo não derruba nem o jogo nem o desenho.
    #[test]
    fn wild_packets_are_harmless() {
        let base = start();
        let good = state_json(&base, 0);
        let junk = [json!(null), json!(-1), json!(1e300), json!(u64::MAX), json!("x"), json!([]), json!([1e300, -1e300, 9, 9, 9, 9, 9, 9]), json!([[1, 2]])];
        let mut taken = 0;
        for key in good.as_object().unwrap().keys() {
            for j in &junk {
                let mut v = good.clone();
                v[key] = j.clone();
                let mut war = start();
                if apply(&mut war, &v).is_some() {
                    taken += 1;
                    let _ = (war.acting(), war.finished(), war.team_hp(0));
                    assert!(war.fighters.iter().all(|f| f.x.is_finite() && f.y.is_finite()));
                }
            }
        }
        assert!(taken > 0);
    }
}
