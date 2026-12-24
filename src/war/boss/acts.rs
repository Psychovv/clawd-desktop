//! O que cada chefe sabe fazer: o que marca, quando cai, quem pega e o que sobra da terra.

use super::super::{Fighter, Fx, Gulp, Level, Phase, War};
use super::{chest, dice, Boss, Kind};
use crate::geom::clamp;

/// Os golpes. Cada chefe tem três; `Fall` é ele caindo no fim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Cobra: bota a cabeça na marca, engole quem estiver lá e cospe longe.
    Bite,
    /// Cobra: gotas de veneno. Queimam a terra e envenenam.
    Venom,
    /// Cobra: afunda e sai debaixo da marca.
    Dive,
    /// Palhaço: corre o pedaço marcado do trilho e para no fim dele.
    Train,
    /// Palhaço: balões com bomba, um para cada marca.
    Balloons,
    /// Palhaço: a gargalhada joga longe quem está perto.
    Laugh,
    /// Clawd gigante: pula em cima da marca. Depois fica tonto.
    Leap,
    /// Clawd gigante: a pata varre uma faixa.
    Swipe,
    /// Clawd gigante: joga pedaços do escritório.
    Throw,
    Fall,
}

const ACTS: [Act; 10] = [Act::Bite, Act::Venom, Act::Dive, Act::Train, Act::Balloons, Act::Laugh, Act::Leap, Act::Swipe, Act::Throw, Act::Fall];

/// Marcas de uma vez, no máximo (é o que cabe no pacote da rede).
pub const MAX_MARKS: usize = 6;
/// Bote: até onde a boca alcança em volta da marca, o buraco e quanto tira.
const BITE: f32 = 24.0;
const BITE_DIG: f32 = 15.0;
const BITE_HIT: i32 = 30;
/// Cada bote depois do primeiro, quanto demora a mais.
const BITE_EACH: u64 = 1500;
/// Gota de veneno: até onde respinga, o buraco e quanto tira (e o veneno continua).
const DROP: f32 = 26.0;
const DROP_DIG: f32 = 9.0;
const DROP_HIT: i32 = 10;
/// Saindo do chão: meia largura e quanto tira.
const BURST: f32 = 25.0;
const BURST_HIT: i32 = 32;
/// E até onde o chão sacode.
const QUAKE: f32 = 80.0;
/// Trem do palhaço: velocidade (pontos do trilho por segundo), até onde pega e quanto tira.
const SPEED: f32 = 330.0;
const TRACK: f32 = 19.0;
const TRAIN_HIT: i32 = 30;
/// Balão-bomba: raio e dano.
const BALLOON: (f32, f32) = (17.0, 34.0);
/// Gargalhada: até onde chega e quanto tira.
pub const LAUGH: f32 = 130.0;
const LAUGH_HIT: i32 = 14;
/// Pulão: meia largura de quem fica embaixo, quanto tira; e a onda no chão em volta.
pub const SQUASH: f32 = 70.0;
const LEAP_HIT: i32 = 40;
const WAVE: (f32, f32) = (135.0, 70.0);
const WAVE_HIT: i32 = 10;
/// Patada: até onde vai, meia altura da faixa e quanto tira.
const SWIPE: f32 = 380.0;
pub const PAW: f32 = 17.0;
const SWIPE_HIT: i32 = 30;
/// O que ele joga: raio e dano.
const CHUNK: (f32, f32) = (23.0, 42.0);
/// Quanto o palhaço corre de uma vez, no trilho.
const RIDE: std::ops::Range<i32> = 130..560;

impl Act {
    pub fn code(self) -> usize {
        self as usize
    }

    pub fn from_code(n: u64) -> Option<Act> {
        ACTS.get(usize::try_from(n).ok()?).copied()
    }

    pub fn of(self) -> Option<Kind> {
        match self {
            Act::Bite | Act::Venom | Act::Dive => Some(Kind::Cobra),
            Act::Train | Act::Balloons | Act::Laugh => Some(Kind::Clown),
            Act::Leap | Act::Swipe | Act::Throw => Some(Kind::Giant),
            Act::Fall => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Act::Bite => "Bote",
            Act::Venom => "Chuva de veneno",
            Act::Dive => "Mergulho",
            Act::Train => "Trem desgovernado",
            Act::Balloons => "Balões-bomba",
            Act::Laugh => "Gargalhada",
            Act::Leap => "Pulão",
            Act::Swipe => "Patada",
            Act::Throw => "Arremesso",
            Act::Fall => "",
        }
    }

    /// O aviso, para quem ainda vai jogar.
    pub fn warning(self) -> &'static str {
        match self {
            Act::Bite => "vem bote: saia da marca!",
            Act::Venom => "vem veneno: saia das marcas!",
            Act::Dive => "ela vai sair do chão na marca!",
            Act::Train => "o trem vem pelo trilho marcado!",
            Act::Balloons => "balões-bomba nas marcas!",
            Act::Laugh => "vem gargalhada: saia de perto dele!",
            Act::Leap => "ele vai pular na faixa marcada!",
            Act::Swipe => "a pata vai varrer a faixa marcada!",
            Act::Throw => "ele vai jogar coisas nas marcas!",
            Act::Fall => "",
        }
    }
}

/// Anda macio de 0 a 1.
pub fn ease(t: f32) -> f32 {
    let t = clamp(t, 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn part(age: u64, from: u64, long: u64) -> f32 {
    clamp((age as f32 - from as f32) / long as f32, 0.0, 1.0)
}

impl Boss {
    /// Quanto dura este golpe inteiro (ms).
    pub fn span(&self, act: Act) -> u64 {
        let n = self.marks.len().max(1) as u64;
        match act {
            Act::Bite => 700 + BITE_EACH * n,
            Act::Venom => 500 + 170 * n + 900 + 400,
            Act::Dive => 2500,
            Act::Train => 600 + self.ride_ms() + 400,
            Act::Balloons => 300 + 150 * n + 1500 + 300,
            Act::Laugh => 2100,
            Act::Leap => 2300,
            Act::Swipe => 1900,
            Act::Throw => 500 + 320 * n + 900 + 300,
            Act::Fall => 2400,
        }
    }

    fn ride_ms(&self) -> u64 {
        ((self.leg.1 - self.leg.0).abs() as f32 / SPEED * 1000.0) as u64
    }

    /// Com que idade do golpe a marca `i` é atingida (ms).
    pub fn lands(&self, act: Act, i: usize) -> u64 {
        let i = i as u64;
        match act {
            Act::Bite => 800 + BITE_EACH * i,
            Act::Venom => 500 + 170 * i + 900,
            Act::Dive => 1500,
            Act::Train => 600 + self.ride_ms(),
            Act::Balloons => 300 + 150 * i + 1500,
            Act::Laugh => 600,
            Act::Leap => 1500,
            Act::Swipe => 700,
            Act::Throw => 500 + 320 * i + 900,
            Act::Fall => u64::MAX,
        }
    }

    /// Onde está a cabeça da cobra agora: no lugar dela, no bote, embaixo da terra.
    pub fn head(&self) -> (f32, f32) {
        let home = (self.x, self.y);
        let lerp = |a: (f32, f32), b: (f32, f32), t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        match self.act {
            Some((Act::Bite, age)) => {
                let i = ((age.saturating_sub(300)) / BITE_EACH) as usize;
                let Some(&mark) = self.marks.get(i) else { return home };
                let at = age.saturating_sub(300 + BITE_EACH * i as u64);
                let back = (home.0 - (mark.0 - home.0).signum() * 16.0, home.1 - 10.0);
                match at {
                    0..=299 => lerp(home, back, ease(part(at, 0, 300))),
                    300..=499 => lerp(back, mark, part(at, 300, 200).powi(2)),
                    500..=799 => mark,
                    _ => lerp(mark, home, ease(part(at, 800, 600))),
                }
            }
            // (o lugar novo já é o dela quando ela sai do chão)
            Some((Act::Dive, age)) if age < 1500 => (home.0, home.1 + 330.0 * part(age, 100, 700).powi(2)),
            Some((Act::Dive, age)) => (home.0, home.1 + 200.0 * (1.0 - ease(part(age, 1500, 260)))),
            Some((Act::Fall, age)) => (home.0, home.1 + 330.0 * part(age, 900, 1400).powi(2)),
            _ => home,
        }
    }

    /// Onde está a coisa que vai cair na marca `i` (gota, balão, pedaço), e quanto do caminho já fez.
    pub fn thrown(&self, i: usize) -> Option<((f32, f32), f32)> {
        let (act, age) = self.act?;
        let mark = *self.marks.get(i)?;
        let land = self.lands(act, i);
        let (from, fly, lift) = match act {
            Act::Venom => ((self.x + self.dir * 12.0, self.y), 900, 120.0),
            Act::Balloons => ((self.x - self.dir * 16.0, self.y - 60.0), 1500, 150.0),
            Act::Throw => ((self.x + self.dir * 60.0, self.y - 70.0), 900, 130.0),
            _ => return None,
        };
        if age + fly < land || age >= land {
            return None;
        }
        let t = 1.0 - (land - age) as f32 / fly as f32;
        // o balão vai até em cima da marca e desce reto; o resto faz uma curva
        let at = if act == Act::Balloons {
            let top = from.1.min(mark.1) - lift + 40.0;
            if t < 0.6 {
                let k = ease(t / 0.6);
                (from.0 + (mark.0 - from.0) * k, from.1 + (top - from.1) * k)
            } else {
                (mark.0, top + (mark.1 - top) * ((t - 0.6) / 0.4).powi(2))
            }
        } else {
            (from.0 + (mark.0 - from.0) * t, from.1 + (mark.1 - from.1) * t - lift * 4.0 * t * (1.0 - t))
        };
        Some((at, t))
    }

    /// Se este golpe cair como está marcado, pega quem tem os pés em (x, y)?
    pub fn threat(&self, war: &War, x: f32, y: f32) -> bool {
        let cy = y - 4.5;
        let near = |m: &(f32, f32), r: f32| (m.0 - x).powi(2) + (m.1 - cy).powi(2) < r * r;
        super::super::toil(if self.plan == Act::Train { (self.leg.1 - self.leg.0).unsigned_abs() / 2 } else { 4 });
        match self.plan {
            Act::Bite => self.marks.iter().any(|m| near(m, BITE)),
            Act::Venom => self.marks.iter().any(|m| near(m, DROP)),
            Act::Dive => self.marks.iter().any(|m| self.under(war, *m, x, cy)),
            Act::Train => self.on_leg(war, self.leg, x, cy) || self.marks.iter().any(|m| (m.0 - x).abs() < 24.0 && (-84.0..4.0).contains(&(cy - m.1))),
            Act::Balloons => self.marks.iter().any(|m| near(m, BALLOON.0 * 1.7)),
            Act::Laugh => near(&self.heart(), LAUGH),
            Act::Leap => self.marks.iter().any(|m| (m.0 - x).abs() < SQUASH),
            Act::Swipe => self.marks.iter().any(|m| self.in_swipe(m.0, x) && (m.1 - cy).abs() < PAW),
            Act::Throw => self.marks.iter().any(|m| near(m, CHUNK.0 * 1.7)),
            Act::Fall => false,
        }
    }

    /// Na faixa da pata, que já chegou em `paw`?
    fn in_swipe(&self, paw: f32, x: f32) -> bool {
        let (a, b) = if self.dir > 0.0 { (self.x, paw + 12.0) } else { (paw - 12.0, self.x) };
        (a..=b).contains(&x)
    }

    /// Na coluna por onde a cobra sai com a cabeça em `m`?
    fn under(&self, war: &War, m: (f32, f32), x: f32, cy: f32) -> bool {
        (m.0 - x).abs() < BURST && cy > surface(war, m.1) - 24.0
    }

    /// Em cima deste pedaço do trilho?
    fn on_leg(&self, war: &War, (a, b): (i32, i32), x: f32, cy: f32) -> bool {
        let dots = &war.world.land.rail.dots;
        let (a, b) = (a.min(b).max(0) as usize, (a.max(b).max(0) as usize).min(dots.len().saturating_sub(1)));
        dots.get(a..=b).is_some_and(|d| d.iter().any(|d| (d.0 as f32 - x).powi(2) + (d.1 as f32 - 6.0 - cy).powi(2) < TRACK * TRACK))
    }
}

/// A altura em que a cabeça da cobra fica quando ela sai por uma marca em `y`.
fn surface(war: &War, y: f32) -> f32 {
    clamp(y - 30.0, 70.0, war.world.land.h as f32 - 120.0)
}

impl War {
    /// O golpe com esta idade: quem ele pega neste passo e o que quebra.
    pub(super) fn perform(&mut self, act: Act, age: u64) {
        let Some(mut b) = self.boss.clone() else { return };
        // a marca que cai agora (uma por passo basta)
        let next = b.fell;
        let lands = next < b.marks.len() && age >= b.lands(act, next);
        let mark = b.marks.get(next).copied().unwrap_or((b.x, b.y));
        match act {
            Act::Bite if lands => {
                b.fell += 1;
                self.smash(mark.0, mark.1, BITE_DIG, 0.0);
                for i in self.reached(|f| dist(chest(f), mark) < BITE) {
                    let f = &mut self.fighters[i];
                    (f.vx, f.vy, f.grounded, f.walking, f.flip_at) = (0.0, 0.0, false, false, None);
                    (f.x, f.y) = (mark.0, mark.1 + 4.0);
                    f.gulp = Some(Gulp::Belly);
                }
            }
            // recolhendo com alguém na boca: cospe longe
            Act::Bite if b.fell > 0 && age >= b.lands(act, b.fell - 1) + 420 && self.fighters.iter().any(Fighter::swallowed) => {
                let from = b.marks[b.fell - 1];
                let w = self.world.land.w as f32;
                let side = if from.0 < b.x { -1.0 } else { 1.0 };
                let x = from.0 + side * 130.0;
                let x = if (40.0..w - 40.0).contains(&x) { x } else { from.0 - side * 130.0 };
                self.spit(from, (x as i32, from.1 as i32), self.fist(BITE_HIT as f32) as i32);
            }
            Act::Venom if lands => {
                b.fell += 1;
                self.smash(mark.0, mark.1, DROP_DIG, 0.0);
                self.effect(Fx::Gas { r: 15.0 }, mark.0, mark.1);
                for i in self.reached(|f| dist(chest(f), mark) < DROP) {
                    self.fighters[i].poison = super::super::gadgets::POISON_TURNS;
                    self.toss(i, (0.0, -40.0), DROP_HIT);
                }
            }
            Act::Dive if lands => {
                b.fell += 1;
                (b.x, b.y) = (mark.0, surface(self, mark.1));
                b.dir = if self.crowd_x() < b.x { -1.0 } else { 1.0 };
                let hit = self.reached(|f| b.under(self, mark, chest(f).0, chest(f).1));
                // o chão em volta sacode
                let quake = self.reached(|f| f.grounded && dist(chest(f), mark) < QUAKE);
                self.boss = Some(b.clone());
                self.make_room();
                self.effect(Fx::Boom { r: 26.0 }, b.x, mark.1);
                for i in hit {
                    let away = if self.fighters[i].x < b.x { -1.0 } else { 1.0 };
                    self.toss(i, (away * 120.0, -210.0), BURST_HIT);
                }
                for i in quake {
                    let away = if self.fighters[i].x < b.x { -1.0 } else { 1.0 };
                    self.toss(i, (away * 50.0, -110.0), WAVE_HIT);
                }
            }
            Act::Train if age > 600 && b.fell == 0 => {
                let (from, to) = b.leg;
                let t = if to == from { 1.0 } else { part(age, 600, b.ride_ms().max(1)) };
                let was = if to == from { 1.0 } else { part(age.saturating_sub(48), 600, b.ride_ms().max(1)) };
                let at = |t: f32| from + ((to - from) as f32 * t).round() as i32;
                let dots = &self.world.land.rail.dots;
                if let Some(d) = dots.get(at(t).max(0) as usize) {
                    if d.0 as f32 != b.x {
                        b.dir = if (d.0 as f32) < b.x { -1.0 } else { 1.0 };
                    }
                    (b.x, b.y) = (d.0 as f32, d.1 as f32);
                }
                let stop = t >= 1.0;
                let (x, y) = (b.x, b.y);
                let hit = self.reached(|f| {
                    let (fx, cy) = chest(f);
                    b.on_leg(self, (at(was), at(t)), fx, cy) || stop && (fx - x).abs() < 24.0 && (-84.0..4.0).contains(&(cy - y))
                });
                for i in hit {
                    self.toss(i, (b.dir * 150.0, -170.0), TRAIN_HIT);
                }
                if stop {
                    b.fell = 1;
                    b.dir = if self.crowd_x() < b.x { -1.0 } else { 1.0 };
                    b.leg = (to, to);
                }
            }
            Act::Balloons if lands => {
                b.fell += 1;
                self.smash(mark.0, mark.1, BALLOON.0, self.fist(BALLOON.1));
            }
            Act::Laugh if (600..1500).contains(&age) => {
                let at = b.heart();
                let r = LAUGH * part(age, 600, 800);
                for i in self.reached(|f| dist(chest(f), at) < r) {
                    let (x, y) = chest(&self.fighters[i]);
                    let d = dist((x, y), at).max(1.0);
                    self.toss(i, ((x - at.0) / d * 230.0, -150.0 + (y - at.1) / d * 60.0), LAUGH_HIT);
                }
            }
            Act::Leap if b.fell == 0 && age > 400 => {
                let t = part(age, 400, 1100);
                let floor = b.from.1;
                (b.x, b.y) = (b.from.0 + (mark.0 - b.from.0) * t, floor - 170.0 * 4.0 * t * (1.0 - t));
                if lands {
                    b.fell += 1;
                    (b.x, b.y) = (mark.0, floor);
                    let x = b.x;
                    b.dir = if self.crowd_x() < x { -1.0 } else { 1.0 };
                    // (a onda só corre pelo chão, na altura em que ele caiu)
                    let hit = self.reached(|f| (f.x - x).abs() < SQUASH);
                    let wave = self.reached(|f| f.grounded && (f.x - x).abs() < WAVE.0 && (f.y - floor).abs() < WAVE.1);
                    self.boss = Some(b.clone());
                    self.make_room();
                    self.effect(Fx::Boom { r: 40.0 }, x, floor - 10.0);
                    for dx in [-90.0, -70.0, 70.0, 90.0] {
                        self.effect(Fx::Dust, x + dx, floor - 4.0);
                    }
                    for (i, hard) in hit.into_iter().map(|i| (i, true)).chain(wave.into_iter().map(|i| (i, false))) {
                        let away = if self.fighters[i].x < x { -1.0 } else { 1.0 };
                        let (v, dmg) = if hard { ((away * 170.0, -220.0), LEAP_HIT) } else { ((away * 60.0, -120.0), WAVE_HIT) };
                        self.toss(i, v, dmg);
                    }
                }
            }
            Act::Swipe if (700..1300).contains(&age) => {
                let paw = b.paw().map_or(b.x, |p| p.0);
                for i in self.reached(|f| b.in_swipe(paw, f.x) && (chest(f).1 - mark.1).abs() < PAW) {
                    self.toss(i, (b.dir * 210.0, -130.0), SWIPE_HIT);
                }
            }
            Act::Throw if lands => {
                b.fell += 1;
                self.smash(mark.0, mark.1, CHUNK.0, self.fist(CHUNK.1));
            }
            Act::Fall if age / 260 > (age - super::STEP_MS) / 260 && age < 2100 => {
                // vai estourando aos pedaços, sem machucar ninguém
                let n = (age / 260) as f32;
                let (x, y) = b.heart();
                self.effect(Fx::Boom { r: 12.0 + n }, x + ((n * 37.0) % 60.0) - 30.0, y + ((n * 23.0) % 50.0) - 25.0);
            }
            _ => {}
        }
        // o que as funções acima já guardaram em `boss` (quem foi pego) não se perde
        if let Some(old) = &self.boss {
            b.struck = old.struck;
        }
        self.boss = Some(b);
    }

    /// Um estouro do chefe: abre a terra, e nele mesmo não pega.
    fn smash(&mut self, x: f32, y: f32, r: f32, dmg: f32) {
        self.explode(x, y, r, dmg);
    }

    /// Quem está nesta área e este golpe ainda não pegou.
    fn reached(&self, area: impl Fn(&Fighter) -> bool) -> Vec<usize> {
        let struck = self.boss.as_ref().map_or(0, |b| b.struck);
        let free = |(i, f): &(usize, &Fighter)| f.alive && f.hp > 0 && f.gulp.is_none() && struck >> i & 1 == 0 && area(f);
        self.fighters.iter().enumerate().filter(free).map(|(i, _)| i).collect()
    }

    /// Joga longe e machuca, uma vez só por golpe.
    fn toss(&mut self, i: usize, v: (f32, f32), dmg: i32) {
        if let Some(b) = &mut self.boss {
            if b.struck >> i & 1 == 1 {
                return;
            }
            b.struck |= 1 << i;
        }
        let f = &mut self.fighters[i];
        (f.vx, f.vy, f.grounded, f.walking) = (v.0, v.1, false, false);
        self.hurt(i, self.fist(dmg as f32) as i32);
    }

    /// Quanto ele bate, na dificuldade desta partida.
    fn fist(&self, dmg: f32) -> f32 {
        (dmg * self.boss.as_ref().map_or(1.0, |b| super::FIST[b.level as usize] * if b.angry() { super::FURY } else { 1.0 })).round()
    }

    /// Ninguém fica na boca dela.
    pub(super) fn free_swallowed(&mut self) {
        self.fighters.iter_mut().filter(|f| f.gulp == Some(Gulp::Belly)).for_each(|f| f.gulp = None);
    }

    /// Para que lado está a turma: o meio dos vivos.
    fn crowd_x(&self) -> f32 {
        let alive: Vec<f32> = self.fighters.iter().filter(|f| f.alive).map(|f| f.x).collect();
        alive.iter().sum::<f32>() / alive.len().max(1) as f32
    }

    /// O ponto do trilho mais perto da coluna `x` em que o palhaço pode parar: no alto, no plano e de
    /// cabeça para cima.
    pub(super) fn station(&self, x: f32) -> Option<i32> {
        let far = |i: &i32| (self.world.land.rail.dots[*i as usize].0 as f32 - x).abs() as i32;
        self.stations().into_iter().min_by_key(far)
    }

    fn stations(&self) -> Vec<i32> {
        let land = &self.world.land;
        let ground = land.h as f32 - 130.0;
        let w = land.w as f32;
        let ok = |i: &i32| land.rail.car(*i).is_some_and(|c| c.uy < -0.9 && c.y < ground && c.y > 130.0 && (60.0..w - 60.0).contains(&c.x));
        (0..land.rail.dots.len() as i32).step_by(8).filter(ok).collect()
    }

    /// Escolhe o próximo golpe e marca onde vai ser. Primeiro em quem ainda joga antes dele: esses
    /// podem sair; depois, em quem tem mais vida.
    pub(in crate::war) fn scheme(&mut self) {
        let Some(mut b) = self.boss.take() else { return };
        self.boss = Some(b.clone());
        let mut prey = self.upcoming();
        let mut rest: Vec<usize> = (0..self.fighters.len()).filter(|i| self.fighters[*i].alive && !prey.contains(i)).collect();
        rest.sort_by_key(|&i| -self.fighters[i].hp);
        if prey.len() > 1 && self.rng.chance(0.5) {
            prey.swap(0, 1);
        }
        prey.extend(rest);
        let at = |i: usize| chest(&self.fighters[prey[i % prey.len()]]);
        if prey.is_empty() {
            return;
        }
        let first = at(0);
        let hard = usize::from(b.level == Level::Hard);
        let easy = usize::from(b.level == Level::Easy);
        let angry = b.angry();
        let close = prey.iter().any(|&i| dist(chest(&self.fighters[i]), b.heart()) < LAUGH * 0.85);
        let level = (first.0 - b.x).abs();
        let can: Vec<Act> = match b.kind {
            Kind::Cobra => vec![Act::Bite, Act::Venom, Act::Dive],
            Kind::Clown => [Act::Train, Act::Balloons].into_iter().chain(close.then_some(Act::Laugh)).collect(),
            Kind::Giant => [Act::Leap, Act::Throw].into_iter().chain((60.0..SWIPE).contains(&level).then_some(Act::Swipe)).collect(),
        };
        // não repete o de antes
        let can: Vec<Act> = can.into_iter().filter(|a| *a != b.plan || self.turn == 1).collect();
        b.plan = can[dice(&mut self.rng, can.len())];
        let count = match b.plan {
            Act::Bite => 2 - easy + usize::from(angry),
            Act::Venom => 3 + hard - easy + 2 * usize::from(angry),
            Act::Balloons => 3 + hard - easy + 2 * usize::from(angry),
            Act::Throw => 2 + hard - easy + usize::from(angry),
            _ => 1,
        }
        .min(MAX_MARKS);
        let (w, h) = (self.world.land.w as f32, self.world.land.h as f32);
        let q = |v: f32| (v * 10.0).round() / 10.0;
        let alive = prey.len();
        let mut marks: Vec<(f32, f32)> = (0..count)
            .map(|i| {
                let (x, y) = at(i);
                // acabou a gente: fecha a saída de quem já está marcado
                let round = (i / alive) as f32;
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                (q(clamp(x + side * round * 44.0, 20.0, w - 20.0)), q(clamp(y, 20.0, h - 30.0)))
            })
            .collect();
        match b.plan {
            Act::Train => {
                let here = b.leg.1;
                let dots = &self.world.land.rail.dots;
                // o trecho que passa mais perto de alguém, de preferência por cima dele
                let score = |to: &i32| {
                    let (a, z) = (here.min(*to), here.max(*to));
                    let near = |f: &Fighter| (a..=z).step_by(6).map(|i| dist(chest(f), (dots[i as usize].0 as f32, dots[i as usize].1 as f32 - 6.0))).fold(300.0, f32::min);
                    super::super::toil(((z - a) as usize / 6 * prey.len()) as u32 / 2);
                    prey.iter().map(|&i| near(&self.fighters[i])).sum::<f32>() as i32
                };
                let to = self.stations().into_iter().step_by(4).filter(|i| RIDE.contains(&(i - here).abs())).min_by_key(score).unwrap_or(here);
                b.leg = (here, to);
                marks = dots.get(to as usize).map(|d| (d.0 as f32, d.1 as f32)).into_iter().collect();
            }
            Act::Laugh => marks.clear(),
            Act::Dive => marks[0].0 = clamp(marks[0].0, 45.0, w - 45.0),
            Act::Leap => marks[0] = (clamp(first.0, 75.0, w - 75.0), b.y),
            Act::Swipe => {
                b.dir = if first.0 < b.x { -1.0 } else { 1.0 };
                marks[0] = (clamp(b.x + b.dir * SWIPE, 6.0, w - 6.0), q(first.1));
            }
            _ => {}
        }
        b.marks = marks;
        self.boss = Some(b);
        self.embody();
    }

    /// O chefe marcou este lugar? (O robô sai de perto.)
    pub(in crate::war) fn marked(&self, x: f32, y: f32) -> bool {
        matches!(self.phase, Phase::Turn { .. }) && self.foe().is_some_and(|b| b.act.is_none() && b.hp > 0 && b.threat(self, x, y))
    }
}

impl Boss {
    /// A ponta da pata na patada.
    pub fn paw(&self) -> Option<(f32, f32)> {
        let Some((Act::Swipe, age)) = self.act else { return None };
        let mark = *self.marks.first()?;
        let from = (self.x + self.dir * 60.0, self.y - 80.0);
        Some(match age {
            0..=699 => {
                let t = ease(part(age, 100, 600));
                (self.x + self.dir * (60.0 - 50.0 * t), from.1 + (mark.1 - from.1) * t)
            }
            700..=1299 => (self.x + self.dir * 10.0 + (mark.0 - self.x - self.dir * 10.0) * part(age, 700, 600).powf(1.4), mark.1),
            _ => {
                let t = ease(part(age, 1300, 600));
                (mark.0 + (from.0 - mark.0) * t, mark.1 + (from.1 - mark.1) * t)
            }
        })
    }
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}
