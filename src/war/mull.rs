//! O computador escolhendo o tiro: lista tudo o que dá para tentar dali e testa um por um na cabeça,
//! um pouco por passo do jogo.

use super::blast::{blast_on, in_reach};
use super::boss::graze;
use super::bot::Plan;
use super::gadgets::{pigeon, POISON, POISON_TURNS};
use super::shell::{bombs, fly, shot, Flight};
use super::{guns, Breath, Fighter, Level, Shell, Thing, War, Weapon, DT, FUSES, STEP_MS, WEAPONS};

/// O que muda a conta dos tiros. Mudou, tem que pensar de novo.
#[derive(Clone, PartialEq)]
struct Scene {
    active: usize,
    at: (f32, f32),
    holes: usize,
    wind: f32,
    ammo: [u8; WEAPONS.len()],
    /// Os outros: onde estão, a vida e o veneno.
    others: Vec<(f32, f32, i32, u8)>,
}

impl Scene {
    fn of(war: &War) -> Scene {
        let me = war.acting();
        let others = war.fighters.iter().enumerate().filter(|(i, f)| f.alive && *i != war.active).map(|(_, f)| (f.x, f.y, f.hp, f.poison));
        Scene { active: war.active, at: (me.x, me.y), holes: war.holes.len(), wind: war.wind, ammo: war.ammo[me.team], others: others.collect() }
    }
}

/// Um tiro sendo escolhido.
pub(super) struct Mull {
    scene: Scene,
    /// As que faltam tentar, da última para a primeira.
    todo: Vec<Plan>,
    best: Option<Plan>,
}

impl Mull {
    pub(super) fn new(war: &War, level: Level) -> Mull {
        Mull::of(war, tries(war, level))
    }

    /// Só a mira da espingarda, para o segundo tiro.
    pub(super) fn gun(war: &War) -> Mull {
        Mull::of(war, guns::aims(war.acting()).collect())
    }

    fn of(war: &War, mut todo: Vec<Plan>) -> Mull {
        todo.reverse();
        Mull { scene: Scene::of(war), todo, best: None }
    }

    /// Ainda vale para o jogo como está? `hasty`: cansou de esperar, tanto faz se os outros se mexeram.
    pub(super) fn fits(&self, war: &War, hasty: bool) -> bool {
        let now = Scene::of(war);
        if hasty {
            return self.scene == Scene { others: self.scene.others.clone(), ..now };
        }
        // (uma caixa caindo pode ter entrado na frente da espingarda)
        let gun = self.best.filter(|p| self.todo.is_empty() && p.weapon == Weapon::Shotgun);
        self.scene == now && gun.is_none_or(|p| guns::sight(war, p) == Some(p.score))
    }

    /// Testa mais algumas. `Some`: acabou, com a melhor.
    pub(super) fn more(&mut self, war: &War, level: Level, breath: &Breath) -> Option<Option<Plan>> {
        while !self.todo.is_empty() && !breath.out() {
            let p = self.todo.pop()?;
            let best = &mut self.best;
            test(war, p, level != Level::Easy, |p| {
                if best.is_none_or(|b| p.score > b.score) {
                    *best = Some(p);
                }
            });
        }
        self.todo.is_empty().then_some(self.best)
    }
}

/// Tudo o que vale tentar, na ordem (no empate ganha a primeira). `score` é quanto o resultado do teste
/// vale a mais ou, no que não precisa de teste, a nota já pronta.
fn tries(war: &War, level: Level) -> Vec<Plan> {
    let me = war.acting();
    let smart = level != Level::Easy;
    let has = |w: Weapon| war.has(me.team, w);
    let foes = || war.foes(me.team);
    let base = Plan::idle(me);
    let mut out = Vec::new();
    for dir in [-1.0, 1.0] {
        let base = Plan { dir, ..base };
        for (a, p) in (0..18).flat_map(|a| (1..=11).map(move |p| (a, p))) {
            let p = Plan { aim: -25.0 + a as f32 * 6.5, power: p as f32 / 11.0, ..base };
            out.push(Plan { weapon: Weapon::Bazooka, ..p });
            if smart && has(Weapon::Triple) {
                // os pedaços da tripla espalham: vale mais, mas longe de mim
                out.push(Plan { weapon: Weapon::Triple, score: 1.7, ..p });
            }
            out.push(Plan { weapon: Weapon::Grenade, ..p });
        }
        // as do Worms que se jogam: menos tentativas, e na dúvida elas ganham da granada
        for weapon in [Weapon::Sticky, Weapon::Mole, Weapon::Stink, Weapon::Cooker].into_iter().filter(|w| smart && has(*w)) {
            out.extend((0..10).flat_map(|a| (1..=7).map(move |p| Plan { weapon, aim: -20.0 + a as f32 * 11.0, power: p as f32 / 7.0, score: 1.25, ..base })));
        }
        // o pombo desvia do que está no caminho: tenta sair para cima, reto e para baixo
        if smart && has(Weapon::Pigeon) {
            for foe in foes() {
                let target = Some((foe.x, foe.y - 5.0));
                out.extend([-10.0, 15.0, 40.0, 65.0, 85.0].map(|aim| Plan { weapon: Weapon::Pigeon, aim, target, score: 1.25, ..base }));
            }
        }
        // mina no pé de quem está colado: ela acorda na vez dele
        if smart && has(Weapon::Mine) && safe_run(war, me, -dir, 45.0) {
            let (r, dmg) = Thing::Mine.blast();
            let at = me.x + dir * 5.0;
            let wakes = foes().any(|o| (o.x - at).abs() < 11.0 && (o.y - me.y).abs() < 9.0);
            let others = war.fighters.iter().enumerate().filter(|(i, o)| *i != war.active && o.alive);
            let hits = others.filter_map(|(_, o)| blast_on(o, at, me.y - 2.0, r).map(|b| dmg * b.0 * if war.rival(me.team, o.team) { 0.8 } else { -1.4 }));
            if wakes {
                out.push(Plan { weapon: Weapon::Mine, score: hits.sum(), ..base });
            }
        }
        // empurrão: vale muito se tem água ou buraco do outro lado
        let f = Fighter { dir, ..me.clone() };
        for foe in war.foes(me.team).filter(|o| in_reach(&f, o)) {
            let far = foe.x + dir * 55.0;
            let wet = !(0..90).any(|d| war.world.support(far, foe.y - 10.0 + d as f32) && foe.y - 10.0 + (d as f32) < war.world.sea);
            out.push(Plan { weapon: Weapon::Shove, aim: 25.0, score: if wet { 120.0 } else { 16.0 }, ..base });
        }
        if smart && has(Weapon::Bird) {
            out.extend((0..9).flat_map(|a| (2..=8).map(move |p| Plan { weapon: Weapon::Bird, aim: 5.0 + a as f32 * 8.0, power: p as f32 / 8.0, ..base })));
        }
        // dinamite: alguém colado na frente e para onde correr
        if has(Weapon::Dynamite) && safe_run(war, me, -dir, 45.0) {
            let (r, dmg) = Weapon::Dynamite.blast();
            let near = war.fighters.iter().enumerate().filter(|(i, o)| *i != war.active && o.alive && (o.x - me.x) * dir > -4.0);
            let hits = near.filter_map(|(_, o)| blast_on(o, me.x, me.y - 2.0, r).map(|b| dmg * b.0 * if war.rival(me.team, o.team) { 1.0 } else { -1.4 }));
            out.push(Plan { weapon: Weapon::Dynamite, score: hits.sum(), ..base });
        }
        if smart && has(Weapon::Cat) {
            out.push(Plan { weapon: Weapon::Cat, ..base });
        }
    }
    // do céu: em cima de cada inimigo que não está debaixo de nada, contando com o vento
    for (weapon, wide) in [(Weapon::Strike, 2), (Weapon::Statue, 0)].into_iter().filter(|w| smart && has(w.0)) {
        for foe in foes() {
            out.extend((-wide..=wide).map(|off| Plan { weapon, target: Some((foe.x + off as f32 * 12.0, foe.y)), ..base }));
        }
    }
    if smart && has(Weapon::Shotgun) {
        out.extend(guns::aims(me));
    }
    out
}

/// Faz de conta que usou `p` e diz a nota (a granada tem uma para cada pavio).
fn test(war: &War, p: Plan, smart: bool, mut keep: impl FnMut(Plan)) {
    let me = war.acting();
    let f = || Fighter { dir: p.dir, aim: p.aim, ..me.clone() };
    match p.weapon {
        Weapon::Bazooka | Weapon::Cat | Weapon::Triple | Weapon::Sticky | Weapon::Mole | Weapon::Stink | Weapon::Cooker => {
            let Some((x, y)) = land_at(war, &f(), p.weapon, p.power) else { return };
            let close = p.weapon == Weapon::Triple && (x - me.x).hypot(y - me.y) < 60.0;
            keep(Plan { score: if close { 0.0 } else { worth(war, x, y, p.weapon) * p.score }, ..p });
        }
        Weapon::Grenade => {
            for (fuse, x, y) in bounces(war, &f(), p.power, smart) {
                keep(Plan { score: worth(war, x, y, p.weapon), fuse, ..p });
            }
        }
        Weapon::Pigeon => {
            let end = p.target.and_then(|goal| ends_at(war, pigeon(&f(), war.active, goal)));
            end.into_iter().for_each(|(x, y)| keep(Plan { score: worth(war, x, y, p.weapon) * p.score, ..p }));
        }
        Weapon::Bird => {
            if let Some((at, x, y)) = dive_at(war, &f(), p.power) {
                // empatou com arma que não acaba: guarda o passarinho
                keep(Plan { score: worth(war, x, y, p.weapon) - 8.0, dive: Some(at), ..p });
            }
        }
        Weapon::Strike => {
            let at = p.target.map_or(me.x, |t| t.0);
            let bombs = bombs(at, me.dir, war.active).into_iter().filter_map(|s| ends_at(war, s));
            let score = bombs.map(|(x, y)| worth(war, x, y, Weapon::Bomb)).sum::<f32>() * 0.7 - 10.0;
            keep(Plan { score, ..p });
        }
        Weapon::Statue => {
            let (at, foe) = p.target.unwrap_or((me.x, me.y));
            let y = (0..war.world.sea as i32).find(|&y| war.world.land.at(at as i32, y)).unwrap_or(war.world.sea as i32) as f32;
            keep(Plan { score: worth(war, at, y.min(foe), p.weapon) * 0.7 - 10.0, ..p });
        }
        Weapon::Shotgun => guns::sight(war, p).into_iter().for_each(|score| keep(Plan { score, ..p })),
        // (a nota já veio pronta)
        _ => keep(p),
    }
}

/// Quanto vale explodir em (x, y): dano nos outros menos dano nos meus.
fn worth(war: &War, x: f32, y: f32, weapon: Weapon) -> f32 {
    let team = war.acting().team;
    let (r, dmg) = weapon.blast();
    let mut score = 0.0;
    for (i, f) in war.fighters.iter().enumerate().filter(|(_, f)| f.alive) {
        let Some((force, dx, _)) = blast_on(f, x, y, r) else { continue };
        super::toil(50);
        // o veneno continua tirando depois
        let later = if weapon == Weapon::Stink && f.poison == 0 { (POISON * POISON_TURNS as i32) as f32 } else { 0.0 };
        let mut v = (dmg * force + later).min(f.hp as f32 + 10.0);
        if dmg * force >= f.hp as f32 {
            v += 25.0;
        }
        // jogar na água vale mais
        let edge = f.x + dx.signum() * 35.0 * force;
        let wet = !(0..80).any(|d| war.world.support(edge, f.y + d as f32) && f.y + (d as f32) < war.world.sea);
        if wet && force > 0.3 {
            v += 30.0;
        }
        // sem o rei acaba o jogo
        if war.king(f.team) == Some(i) {
            v *= 1.6;
        }
        score += match (!war.rival(team, f.team), i == war.active) {
            (true, true) => -2.0 * v,
            (true, false) => -1.4 * v,
            _ => v,
        };
    }
    if let Some((force, weak)) = graze(&war.world.bulk, x, y, r) {
        super::toil(50);
        let sick = war.foe().is_some_and(|b| b.poison > 0);
        let later = if weapon == Weapon::Stink && !sick { 45.0 } else { 0.0 };
        score += dmg * force * if weak { 1.5 } else { 1.0 } + later;
    }
    score
}

/// Dá para andar `far` para o lado `dir` sem cair na água nem dar de cara num buraco?
pub(super) fn safe_run(war: &War, me: &Fighter, dir: f32, far: f32) -> bool {
    let steps = (far / 4.0) as i32;
    (1..=steps).all(|i| {
        let x = me.x + dir * i as f32 * 4.0;
        (-10..30).any(|d| war.world.support(x, me.y + d as f32) && me.y + (d as f32) < war.world.sea)
    })
}

/// O melhor ponto para o passarinho mergulhar neste voo: (idade, onde explode).
fn dive_at(war: &War, f: &Fighter, power: f32) -> Option<(u64, f32, f32)> {
    let mut s = shot(f, war.active, Weapon::Bird, power, war.force);
    while fly(&war.world, &war.fighters, &mut s, war.wind) == Flight::On && s.age < 6000 {
        let above = |o: &Fighter| (o.x - s.x).abs() < 4.0 && o.y > s.y + 14.0;
        if s.age > 250 && war.foes(f.team).any(above) {
            let mut d = s.clone();
            d.dive();
            for _ in 0..200 {
                match fly(&war.world, &war.fighters, &mut d, war.wind) {
                    Flight::On => {}
                    Flight::Boom => return Some((s.age, d.x, d.y)),
                    Flight::Gone => break,
                }
            }
        }
    }
    None
}

/// Onde este tiro explodiria (`None`: some na água ou fora da tela).
pub(super) fn land_at(war: &War, f: &Fighter, weapon: Weapon, power: f32) -> Option<(f32, f32)> {
    ends_at(war, shot(f, war.active, weapon, power, war.force))
}

fn ends_at(war: &War, mut s: Shell) -> Option<(f32, f32)> {
    for _ in 0..800 {
        match fly(&war.world, &war.fighters, &mut s, war.wind) {
            // grudou, ou parou para apitar: não sai mais dali
            Flight::On if s.weapon == Weapon::Sticky && s.grounded || s.whistling() => return Some((s.x, s.y)),
            Flight::On => {}
            Flight::Boom => return Some((s.x, s.y)),
            Flight::Gone => return None,
        }
    }
    None
}

/// Onde a granada estaria com cada pavio (ou só com o normal): (segundos, x, y).
fn bounces(war: &War, f: &Fighter, power: f32, all: bool) -> Vec<(u8, f32, f32)> {
    let last = if all { *FUSES.end() } else { guns::FUSE };
    let mut s = Shell { fuse: last as u64 * 1000, ..shot(f, war.active, Weapon::Grenade, power, war.force) };
    let mut out = Vec::new();
    loop {
        let was = (s.x, s.y, s.vx);
        let rested = s.vy == 0.0 && s.x + s.vx * DT == s.x;
        let end = fly(&war.world, &war.fighters, &mut s, war.wind);
        if end == Flight::Gone {
            return out;
        }
        if s.age / 1000 > (s.age - STEP_MS) / 1000 && (all || end == Flight::Boom) {
            out.push(((s.age / 1000) as u8, s.x, s.y));
        }
        if end == Flight::Boom {
            return out;
        }
        if rested && s.vy == 0.0 && (s.x, s.y) == (was.0, was.1) && s.vx.abs() <= was.2.abs() {
            // parou de vez: daqui até o fim do pavio não sai mais do lugar
            let left = (s.age / 1000 + 1) as u8..=last;
            out.extend(left.filter(|f| all || *f == last).map(|f| (f, s.x, s.y)));
            return out;
        }
    }
}
