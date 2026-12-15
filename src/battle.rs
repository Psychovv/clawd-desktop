//! Modo batalha: dois Clawds na mesma tela lutam até um ser nocauteado.
//! O `Battle` é o juiz: aproxima os dois, sorteia os golpes, conta a vida e anuncia o vencedor.
//! Cada um tem 100 de vida; os golpes acertam no meio da animação.

use crate::behavior::{self, Action};
use crate::rng::Rng;
use crate::sim::{Desktop, Sim};

pub const MAX_HP: f32 = 100.0;
/// Até quanto tempo esperar os dois ficarem em posição.
const APPROACH_MS: u64 = 6000;
/// Quanto o nocauteado fica no chão antes de acabar.
const KO_MS: u64 = 3500;
/// Torcida (cliques): cada uma deixa o próximo golpe mais forte.
const CHEER_BONUS: f32 = 4.0;
const MAX_CHEER: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Punch,
    Kick,
    Laser,
    Spin,
}

impl Move {
    fn action(self) -> Action {
        match self {
            Move::Punch => Action::Punch,
            Move::Kick => Action::Kick,
            Move::Laser => Action::Laser,
            Move::Spin => Action::Spin,
        }
    }

    /// Quando o golpe acerta, depois de começar.
    fn impact_ms(self) -> u64 {
        match self {
            Move::Punch => behavior::PUNCH_MS * 2 / 5,
            Move::Kick => behavior::KICK_MS * 3 / 5,
            Move::Laser => behavior::LASER_MS / 2,
            Move::Spin => behavior::SPIN_MS * 3 / 5,
        }
    }

    fn damage(self) -> (f32, f32) {
        match self {
            Move::Punch => (9.0, 14.0),
            Move::Kick => (14.0, 20.0),
            Move::Laser => (11.0, 17.0),
            Move::Spin => (20.0, 27.0),
        }
    }

    fn shout(self) -> &'static str {
        match self {
            Move::Punch => "toma!",
            Move::Kick => "voadora!",
            Move::Laser => "laser!",
            Move::Spin => "especial!!",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Approach { until: u64 },
    Fight,
    /// O perdedor está voando depois do último golpe.
    Flying { loser: usize, until: u64 },
    Ko { loser: usize, until: u64 },
}

struct Strike {
    at: u64,
    attacker: usize,
    mv: Move,
    blocked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    /// 0 = o primeiro lutador, 1 = o segundo.
    Winner(usize),
    /// Interrompida (um sumiu, foi para outro PC…).
    Called,
}

pub struct Battle {
    pub hp: [f32; 2],
    phase: Phase,
    turn: usize,
    next_at: u64,
    strike: Option<Strike>,
    cheer: [u32; 2],
    rng: Rng,
}

/// Os dois lutadores, na ordem (0, 1), como referências separadas.
fn fighter<'a>(a: &'a mut Sim, b: &'a mut Sim, i: usize) -> (&'a mut Sim, &'a mut Sim) {
    if i == 0 {
        (a, b)
    } else {
        (b, a)
    }
}

impl Battle {
    /// Começa: os dois andam um até o outro e ficam em posição de luta.
    pub fn start(a: &mut Sim, b: &mut Sim, d: &impl Desktop, names: (&str, &str), seed: u64, now: u64) -> Battle {
        let (w, _) = a.size();
        let mid = (a.center() + b.center()) / 2.0;
        // perto o bastante para o soco alcançar, sem um entrar no outro
        let half = w * 0.45;
        let a_left = a.center() <= b.center();
        let (ca, cb) = if a_left { (mid - half, mid + half) } else { (mid + half, mid - half) };
        let (fa, fb) = if a_left { (1, -1) } else { (-1, 1) };
        for s in [&mut *a, &mut *b] {
            s.set_fight(true, now);
            s.hp = Some(1.0);
        }
        a.approach(d, ca - w / 2.0, fa, Action::Guard, Some(format!("batalha, {}!", names.1)), now);
        b.approach(d, cb - w / 2.0, fb, Action::Guard, Some("manda ver!".into()), now);
        let mut rng = Rng::new(seed);
        let turn = (rng.next() < 0.5) as usize;
        Battle { hp: [MAX_HP; 2], phase: Phase::Approach { until: now + APPROACH_MS }, turn, next_at: 0, strike: None, cheer: [0; 2], rng }
    }

    /// Torcida para o lutador `i` (clicaram nele).
    pub fn cheer(&mut self, i: usize) {
        self.cheer[i] = (self.cheer[i] + 1).min(MAX_CHEER);
    }

    fn finish(a: &mut Sim, b: &mut Sim, now: u64) {
        a.set_fight(false, now);
        b.set_fight(false, now);
    }

    /// Um quadro da luta. Devolve como acabou, quando acaba.
    pub fn tick(&mut self, a: &mut Sim, b: &mut Sim, now: u64) -> Option<End> {
        // um sumiu (foi para outro PC): se já estava nocauteado, conta como derrota
        if a.is_away() || b.is_away() || a.dragging() || b.dragging() {
            let end = match self.phase {
                Phase::Flying { loser, .. } | Phase::Ko { loser, .. } => End::Winner(1 - loser),
                _ => End::Called,
            };
            Self::finish(a, b, now);
            return Some(end);
        }
        a.hp = Some(self.hp[0] / MAX_HP);
        b.hp = Some(self.hp[1] / MAX_HP);

        match self.phase {
            Phase::Approach { until } => {
                let ready = |s: &Sim| s.action() == Action::Guard;
                if (ready(a) && ready(b)) || now >= until {
                    self.phase = Phase::Fight;
                    self.next_at = now + 700;
                }
            }
            Phase::Fight => {
                if let Some(strike) = self.strike.take_if(|s| now >= s.at) {
                    return self.land(strike, a, b, now);
                }
                if self.strike.is_none() && now >= self.next_at {
                    self.attack(a, b, now);
                }
            }
            Phase::Flying { loser, until } => {
                let (l, w) = fighter(a, b, loser);
                if (!behavior::airborne(l.action()) && l.action() != Action::Land) || now >= until {
                    l.act(Action::Ko, now);
                    w.act(Action::Celebrate, now);
                    w.chat("venci!", now);
                    self.phase = Phase::Ko { loser, until: now + KO_MS };
                }
            }
            Phase::Ko { loser, until } => {
                if now >= until {
                    let (l, _) = fighter(a, b, loser);
                    l.chat("perdi… revanche!", now);
                    Self::finish(a, b, now);
                    return Some(End::Winner(1 - loser));
                }
            }
        }
        None
    }

    fn attack(&mut self, a: &mut Sim, b: &mut Sim, now: u64) {
        let attacker = self.turn;
        let roll = self.rng.next();
        // o especial fica mais provável para quem está perdendo
        let losing = self.hp[attacker] < self.hp[1 - attacker];
        let mv = match roll {
            r if r < if losing { 0.18 } else { 0.08 } => Move::Spin,
            r if r < 0.45 => Move::Punch,
            r if r < 0.72 => Move::Kick,
            _ => Move::Laser,
        };
        let blocked = self.rng.chance(0.22);
        let (att, def) = fighter(a, b, attacker);
        att.act(mv.action(), now);
        if self.rng.chance(0.45) || mv == Move::Spin {
            att.chat(mv.shout(), now);
        }
        if blocked {
            def.act(Action::Block, now);
        }
        self.strike = Some(Strike { at: now + mv.impact_ms(), attacker, mv, blocked });
    }

    fn land(&mut self, s: Strike, a: &mut Sim, b: &mut Sim, now: u64) -> Option<End> {
        let defender = 1 - s.attacker;
        let (lo, hi) = s.mv.damage();
        let mut damage = lo + self.rng.next() * (hi - lo) + self.cheer[s.attacker] as f32 * CHEER_BONUS;
        self.cheer[s.attacker] = 0;
        if s.blocked {
            damage /= 4.0;
        }
        self.hp[defender] = (self.hp[defender] - damage.round()).max(0.0);
        let (att, def) = fighter(a, b, s.attacker);
        if self.hp[defender] <= 0.0 {
            // nocaute: sai voando para trás
            let away = if def.center() >= att.center() { 1.0 } else { -1.0 };
            def.knock(away * 0.55 * def.scale, -0.6 * def.scale, now);
            def.chat("aaai!", now);
            def.hp = Some(0.0);
            self.phase = Phase::Flying { loser: defender, until: now + 4000 };
            return None;
        }
        if s.blocked {
            if self.rng.chance(0.5) {
                def.chat("defendi!", now);
            }
        } else {
            def.act(Action::Hurt, now);
        }
        // às vezes quem bateu emenda outro golpe
        self.turn = if self.rng.chance(0.25) { s.attacker } else { defender };
        self.next_at = now + 550 + (self.rng.next() * 500.0) as u64;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;
    use crate::sim::Win;

    struct Floor;

    impl Desktop for Floor {
        fn work_area(&self, _x: f32, _y: f32) -> Rect {
            Rect::new(0.0, 0.0, 1920.0, 1040.0)
        }
        fn windows(&self) -> &[Win] {
            &[]
        }
        fn window_rect(&self, _id: u64) -> Option<Rect> {
            None
        }
        fn is_spot_clear(&self, _id: u64, _x: f32, _y: f32) -> bool {
            true
        }
        fn cursor(&self) -> (f32, f32) {
            (1800.0, 100.0)
        }
        fn idle_ms(&self) -> u64 {
            0
        }
        fn monitors(&self) -> Vec<Rect> {
            vec![Rect::new(0.0, 0.0, 1920.0, 1040.0)]
        }
    }

    fn fighters(d: &Floor) -> (Sim, Sim, u64) {
        let mut a = Sim::new(d, 3.0, 4, 0);
        let mut b = Sim::new(d, 3.0, 9, 0);
        let mut t = 0;
        for _ in 0..100 {
            t += 20;
            a.tick(d, t);
            b.tick(d, t);
        }
        a.x = 500.0;
        b.x = 1100.0;
        (a, b, t)
    }

    /// Roda a luta até acabar (ou até `max_ms`).
    fn play(battle: &mut Battle, a: &mut Sim, b: &mut Sim, d: &Floor, mut t: u64, max_ms: u64) -> (Option<End>, u64, Vec<Action>) {
        let mut seen = Vec::new();
        let stop = t + max_ms;
        while t < stop {
            t += 16;
            a.tick(d, t);
            b.tick(d, t);
            for act in [a.action(), b.action()] {
                if !seen.contains(&act) {
                    seen.push(act);
                }
            }
            if let Some(end) = battle.tick(a, b, t) {
                return (Some(end), t, seen);
            }
        }
        (None, t, seen)
    }

    #[test]
    fn a_battle_ends_with_a_knockout_and_a_winner() {
        let d = Floor;
        let (mut a, mut b, t) = fighters(&d);
        let mut battle = Battle::start(&mut a, &mut b, &d, ("Vini", "Ana"), 7, t);
        assert!(a.fighting() && b.fighting());
        let (end, t_end, seen) = play(&mut battle, &mut a, &mut b, &d, t, 120_000);
        let secs = (t_end - t) / 1000;
        assert!((8..=45).contains(&secs), "a luta durou {secs} s");
        let Some(End::Winner(w)) = end else { panic!("não acabou: {end:?}") };
        assert_eq!(battle.hp[1 - w], 0.0);
        assert!(battle.hp[w] > 0.0);
        for act in [Action::Guard, Action::Hurt, Action::Ko, Action::Celebrate] {
            assert!(seen.contains(&act), "faltou {act:?}: {seen:?}");
        }
        assert!(seen.iter().any(|a| matches!(a, Action::Punch | Action::Kick | Action::Laser | Action::Spin)));
        // acabou: voltam ao normal, sem barra de vida
        assert!(!a.fighting() && !b.fighting());
        assert_eq!((a.frame(&d).hp, b.frame(&d).hp), (None, None));
    }

    #[test]
    fn they_stand_face_to_face_close_enough_to_punch() {
        let d = Floor;
        let (mut a, mut b, t) = fighters(&d);
        let mut battle = Battle::start(&mut a, &mut b, &d, ("Vini", "Ana"), 3, t);
        let mut t = t;
        while battle.phase != Phase::Fight {
            t += 16;
            a.tick(&d, t);
            b.tick(&d, t);
            battle.tick(&mut a, &mut b, t);
        }
        let (w, _) = a.size();
        let gap = b.center() - a.center();
        assert!(gap > w * 0.8 && gap < w, "distância {gap} (w = {w})");
        assert_eq!((a.facing, b.facing), (1, -1));
        assert_eq!(a.frame(&d).hp, Some(1.0));
    }

    #[test]
    fn cheering_makes_the_next_hit_stronger() {
        let d = Floor;
        let (mut a, mut b, t) = fighters(&d);
        let mut battle = Battle::start(&mut a, &mut b, &d, ("Vini", "Ana"), 11, t);
        battle.phase = Phase::Fight;
        battle.turn = 0;
        for _ in 0..5 {
            battle.cheer(0);
        }
        assert_eq!(battle.cheer[0], MAX_CHEER);
        battle.land(Strike { at: t, attacker: 0, mv: Move::Punch, blocked: false }, &mut a, &mut b, t);
        let damage = MAX_HP - battle.hp[1];
        assert!(damage >= 9.0 + 3.0 * CHEER_BONUS - 0.5, "dano {damage}");
        assert_eq!(battle.cheer[0], 0);
    }

    #[test]
    fn a_fighter_that_leaves_calls_the_battle_off() {
        let d = Floor;
        let (mut a, mut b, t) = fighters(&d);
        let mut battle = Battle::start(&mut a, &mut b, &d, ("Vini", "Ana"), 5, t);
        b.grab((b.x + 10.0, b.feet - 10.0), t);
        assert_eq!(battle.tick(&mut a, &mut b, t + 16), Some(End::Called));
        assert!(!a.fighting() && !b.fighting());
    }
    #[test]
    fn battles_take_a_reasonable_time_with_any_luck() {
        let d = Floor;
        for seed in 1..40 {
            let (mut a, mut b, t) = fighters(&d);
            let mut battle = Battle::start(&mut a, &mut b, &d, ("Vini", "Ana"), seed, t);
            let (end, t_end, _) = play(&mut battle, &mut a, &mut b, &d, t, 120_000);
            assert!(matches!(end, Some(End::Winner(_))), "semente {seed}: {end:?}");
            let secs = (t_end - t) / 1000;
            assert!((6..=50).contains(&secs), "semente {seed}: {secs} s");
        }
    }
    #[test]
    fn a_visitor_still_goes_home_after_fighting() {
        let d = Floor;
        let (mut a, mut b, t) = fighters(&d);
        b.online = true;
        b.leave(t + 1000);
        let mut battle = Battle::start(&mut a, &mut b, &d, ("Vini", "Ana"), 21, t);
        let (end, mut t, _) = play(&mut battle, &mut a, &mut b, &d, t, 120_000);
        assert!(matches!(end, Some(End::Winner(_))));
        // não saiu no meio da luta; depois dela, sai
        let mut left = false;
        for _ in 0..3000 {
            t += 16;
            b.tick(&d, t);
            if b.take_exit().is_some() {
                left = true;
                break;
            }
        }
        assert!(left, "o visitante não foi embora depois da luta");
    }
}
