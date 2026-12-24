//! O Clawd na invasão: escolhe em quem bater, vai atrás (correndo ou pulando pelas janelas), usa os
//! golpes que já sabe, desvia do que vê chegando e cansa se apanhar demais. Cair em cima de uma
//! criatura também vale, inclusive arremessado por você.

use super::critter::{Critter, Mood, On};
use super::draw::What;
use super::{touching, Event, Kind, Mark, Prey};
use crate::behavior::{self, Action};
use crate::rng::Rng;
use crate::sim::{Desktop, Sim};

pub const MAX_HP: f32 = 100.0;
/// Quanto recupera entre uma onda e outra.
const BREATH: f32 = 15.0;
/// Depois de apanhar, um tempinho sem poder apanhar de novo.
const SAFE_MS: u64 = 1300;
/// Até onde cada golpe alcança, do meio dele até a borda dela (pixels do sprite).
const PUNCH: f32 = 15.0;
const LASER: f32 = 46.0;
/// Uma pisada (ou ele arremessado) vale por tudo isto.
const STOMP: i32 = 2;

#[derive(Clone, Copy, Debug)]
struct Strike {
    at: u64,
    /// Acaba a animação e ele pode fazer outra coisa.
    end: u64,
    reach: f32,
    damage: i32,
    /// Pega dos dois lados (o tornado), ou só na frente.
    around: bool,
    /// Pega quem está por cima da cabeça.
    up: bool,
    landed: bool,
}

pub(super) struct Hero {
    pub hp: f32,
    /// De onde veio a última pancada.
    pub hit_from: f32,
    /// Onde ele está (para o que volta voando até ele).
    pub at: (f32, f32),
    pub(super) safe_until: u64,
    pub(super) next_at: u64,
    strike: Option<Strike>,
    /// Já decidiu o que fazer com este ataque do rei (o número da marca no chão).
    judged: u32,
    shout_at: u64,
}

impl Hero {
    pub fn new(now: u64) -> Hero {
        Hero { hp: MAX_HP, hit_from: 0.0, at: (0.0, 0.0), safe_until: now, next_at: now, strike: None, judged: 0, shout_at: 0 }
    }

    /// Dá para bater nele agora: não está no colo do mouse nem piscando da última.
    pub fn open(&self, sim: &Sim, now: u64) -> bool {
        now >= self.safe_until && !sim.dragging()
    }

    pub fn breathe(&mut self) {
        self.hp = (self.hp + BREATH).min(MAX_HP);
    }

    /// Bateram nele, vindo de `from`.
    pub fn take(&mut self, sim: &mut Sim, damage: f32, from: f32, rng: &mut Rng, now: u64, events: &mut Vec<Event>) {
        if !self.open(sim, now) || self.hp <= 0.0 {
            return;
        }
        self.safe_until = now + SAFE_MS;
        if matches!(sim.action(), Action::Block | Action::Duck) {
            sim.chat(if sim.action() == Action::Block { "defendi!" } else { "errou!" }, now);
            return;
        }
        self.hp = (self.hp - damage).max(0.0);
        self.hit_from = from;
        self.strike = None;
        self.next_at = now + 450;
        events.push(Event::Hurt);
        if self.hp <= 0.0 {
            return;
        }
        let away = if sim.center() >= from { 1.0 } else { -1.0 };
        if damage > 15.0 {
            // essa foi forte: sai voando
            sim.knock(away * 0.15 * sim.scale, -0.26 * sim.scale, now);
        } else if !behavior::airborne(sim.action()) {
            sim.face_toward(from);
            sim.act(Action::Hurt, now);
        }
        if rng.chance(0.4) {
            sim.chat(["ai!", "ei!", "essa doeu!", "seus pestinhas!"][(rng.next() * 3.99) as usize], now);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, sim: &mut Sim, foes: &mut [Critter], marks: &[Mark], king: bool, d: &impl Desktop, rng: &mut Rng, now: u64, events: &mut Vec<Event>) {
        self.at = (sim.center(), sim.feet - sim.size().1 * 0.4);
        if sim.dragging() || self.hp <= 0.0 {
            self.strike = None;
            return;
        }
        if behavior::airborne(sim.action()) {
            self.strike = None;
            self.stomp(sim, foes, now, events);
            return;
        }
        if self.swing(sim, foes, now, events) || sim.action() == Action::Hurt {
            return;
        }
        if self.dodge(sim, foes, marks, d, rng, now) {
            return;
        }
        let moving = behavior::stride(sim.action()).is_some();
        if now < self.next_at || !(sim.settled() || moving) || matches!(sim.action(), Action::Block | Action::Duck) {
            return;
        }
        let Some(foe) = self.pick(sim, foes) else {
            if moving {
                sim.act(Action::Guard, now);
            }
            return;
        };
        let close = foes.iter().filter(|c| c.alive() && self.gap(sim, c) < PUNCH * sim.scale && (c.y - sim.feet).abs() < 6.0 * sim.scale).count();
        self.engage(sim, foe, close, king, d, rng, now);
    }

    /// Do meio dele até a beirada mais perto da criatura, em pixels de tela.
    fn gap(&self, sim: &Sim, c: &Critter) -> f32 {
        let b = c.body(sim.scale);
        (sim.center().clamp(b.left, b.right) - sim.center()).abs()
    }

    /// O golpe em andamento: acerta no meio da animação. Devolve se ainda está nele.
    fn swing(&mut self, sim: &Sim, foes: &mut [Critter], now: u64, events: &mut Vec<Event>) -> bool {
        let Some(mut st) = self.strike else { return false };
        if now >= st.at && !st.landed {
            st.landed = true;
            let s = sim.scale;
            let (x, dir) = (sim.center(), sim.facing as f32);
            for c in foes.iter_mut().filter(|c| c.alive() && c.hp > 0) {
                let b = c.body(s);
                let ahead = st.around || (c.x - x) * dir > -4.0 * s;
                let high = sim.feet - if st.up { 27.0 } else { 13.0 } * s;
                if ahead && self.gap(sim, c) <= st.reach * s && b.bottom > high && b.top < sim.feet && c.strike(st.damage, (c.x - x).signum(), s, now) {
                    events.push(Event::Struck { click: None });
                }
            }
        }
        self.strike = (now < st.end).then_some(st);
        self.strike.is_some()
    }

    /// Caindo ou passando por cima: pisa em quem estiver embaixo.
    fn stomp(&mut self, sim: &Sim, foes: &mut [Critter], now: u64, events: &mut Vec<Event>) {
        if sim.action() == Action::Leap && sim.action_age(now) < behavior::CROUCH_MS + 90 {
            return;
        }
        let body = Prey::of(sim, true).body();
        for c in foes.iter_mut().filter(|c| c.alive() && c.hp > 0) {
            if touching(&body, &c.body(sim.scale)) && c.strike(STOMP, (c.x - sim.center()).signum(), sim.scale, now) {
                // quem pisa não leva o troco no mesmo quadro
                self.safe_until = self.safe_until.max(now + 350);
                events.push(Event::Struck { click: None });
            }
        }
    }

    /// Viu o ataque chegando: sai de baixo do pisão, levanta o escudo ou agacha. Às vezes não vê.
    fn dodge(&mut self, sim: &mut Sim, foes: &[Critter], marks: &[Mark], d: &impl Desktop, rng: &mut Rng, now: u64) -> bool {
        let s = sim.scale;
        if let Some(m) = marks.iter().find(|m| m.what == What::Shadow && (m.y - sim.feet).abs() < 3.0 * s) {
            let reach = (super::king::REACH + 12.0) * s;
            let under = (m.x - sim.center()).abs() < reach;
            if under && self.judged != m.id && now > m.born + 350 {
                self.judged = m.id;
                if rng.chance(0.72) {
                    let area = d.work_area(sim.center(), sim.feet - 2.0);
                    // para o lado de fora, se couber; senão passa por baixo dele
                    let out = if sim.center() >= m.x { 1.0 } else { -1.0 };
                    let fits = |dir: f32| m.x + dir * reach > area.left + 8.0 * s && m.x + dir * reach < area.right - 8.0 * s;
                    let dir = if fits(out) { out } else { -out };
                    sim.flee_to(d, m.x + dir * (reach + 4.0 * s) - sim.size().0 / 2.0, now);
                    sim.chat("sai de baixo!", now);
                    self.strike = None;
                    self.next_at = m.until;
                    return true;
                }
            }
            return under && now < self.next_at;
        }
        if now < self.next_at || !sim.settled() || matches!(sim.action(), Action::Block | Action::Duck) {
            return false;
        }
        // bote ou rasante vindo para cima dele
        let coming = foes.iter().find(|c| c.kind != Kind::King && c.on == On::Air && matches!(c.mood, Mood::Jump | Mood::Dive) && c.vx.abs() + (c.mood == Mood::Dive) as u8 as f32 > 0.0 && (c.x - sim.center()).abs() < 26.0 * s && c.y < sim.feet - 4.0 * s && self.judged != c.id | (c.turns << 16));
        if let Some(c) = coming {
            self.judged = c.id | (c.turns << 16);
            if rng.chance(0.4) {
                sim.face_toward(c.x);
                sim.act(if rng.chance(0.5) { Action::Block } else { Action::Duck }, now);
                self.next_at = now + 520;
                return true;
            }
        }
        false
    }

    /// Em quem bater: o mais perto, com uma queda por ladrão carregado e por quem está tonto.
    fn pick<'a>(&self, sim: &Sim, foes: &'a [Critter]) -> Option<&'a Critter> {
        let s = sim.scale;
        let cost = |c: &Critter| {
            let mut v = (c.x - sim.center()).abs() + 1.6 * (c.y - sim.feet).abs();
            if c.loot.is_some() {
                v -= 170.0 * s;
            }
            if c.mood == Mood::Daze {
                v -= 30.0 * s;
            }
            v
        };
        foes.iter().filter(|c| c.alive() && c.hp > 0 && c.mood != Mood::Rise).min_by(|a, b| cost(a).total_cmp(&cost(b)))
    }

    #[allow(clippy::too_many_arguments)]
    fn engage(&mut self, sim: &mut Sim, foe: &Critter, close: usize, king: bool, d: &impl Desktop, rng: &mut Rng, now: u64) {
        let s = sim.scale;
        let (w, _) = sim.size();
        let gap = self.gap(sim, foe);
        let up = sim.feet - foe.y;
        let body = foe.body(s);
        // o rei veio para cima e ele ficou dentro da gosma: sai para o lado antes de bater
        let inside = (body.right - body.left) / 2.0 + 2.0 * s;
        if foe.kind == Kind::King && foe.on != On::Air && (foe.x - sim.center()).abs() < inside && up.abs() < 3.0 * s {
            let area = d.work_area(sim.center(), sim.feet - 2.0);
            let mut side = if sim.center() <= foe.x { -1.0 } else { 1.0 };
            let there = |side: f32| foe.x + side * (inside + 6.0 * s);
            if there(side) < area.left + w / 2.0 || there(side) > area.right - w / 2.0 {
                side = -side;
            }
            sim.run_to(d, there(side) - w / 2.0, -side as i8, Action::Guard, None, now);
            self.next_at = now + 300;
            return;
        }
        // na mesma altura (ou voando rente): soco nele
        if body.bottom > sim.feet - 10.0 * s && body.top < sim.feet {
            if gap <= PUNCH * s {
                sim.face_toward(foe.x);
                let roll = rng.next();
                let (action, at, ms, damage) = match roll {
                    _ if close > 1 || roll < 0.18 => (Action::Spin, behavior::SPIN_MS * 2 / 5, behavior::SPIN_MS, 2),
                    r if r < 0.6 || king && r < 0.45 => (Action::Punch, behavior::PUNCH_MS * 2 / 5, behavior::PUNCH_MS, 1),
                    _ => (Action::Kick, behavior::KICK_MS / 2, behavior::KICK_MS, 2),
                };
                self.swing_with(sim, action, at, ms, PUNCH + 3.0, damage, now);
                if action == Action::Spin {
                    self.shout(sim, "especial!!", now);
                } else if action == Action::Kick && rng.chance(0.4) {
                    self.shout(sim, "voadora!", now);
                }
                self.next_at = now + ms + 120 + (rng.next() * 260.0) as u64;
                return;
            }
            // de longe, às vezes resolve no laser
            if gap > 22.0 * s && gap <= LASER * s && rng.chance(0.22) {
                sim.face_toward(foe.x);
                self.swing_with(sim, Action::Laser, behavior::LASER_MS / 2, behavior::LASER_MS, LASER, 1, now);
                self.next_at = now + behavior::LASER_MS + 200;
                return;
            }
        } else if up > 0.0 && foe.on == On::Air {
            // voando por cima
            if up <= 19.0 * s && gap <= 9.0 * s {
                sim.face_toward(foe.x);
                self.swing_with(sim, Action::Uppercut, behavior::UPPERCUT_MS / 4, behavior::UPPERCUT_MS, 10.0, 2, now);
                self.next_at = now + behavior::UPPERCUT_MS + 250;
                return;
            }
            if up <= 46.0 * s && gap <= 42.0 * s && rng.chance(0.5) {
                sim.leap_over(d, foe.x + foe.vx * 350.0, foe.y, now);
                self.next_at = now + 500 + (rng.next() * 500.0) as u64;
                return;
            }
        } else if up.abs() > 10.0 * s && foe.mood != Mood::Jump {
            // em outro andar: pula direto em cima dela (na lateral, espera no topo)
            let (x, feet) = match foe.on {
                On::Side(_, r, side) => (if side < 0 { r.left + 9.0 * s } else { r.right - 9.0 * s }, r.top),
                _ => (foe.x, foe.y),
            };
            if (feet - sim.feet).abs() > 3.0 * s && sim.hop_to(d, x - w / 2.0, feet, now) {
                self.next_at = now + 200;
                return;
            }
        }
        // chega perto, do lado em que já está
        let side = if sim.center() <= foe.x { -1.0 } else { 1.0 };
        let half = (body.right - body.left) / 2.0;
        let x = foe.x + side * (half + 8.0 * s) - w / 2.0;
        self.next_at = now + 220;
        if (x - sim.x).abs() < 3.0 * s {
            sim.face_toward(foe.x);
            if behavior::stride(sim.action()).is_some() {
                sim.act(Action::Guard, now);
            }
            return;
        }
        sim.run_to(d, x, -side as i8, Action::Guard, None, now);
        if foe.loot.is_some() && rng.chance(0.1) {
            self.shout(sim, "volta aqui!", now);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn swing_with(&mut self, sim: &mut Sim, action: Action, at: u64, ms: u64, reach: f32, damage: i32, now: u64) {
        sim.act(action, now);
        self.strike = Some(Strike { at: now + at, end: now + ms, reach, damage, around: action == Action::Spin, up: action == Action::Uppercut, landed: false });
    }

    /// Grita o golpe, mas não o tempo todo.
    fn shout(&mut self, sim: &mut Sim, line: &str, now: u64) {
        if now >= self.shout_at {
            self.shout_at = now + 6000;
            sim.chat(line, now);
        }
    }
}
