//! O Chefão em Dupla: os dois times do mesmo lado contra um bicho enorme. Joga um time, joga o outro, e
//! aí é a vez dele. O que ele vai fazer fica marcado no mapa com uma rodada de antecedência.
//!
//! O ataque é uma conta só do que está marcado e de há quanto tempo começou (`acts`): não vira tiro no
//! ar, então cabe no pacote da rede e atravessa a terra. Assim não existe buraco que esconda ninguém nem
//! parede que segure o chefe; onde ele para, a terra é que sai (`make_room`).

mod acts;
#[cfg(test)]
mod tests;

pub use acts::{Act, LAUGH, MAX_MARKS, PAW, SQUASH};

use super::{Fighter, Fx, Level, Phase, Rules, Thing, Twist, War, World, STEP_MS, TALL};
use crate::geom::clamp;
use crate::rng::Rng;
use crate::warmap::{self, Map, Spot};

/// Vida do chefe para cada Clawd em campo, no Fácil, no Normal e no Difícil.
const HP: [[i32; 3]; 3] = [[126, 150, 182], [61, 80, 90], [96, 118, 128]];
/// E quanto ele bate em cada uma.
const FIST: [f32; 3] = [0.85, 1.0, 1.25];
/// Com esta parte da vida (em centésimos) ele fica bravo.
const RAGE: i32 = 35;
/// E bravo, bate isto a mais.
const FURY: f32 = 1.15;
/// O ponto fraco dói isto a mais.
const SORE: f32 = 1.5;
/// Quanto valem os estouros seguintes da mesma vez: bicho grande leva todos os pedaços de uma bomba, e a
/// estátua estoura várias vezes atravessando ele. Tudo junto, uma vez e meia o primeiro.
const AGAIN: [f32; 5] = [1.0, 0.3, 0.15, 0.05, 0.0];
/// Da ponta do tiro até a pele, para a conta da explosão.
const SKIN: f32 = 4.0;
/// Quanto um empurrão entorta o que ele marcou.
const NUDGE: f32 = 45.0;
/// O time dele, nas contas de quem é inimigo de quem.
pub(super) const THEM: usize = 2;

/// Os três chefes, cada um no seu mapa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Cobra,
    Clown,
    Giant,
}

pub const BOSSES: [Kind; 3] = [Kind::Cobra, Kind::Clown, Kind::Giant];

impl Kind {
    pub fn code(self) -> usize {
        self as usize
    }

    pub fn from_code(n: u64) -> Option<Kind> {
        BOSSES.get(usize::try_from(n).ok()?).copied()
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Cobra => "Cobra gigante",
            Kind::Clown => "Palhaço do trem",
            Kind::Giant => "Clawd gigante",
        }
    }

    pub fn map(self) -> Map {
        match self {
            Kind::Cobra => Map::Jungle,
            Kind::Clown => Map::Park,
            Kind::Giant => Map::Office,
        }
    }

    /// Onde bater, para o começo do jogo e o painel.
    pub fn tip(self) -> &'static str {
        match self {
            Kind::Cobra => "a cabeça dói mais quando ela abre a boca",
            Kind::Clown => "mire no nariz vermelho",
            Kind::Giant => "ele fica tonto depois do pulão: aproveite",
        }
    }
}

/// Um pedaço do corpo do chefe: um círculo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    /// Aqui dói mais.
    pub weak: bool,
}

#[derive(Clone, Debug)]
pub struct Boss {
    pub kind: Kind,
    pub level: Level,
    pub hp: i32,
    pub full: i32,
    /// O meio da cabeça da cobra, a roda do vagão do palhaço, os pés do Clawd gigante.
    pub x: f32,
    pub y: f32,
    pub dir: f32,
    /// O que ele faz na vez dele, e onde.
    pub plan: Act,
    pub marks: Vec<(f32, f32)>,
    /// O pedaço do trilho que o palhaço vai correr: de que ponto a que ponto.
    pub leg: (i32, i32),
    /// O que está fazendo agora, e há quanto tempo (ms).
    pub act: Option<(Act, u64)>,
    pub hurt_until: u64,
    /// Por mais quantas vezes dele o veneno tira vida.
    pub poison: u8,
    /// Tonto até a próxima vez dele.
    pub dizzy: bool,
    /// Já caiu de vez.
    pub gone: bool,
    /// Turno em que ele já fez a parte dele.
    done: u32,
    /// Quantos estouros levou nesta vez.
    blows: u8,
    /// Quem este ataque já pegou, um bit para cada Clawd.
    struck: u16,
    /// Quantas marcas deste ataque já caíram.
    fell: usize,
    from: (f32, f32),
}

impl Boss {
    /// Pouca vida: faz mais coisa de uma vez.
    pub fn angry(&self) -> bool {
        self.hp > 0 && self.hp * 100 <= self.full * RAGE
    }

    /// De boca aberta, quando o próximo é o veneno (ou bravo, sempre).
    pub fn gaping(&self) -> bool {
        self.kind == Kind::Cobra && (self.plan == Act::Venom || self.angry())
    }

    /// O corpo parado, para os tiros. O ponto fraco vem primeiro.
    fn parts(&self) -> Vec<Part> {
        if self.gone {
            return Vec::new();
        }
        let (x, y, d) = (self.x, self.y, self.dir);
        let part = |x, y, r, weak| Part { x, y, r, weak };
        match self.kind {
            Kind::Cobra => {
                let mut all = vec![part(x + d * 5.0, y, 19.0, self.gaping())];
                all.extend(NECK.map(|(dx, dy)| part(x - d * dx, y + dy, 13.0, false)));
                all
            }
            Kind::Clown => vec![part(x + d * 16.0, y - 60.0, 8.0, true), part(x, y - 62.0, 18.0, false), part(x, y - 32.0, 17.0, false), part(x, y - 12.0, 15.0, false)],
            Kind::Giant => [-42.0, 0.0, 42.0].map(|dx| part(x + dx, y - 42.0, 26.0, self.dizzy)).to_vec(),
        }
    }

    /// Onde a marca, o alvo do robô e o número do dano ficam: o meio do que dá para ver.
    pub fn heart(&self) -> (f32, f32) {
        match self.kind {
            Kind::Cobra => (self.x, self.y),
            Kind::Clown => (self.x, self.y - 48.0),
            Kind::Giant => (self.x, self.y - 42.0),
        }
    }
}

/// O pescoço da cobra, da cabeça para baixo (para trás e para baixo).
pub const NECK: [(f32, f32); 4] = [(4.0, 27.0), (9.0, 51.0), (6.0, 75.0), (0.0, 99.0)];

/// Quanto uma explosão pega no chefe: a força (0 a 1) e se foi no ponto fraco. Conta só o pedaço mais
/// perto: ser grande não faz doer duas vezes.
pub(super) fn graze(bulk: &[Part], x: f32, y: f32, r: f32) -> Option<(f32, bool)> {
    let off = |p: &Part| ((p.x - x).hypot(p.y - y) - p.r).max(0.0);
    let near = bulk.iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
    let (d, reach) = (off(near) + SKIN, r * 1.7);
    (d < reach).then(|| (clamp(1.25 * (1.0 - d / reach), 0.0, 1.0), near.weak))
}

impl World {
    /// (x, y) encosta no chefe?
    pub(super) fn bumps(&self, x: f32, y: f32) -> bool {
        self.bulk.iter().any(|p| (p.x - x).powi(2) + (p.y - y).powi(2) <= (p.r + 1.0).powi(2))
    }
}

impl War {
    /// Guerra contra um chefe, no mapa dele. Tudo sai da semente, como nas outras.
    pub fn with_boss(kind: Kind, level: Level, seed: u64, mut rules: Rules) -> War {
        // sem o outro time, a regra do rei não quer dizer nada
        if rules.twist() == Twist::King {
            rules.set(5, 0);
        }
        War::against(kind.map(), warmap::generate(kind.map(), seed), seed, rules, Some((kind, level)))
    }

    /// Põe o chefe no lugar dele, antes de os times nascerem.
    pub(super) fn wake_boss(&mut self, kind: Kind, level: Level) {
        let full = HP[kind.code()][level as usize] * 2 * self.rules.team() as i32;
        let land = &self.world.land;
        let (w, h) = (land.w as f32, land.h as f32);
        let mut leg = (0, 0);
        let (x, y) = match kind {
            // na água entre a pirâmide e a árvore
            Kind::Cobra => (self.mirror(745.0), h - 250.0),
            Kind::Clown => {
                let at = self.station(self.mirror(960.0)).unwrap_or(0);
                leg = (at, at);
                land.rail.dots.get(at as usize).map_or((w / 2.0, h / 2.0), |d| (d.0 as f32, d.1 as f32))
            }
            Kind::Giant => (w / 2.0, h - warmap::SEA as f32 - 4.0),
        };
        self.boss = Some(Boss {
            kind,
            level,
            hp: full,
            full,
            x,
            y,
            dir: if x < w / 2.0 { 1.0 } else { -1.0 },
            plan: Act::Laugh,
            marks: Vec::new(),
            leg,
            act: None,
            hurt_until: 0,
            poison: 0,
            dizzy: false,
            gone: false,
            done: 0,
            blows: 0,
            struck: 0,
            fell: 0,
            from: (x, y),
        });
        self.make_room();
    }

    /// Selva e Parque às vezes saem espelhados: a mesma coluna do desenho, do lado certo.
    fn mirror(&self, x: f32) -> f32 {
        let land = &self.world.land;
        let w = land.w as f32;
        let flip = match self.map {
            Map::Jungle => land.spot(Spot::Idol).is_some_and(|(x, _)| x as f32 > w / 2.0),
            _ => land.rail.dots.first().zip(land.rail.dots.last()).is_some_and(|(a, b)| b.0 < a.0),
        };
        if flip { w - x } else { x }
    }

    /// O pedaço do mapa em que os times nascem. Sem chefe, quase todo.
    pub(super) fn arena(&self) -> (f32, f32) {
        let w = self.world.land.w as f32;
        let (a, b) = match self.boss.as_ref().map(|b| b.kind) {
            Some(Kind::Cobra) => (self.mirror(330.0), self.mirror(1200.0)),
            Some(Kind::Clown) => (self.mirror(520.0), self.mirror(1420.0)),
            _ => (w * 0.05, w * 0.95),
        };
        (a.min(b), a.max(b))
    }

    /// O chefe em pé (ou quase).
    pub fn foe(&self) -> Option<&Boss> {
        self.boss.as_ref().filter(|b| !b.gone)
    }

    /// Quem é deste time (`a`) quer acertar quem é daquele (`b`)?
    pub(super) fn rival(&self, a: usize, b: usize) -> bool {
        if self.boss.is_some() { (a == THEM) != (b == THEM) } else { a != b }
    }

    /// Em quem o time `team` atira: o outro time ou, com chefe, os pedaços dele.
    pub(super) fn foes(&self, team: usize) -> impl Iterator<Item = &Fighter> + '_ {
        self.fighters.iter().chain(&self.dummies).filter(move |f| f.alive && self.rival(team, f.team))
    }

    /// Refaz o corpo do chefe para os tiros e para o robô mirar.
    pub(crate) fn embody(&mut self) {
        let Some(b) = &self.boss else { return };
        self.world.bulk = b.parts();
        let (hp, name) = (b.hp, String::new());
        let body = |p: &Part| Fighter { team: THEM, name: name.clone(), x: p.x, y: p.y + TALL as f32 / 2.0, hp, alive: hp > 0, grounded: true, ..Fighter::default() };
        self.dummies = self.world.bulk.iter().map(body).collect();
    }

    /// Onde ele para, a terra sai: tiro nenhum fica preso numa casca em volta dele.
    pub(super) fn make_room(&mut self) {
        self.embody();
        for p in self.world.bulk.clone() {
            let r = p.r.ceil() + 2.0;
            let (x, y, n) = (p.x.round(), p.y.round(), r as i32);
            let full = (-n..=n).any(|dy| (-n..=n).any(|dx| dx * dx + dy * dy < (n - 1) * (n - 1) && self.world.land.at(x as i32 + dx, y as i32 + dy)));
            if full {
                self.dig(x, y, r);
            }
        }
    }

    /// Uma explosão perto do chefe. Enquanto ele faz a parte dele, nada pega.
    pub(super) fn scorch(&mut self, x: f32, y: f32, r: f32, dmg: f32) {
        if self.boss.as_ref().is_none_or(|b| b.act.is_some()) {
            return;
        }
        let Some((force, weak)) = graze(&self.world.bulk, x, y, r) else { return };
        let Some(b) = &mut self.boss else { return };
        let worth = AGAIN[(b.blows as usize).min(AGAIN.len() - 1)];
        b.blows = b.blows.saturating_add(1);
        self.wound((dmg * force * worth).round() as i32, weak);
    }

    /// Tira vida do chefe.
    pub(super) fn wound(&mut self, dmg: i32, weak: bool) {
        let now = self.now;
        let Some(b) = self.boss.as_mut().filter(|b| b.hp > 0) else { return };
        let dmg = if weak { (dmg as f32 * SORE).round() as i32 } else { dmg };
        if dmg <= 0 {
            return;
        }
        let lost = dmg.min(b.hp);
        b.hp -= lost;
        b.hurt_until = now + 700;
        let (x, y) = b.heart();
        self.effect(Fx::Damage(dmg), x, y - 26.0);
        self.drain(THEM, lost);
        self.embody();
    }

    /// Um empurrão: ele não sai do lugar, mas o que ele marcou entorta. `false`: longe demais.
    pub(super) fn jostle(&mut self, dmg: f32) -> bool {
        let me = self.acting();
        let ((x, y), dir) = (me.center(), me.dir);
        if !(0..18).step_by(2).any(|d| self.world.bumps(x + dir * d as f32, y)) {
            return false;
        }
        let w = self.world.land.w as f32;
        self.wound(dmg as i32, false);
        if let Some(b) = &mut self.boss {
            b.marks.iter_mut().for_each(|m| m.0 = clamp(m.0 + dir * NUDGE, 20.0, w - 20.0));
        }
        true
    }

    /// A nuvem de fedor chegou nele?
    pub(super) fn stink_boss(&mut self, x: f32, y: f32, r: f32, dmg: f32, turns: u8) {
        if graze(&self.world.bulk, x, y, r).is_none() {
            return;
        }
        self.scorch(x, y, r, dmg);
        if let Some(b) = &mut self.boss {
            b.poison = turns;
        }
    }

    /// A vez dele, depois dos dois times. `true`: começou alguma coisa, espera acabar.
    pub(super) fn boss_turn(&mut self) -> bool {
        let anyone = self.alive(0) + self.alive(1) > 0;
        let turn = self.turn;
        let Some(b) = self.boss.as_mut().filter(|b| !b.gone) else { return false };
        if b.hp <= 0 {
            b.act = Some((Act::Fall, 0));
        } else if !anyone || !turn.is_multiple_of(2) || b.done == turn {
            return false;
        } else {
            b.done = turn;
            (b.struck, b.fell, b.dizzy, b.from) = (0, 0, false, (b.x, b.y));
            b.act = Some((b.plan, 0));
            if b.poison > 0 {
                b.poison -= 1;
                let lost = (POISON * b.full / 600).max(POISON).min(b.hp - 1);
                b.hp -= lost;
                let (x, y) = b.heart();
                if lost > 0 {
                    self.effect(Fx::Damage(lost), x, y - 26.0);
                }
            }
        }
        self.embody();
        self.retreat = 0;
        self.phase = Phase::Flying;
        true
    }

    /// Ele ainda está fazendo a parte dele?
    pub fn boss_busy(&self) -> bool {
        self.boss.as_ref().is_some_and(|b| b.act.is_some())
    }

    /// Um passo do que ele está fazendo.
    pub(super) fn move_boss(&mut self) {
        let Some((act, age)) = self.boss.as_ref().and_then(|b| b.act) else { return };
        let age = age + STEP_MS;
        self.perform(act, age);
        let Some(b) = &mut self.boss else { return };
        if age < b.span(act) {
            b.act = Some((act, age));
            return;
        }
        b.act = None;
        if act == Act::Fall {
            b.gone = true;
            b.marks.clear();
            self.embody();
            return;
        }
        b.dizzy = act == Act::Leap;
        self.free_swallowed();
        self.make_room();
        self.trample();
        self.scheme();
    }

    /// Mina ou barril embaixo dele: estoura, e nessa ele também leva.
    fn trample(&mut self) {
        while let Some(i) = self.props.iter().position(|p| matches!(p.thing, Thing::Mine | Thing::Barrel) && self.world.bulk.iter().any(|b| (b.x - p.x).hypot(b.y - p.y + 3.0) < b.r + 9.0)) {
            let p = self.props.remove(i);
            let (r, dmg) = p.thing.blast();
            self.explode(p.x, p.y - 3.0, r, dmg);
        }
    }

    /// Uma vez de alguém começou: os estouros voltam a valer inteiros.
    pub(super) fn boss_rests(&mut self) {
        if let Some(b) = &mut self.boss {
            b.blows = 0;
        }
    }

    /// Quem joga nas duas próximas vezes: são eles que ainda podem sair de onde ele marcou.
    pub(super) fn upcoming(&self) -> Vec<usize> {
        let size = self.rules.team();
        let first = if self.turn == 1 { self.acting().team } else { 1 - self.acting().team };
        let pick = |team: usize| {
            if self.turn == 1 && team == first {
                return Some(self.active);
            }
            (0..size).map(|i| team * size + (self.next[team] + i) % size).find(|&i| self.fighters[i].alive)
        };
        [first, 1 - first].into_iter().filter_map(pick).collect()
    }

    /// Não sobrou em quem o time de quem joga atirar?
    pub(super) fn beaten(&self) -> bool {
        self.boss.as_ref().map_or_else(|| self.team_hp(1 - self.acting().team) == 0, |b| b.hp <= 0)
    }

    /// Já dá para saber que acabou (e o mapa não precisa aprontar mais nada)?
    pub(super) fn decided(&self) -> bool {
        let left = [self.alive(0), self.alive(1)];
        self.boss.as_ref().map_or_else(|| left.contains(&0), |b| b.hp <= 0 || left == [0, 0])
    }

    /// Como acabou a guerra contra o chefe, se acabou.
    pub(super) fn verdict(&self) -> Option<Option<usize>> {
        let gone = self.boss.as_ref()?.gone;
        (gone || self.alive(0) + self.alive(1) == 0).then_some(gone.then_some(0))
    }

    /// Ganhou quem? Com chefe, os dois times ganham juntos.
    pub fn won(&self, team: usize) -> bool {
        matches!(self.phase, Phase::Over { winner: Some(w), .. } if w == team || self.boss.is_some())
    }

    /// Só na mesma máquina: assume o jogo que vinha pela rede (o colega caiu no meio).
    pub fn adopt(&mut self) {
        self.tally = super::Tally::start(self);
        self.tally.told = true;
        self.wild.done = self.turn;
        if let Some(b) = self.boss.as_mut() {
            (b.done, b.struck, b.from) = (if b.act.is_some() { self.turn } else { self.turn - 1 }, u16::MAX, (b.x, b.y));
            b.fell = b.act.map_or(0, |(act, age)| (0..b.marks.len()).filter(|&i| age >= b.lands(act, i)).count());
        }
        let size = self.rules.team();
        self.next[self.acting().team] = (self.active % size + 1) % size;
        self.stand();
        self.embody();
    }
}

/// Quanto o veneno tira dele por vez, com 600 de vida (com mais, tira mais).
const POISON: i32 = 10;

/// Para o sorteio dos golpes sair igual nos dois lados, sem mexer no resto do jogo.
fn dice(rng: &mut Rng, n: usize) -> usize {
    ((rng.next() * n as f32) as usize).min(n.saturating_sub(1))
}

fn chest(f: &Fighter) -> (f32, f32) {
    f.center()
}
