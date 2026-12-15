//! Modo batalha: dois Clawds lutam até um ser nocauteado, e a briga anda pelas telas.
//! O `Battle` é o juiz e o "cérebro" dos dois: escolhe os golpes, conta a vida e anuncia o
//! vencedor. Quem está perdendo às vezes foge (para o outro monitor, para cima de uma janela ou
//! para o outro lado da tela) e o outro vai atrás; de longe tem investida e laser; de perto, soco,
//! voadora, especial e arremesso (que joga o outro longe, às vezes em outro monitor).
//! Cada um tem 100 de vida; os golpes acertam no meio da animação.

use crate::behavior::{self, Action};
use crate::geom::Rect;
use crate::rng::Rng;
use crate::sim::{self, Desktop, Sim};

pub const MAX_HP: f32 = 100.0;
/// Até quanto tempo esperar os dois ficarem em posição.
const APPROACH_MS: u64 = 8000;
/// Quanto o nocauteado fica no chão antes de acabar.
const KO_MS: u64 = 3500;
/// Torcida (cliques): cada uma deixa o próximo golpe mais forte.
const CHEER_BONUS: f32 = 4.0;
const MAX_CHEER: u32 = 3;
/// Batalha comprida demais (perseguição sem fim): acaba e ganha quem tem mais vida.
const MAX_MS: u64 = 150_000;
/// Uma fuga dura no máximo isso.
const FLEE_MS: u64 = 9000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Punch,
    Kick,
    Laser,
    Spin,
    /// Agarra e arremessa longe.
    Throw,
    /// Investida de longe (encontrão).
    Dash,
}

impl Move {
    fn action(self) -> Action {
        match self {
            Move::Punch => Action::Punch,
            Move::Kick => Action::Kick,
            Move::Laser => Action::Laser,
            Move::Spin => Action::Spin,
            Move::Throw => Action::Grab,
            Move::Dash => Action::Dash,
        }
    }

    /// Quando o golpe acerta, depois de começar.
    fn impact_ms(self) -> u64 {
        match self {
            Move::Punch => behavior::PUNCH_MS * 2 / 5,
            Move::Kick => behavior::KICK_MS * 3 / 5,
            Move::Laser => behavior::LASER_MS / 2,
            Move::Spin => behavior::SPIN_MS * 3 / 5,
            Move::Throw => 380,
            Move::Dash => 0,
        }
    }

    fn damage(self) -> (f32, f32) {
        match self {
            Move::Punch => (9.0, 14.0),
            Move::Kick => (14.0, 20.0),
            Move::Laser => (11.0, 17.0),
            Move::Spin => (20.0, 27.0),
            Move::Throw => (10.0, 15.0),
            Move::Dash => (10.0, 14.0),
        }
    }

    /// Alcance, em larguras de Clawd (de meio a meio).
    fn reach(self) -> f32 {
        match self {
            Move::Laser => 2.4,
            _ => 1.2,
        }
    }

    fn shout(self) -> &'static str {
        match self {
            Move::Punch => "toma!",
            Move::Kick => "voadora!",
            Move::Laser => "laser!",
            Move::Spin => "especial!!",
            Move::Throw => "vem cá!",
            Move::Dash => "encontrão!",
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

#[derive(Clone, Copy, Debug, PartialEq)]
struct Strike {
    at: u64,
    attacker: usize,
    mv: Move,
    blocked: bool,
}

/// Alguém fugindo e o outro indo atrás.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Flee {
    who: usize,
    until: u64,
    /// Quando o perseguidor se mexe de novo.
    next: u64,
    /// Quantas vezes já fugiu de novo nessa fuga.
    hops: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    /// 0 = o primeiro lutador, 1 = o segundo.
    Winner(usize),
    /// Interrompida (um sumiu, foi para outro PC…).
    Called,
}

/// O que aconteceu de interessante (para os testes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Beat {
    Flee,
    Chase,
    Hop,
    Dash,
    Throw,
    Laser,
}

pub struct Battle {
    pub hp: [f32; 2],
    phase: Phase,
    turn: usize,
    next_at: u64,
    strike: Option<Strike>,
    cheer: [u32; 2],
    rng: Rng,
    flee: Option<Flee>,
    /// Ninguém foge de novo antes disso.
    flee_ok_at: u64,
    started: u64,
    /// Investida em andamento: de quem.
    dash: Option<usize>,
    pub beats: Vec<Beat>,
}

/// Os dois lutadores, na ordem (0, 1), como referências separadas.
fn fighter<'a>(a: &'a mut Sim, b: &'a mut Sim, i: usize) -> (&'a mut Sim, &'a mut Sim) {
    if i == 0 {
        (a, b)
    } else {
        (b, a)
    }
}

/// Largura de um Clawd (a média dos dois, se tiverem tamanhos diferentes).
fn width(a: &Sim, b: &Sim) -> f32 {
    (a.size().0 + b.size().0) / 2.0
}

/// Distância de meio a meio, em larguras de Clawd. Em chãos diferentes: infinita.
fn gap(a: &Sim, b: &Sim, d: &impl Desktop) -> f32 {
    if !sim::same_floor(a, b, d) {
        return f32::INFINITY;
    }
    (a.center() - b.center()).abs() / width(a, b)
}

/// `m` vai até ficar do lado de `o`: correndo, se estão no mesmo chão; pulando, se não.
fn close_in(m: &mut Sim, o: &Sim, d: &impl Desktop, now: u64) -> bool {
    let w = width(m, o);
    let left = m.center() <= o.center();
    let x = if left { o.x - w * 0.9 } else { o.x + w * 0.9 };
    if sim::same_floor(m, o, d) {
        m.run_to(d, x, if left { 1 } else { -1 }, Action::Guard, None, now);
        return false;
    }
    m.hop_to(d, x, o.feet, now) || m.hop_to(d, o.x, o.feet, now)
}

/// Parados no mesmo chão: ficam de frente um para o outro.
fn face(a: &mut Sim, b: &mut Sim, d: &impl Desktop) {
    if !sim::same_floor(a, b, d) {
        return;
    }
    let a_left = a.center() <= b.center();
    if a.settled() {
        a.facing = if a_left { 1 } else { -1 };
    }
    if b.settled() {
        b.facing = if a_left { -1 } else { 1 };
    }
}

impl Battle {
    /// Começa: os dois vão um até o outro e ficam em posição de luta.
    pub fn start(a: &mut Sim, b: &mut Sim, d: &impl Desktop, names: (&str, &str), seed: u64, now: u64) -> Battle {
        for s in [&mut *a, &mut *b] {
            s.set_fight(true, now);
            s.hp = Some(1.0);
        }
        if sim::same_floor(a, b, d) {
            let w = width(a, b);
            let mid = (a.center() + b.center()) / 2.0;
            // perto o bastante para o soco alcançar, sem um entrar no outro
            let half = w * 0.45;
            let a_left = a.center() <= b.center();
            let (ca, cb) = if a_left { (mid - half, mid + half) } else { (mid + half, mid - half) };
            let (fa, fb) = if a_left { (1, -1) } else { (-1, 1) };
            let (wa, wb) = (a.size().0, b.size().0);
            a.approach(d, ca - wa / 2.0, fa, Action::Guard, Some(format!("batalha, {}!", names.1)), now);
            b.approach(d, cb - wb / 2.0, fb, Action::Guard, Some("manda ver!".into()), now);
        } else {
            // em chãos diferentes: quem desafiou pula até o outro
            a.chat(&format!("batalha, {}!", names.1), now);
            close_in(a, b, d, now);
            b.chat("manda ver!", now);
        }
        let mut rng = Rng::new(seed);
        let turn = (rng.next() < 0.5) as usize;
        Battle {
            hp: [MAX_HP; 2],
            phase: Phase::Approach { until: now + APPROACH_MS },
            turn,
            next_at: 0,
            strike: None,
            cheer: [0; 2],
            rng,
            flee: None,
            flee_ok_at: now + 8000,
            started: now,
            dash: None,
            beats: Vec::new(),
        }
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
    pub fn tick(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) -> Option<End> {
        // um sumiu (foi para outro PC) ou alguém pegou com o mouse: se já estava nocauteado,
        // conta como derrota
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
                let ready = |s: &Sim| s.settled() && s.action() == Action::Guard;
                let close = gap(a, b, d) < 1.6;
                if (ready(a) && ready(b) && close) || now >= until {
                    self.phase = Phase::Fight;
                    self.next_at = now + 700;
                } else if ready(a) && ready(b) && !close {
                    // um pulou e caiu longe: vai de novo
                    close_in(a, b, d, now);
                }
            }
            Phase::Fight => {
                if let Some(strike) = self.strike.take_if(|s| now >= s.at) {
                    return self.land(strike, a, b, d, now);
                }
                if self.strike.is_some() {
                    return None;
                }
                if now >= self.started + MAX_MS {
                    // cansaram: ganha quem tem mais vida
                    let loser = if self.hp[0] <= self.hp[1] { 0 } else { 1 };
                    self.hp[loser] = 0.0;
                    self.knockout(loser, a, b, now);
                    return None;
                }
                if self.dash.is_some() {
                    self.run_dash(a, b, d, now);
                    return None;
                }
                if self.flee.is_some() && self.run_flee(a, b, d, now) {
                    return None;
                }
                if now < self.next_at || !a.settled() || !b.settled() {
                    return None;
                }
                face(a, b, d);
                self.decide(a, b, d, now);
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

    /// A vez de alguém: chega perto, foge, ou bate.
    fn decide(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) {
        // perdendo feio: às vezes foge
        for i in 0..2 {
            if now >= self.flee_ok_at && self.hp[i] < 50.0 && self.hp[i] + 10.0 < self.hp[1 - i] && self.rng.chance(0.3) {
                self.start_flee(i, a, b, d, now);
                return;
            }
        }
        let attacker = self.turn;
        let g = gap(a, b, d);
        let (att, def) = fighter(a, b, attacker);
        if g > Move::Punch.reach() {
            // longe: investida, laser, ou vai até lá
            if g.is_finite() && g > 2.5 && !att.perched() && self.rng.chance(0.35) {
                let w = width(att, def);
                let left = att.center() < def.center();
                let x = if left { def.x - w * 0.8 } else { def.x + w * 0.8 };
                att.dash_to(d, x, now);
                att.chat(Move::Dash.shout(), now);
                self.dash = Some(attacker);
                self.beats.push(Beat::Dash);
                return;
            }
            if g <= Move::Laser.reach() && self.rng.chance(0.4) {
                self.strike_with(Move::Laser, a, b, now);
                return;
            }
            if close_in(att, def, d, now) {
                self.beats.push(Beat::Hop);
            }
            if self.rng.chance(0.3) {
                att.chat(if g.is_finite() { "vem cá!" } else { "não foge!" }, now);
            }
            self.next_at = now + 200;
            return;
        }
        let roll = self.rng.next();
        // o especial fica mais provável para quem está perdendo
        let losing = self.hp[attacker] < self.hp[1 - attacker];
        let mv = match roll {
            r if r < 0.06 => {
                // provoca em vez de bater
                att.act(Action::Taunt, now);
                att.chat(if self.rng.chance(0.5) { "vem!" } else { "é só isso?" }, now);
                self.turn = 1 - attacker;
                self.next_at = now + 1400;
                return;
            }
            r if r < 0.18 => Move::Throw,
            r if r < if losing { 0.34 } else { 0.25 } => Move::Spin,
            r if r < 0.55 => Move::Punch,
            r if r < 0.8 => Move::Kick,
            _ => Move::Laser,
        };
        self.strike_with(mv, a, b, now);
    }

    fn strike_with(&mut self, mv: Move, a: &mut Sim, b: &mut Sim, now: u64) {
        let attacker = self.turn;
        // arremesso não dá para defender; o resto, às vezes
        let blocked = mv != Move::Throw && self.rng.chance(0.22);
        let (att, def) = fighter(a, b, attacker);
        att.act(mv.action(), now);
        if self.rng.chance(0.45) || matches!(mv, Move::Spin | Move::Throw) {
            att.chat(mv.shout(), now);
        }
        if blocked {
            def.act(Action::Block, now);
        }
        if mv == Move::Laser {
            self.beats.push(Beat::Laser);
        }
        self.strike = Some(Strike { at: now + mv.impact_ms(), attacker, mv, blocked });
    }

    fn land(&mut self, s: Strike, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) -> Option<End> {
        let defender = 1 - s.attacker;
        // o outro saiu do alcance enquanto o golpe vinha
        if gap(a, b, d) > s.mv.reach() + 0.3 {
            let (att, _) = fighter(a, b, s.attacker);
            att.chat("errei!", now);
            self.next_turn(s.attacker, now);
            return None;
        }
        let (lo, hi) = s.mv.damage();
        let mut damage = lo + self.rng.next() * (hi - lo) + self.cheer[s.attacker] as f32 * CHEER_BONUS;
        self.cheer[s.attacker] = 0;
        if s.blocked {
            damage /= 4.0;
        }
        self.hp[defender] = (self.hp[defender] - damage.round()).max(0.0);
        let (att, def) = fighter(a, b, s.attacker);
        let away = if def.center() >= att.center() { 1.0 } else { -1.0 };
        if self.hp[defender] <= 0.0 {
            // nocaute: sai voando para trás
            def.knock(away * 0.55 * def.scale, -0.6 * def.scale, now);
            def.chat("aaai!", now);
            def.hp = Some(0.0);
            self.phase = Phase::Flying { loser: defender, until: now + 6000 };
            return None;
        }
        match s.mv {
            Move::Throw => {
                // por cima da cabeça e lá vai longe (às vezes até outro monitor)
                att.act(Action::Throw, now);
                let force = 0.9 + self.rng.next() * 0.6;
                def.knock(away * force * def.scale, -0.75 * def.scale, now);
                def.chat("aaaaa!", now);
                self.beats.push(Beat::Throw);
            }
            Move::Spin if !s.blocked => {
                // o tornado joga para o alto
                def.knock(away * 0.3 * def.scale, -0.7 * def.scale, now);
                def.chat("uooo!", now);
            }
            _ if s.blocked => {
                if self.rng.chance(0.5) {
                    def.chat("defendi!", now);
                }
            }
            _ => def.act(Action::Hurt, now),
        }
        self.next_turn(s.attacker, now);
        None
    }

    /// Quem bateu às vezes emenda outro golpe.
    fn next_turn(&mut self, attacker: usize, now: u64) {
        self.turn = if self.rng.chance(0.25) { attacker } else { 1 - attacker };
        self.next_at = now + 550 + (self.rng.next() * 500.0) as u64;
    }

    fn knockout(&mut self, loser: usize, a: &mut Sim, b: &mut Sim, now: u64) {
        let (l, w) = fighter(a, b, loser);
        let away = if l.center() >= w.center() { 1.0 } else { -1.0 };
        l.knock(away * 0.4 * l.scale, -0.5 * l.scale, now);
        l.hp = Some(0.0);
        l.chat("cansei…", now);
        self.phase = Phase::Flying { loser, until: now + 6000 };
    }

    /// Investida: quando chega, é encontrão (derruba e empurra longe).
    fn run_dash(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) {
        let Some(attacker) = self.dash else { return };
        let (att, _) = fighter(a, b, attacker);
        if att.action() == Action::Dash {
            return;
        }
        self.dash = None;
        if gap(a, b, d) <= Move::Dash.reach() + 0.3 {
            self.turn = attacker;
            self.strike = Some(Strike { at: now, attacker, mv: Move::Dash, blocked: self.rng.chance(0.2) });
            let (att, def) = fighter(a, b, attacker);
            if self.strike.is_some_and(|s| !s.blocked) {
                let away = if def.center() >= att.center() { 1.0 } else { -1.0 };
                def.knock(away * 0.6 * def.scale, -0.45 * def.scale, now);
            } else {
                def.act(Action::Block, now);
            }
        } else {
            self.next_turn(attacker, now);
        }
    }

    /// `i` foge: para o outro monitor, para cima de uma janela, ou para o outro lado da tela.
    fn start_flee(&mut self, i: usize, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) {
        let (f, p) = fighter(a, b, i);
        let hopped = self.flee_hop(f, p, d, now);
        f.chat(if self.rng.chance(0.5) { "socorro!" } else { "fui!" }, now);
        self.flee = Some(Flee { who: i, until: now + FLEE_MS, next: now + 500, hops: 0 });
        self.flee_ok_at = now + 25_000;
        self.beats.push(Beat::Flee);
        if hopped {
            self.beats.push(Beat::Hop);
        }
    }

    /// Escolhe para onde fugir e vai. Devolve se pulou (outro monitor ou janela).
    fn flee_hop(&mut self, f: &mut Sim, p: &Sim, d: &impl Desktop, now: u64) -> bool {
        let (w, h) = f.size();
        let here = d.work_area(f.center(), f.feet - h / 2.0);
        let others: Vec<Rect> = if f.multi_monitor { d.monitors().into_iter().filter(|m| *m != here).collect() } else { Vec::new() };
        let roll = self.rng.next();
        if !others.is_empty() && roll < 0.55 {
            let m = others[((self.rng.next() * others.len() as f32) as usize).min(others.len() - 1)];
            let x = m.left + 8.0 + self.rng.next() * (m.width() - w - 16.0).max(0.0);
            if f.hop_to(d, x, m.bottom, now) {
                return true;
            }
        }
        if roll < 0.85 {
            // uma janela alta o bastante neste monitor, longe do perseguidor
            let spots: Vec<(f32, f32)> = d
                .windows()
                .iter()
                .filter(|win| win.rect.width() > w * 1.6 && win.rect.top > here.top + h + 20.0 && win.rect.top < here.bottom - h)
                .filter(|win| win.rect.left < here.right && win.rect.right > here.left)
                .map(|win| (win.rect.left + 4.0 + self.rng.next() * (win.rect.width() - w - 8.0), win.rect.top))
                .filter(|&(x, top)| (x - p.x).abs() > w * 2.0 || (top - p.feet).abs() > h)
                .collect();
            if let Some(&(x, top)) = spots.get(((self.rng.next() * spots.len() as f32) as usize).min(spots.len().saturating_sub(1))) {
                if f.hop_to(d, x, top, now) {
                    return true;
                }
            }
        }
        // corre para o lado mais longe do perseguidor
        let target = if p.center() > f.center() { f.x - 2000.0 } else { f.x + 2000.0 };
        f.flee_to(d, target, now);
        false
    }

    /// Fuga em andamento: o perseguidor vai atrás; alcançou, a briga volta. Devolve se ainda
    /// está fugindo.
    fn run_flee(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) -> bool {
        let Some(mut fl) = self.flee else { return false };
        let caught = gap(a, b, d) <= Move::Punch.reach() + 0.4;
        let (f, p) = fighter(a, b, fl.who);
        if now >= fl.until || (caught && f.settled() && p.settled() && (fl.hops >= 1 || !self.rng.chance(0.35))) {
            // encurralado (ou cansou de correr): a briga volta, com o perseguidor batendo
            self.flee = None;
            self.turn = 1 - fl.who;
            self.next_at = now + 250;
            if caught {
                p.chat("te peguei!", now);
            }
            return false;
        }
        if caught && f.settled() && p.settled() {
            // escapa de novo
            fl.hops += 1;
            if self.flee_hop(f, p, d, now) {
                self.beats.push(Beat::Hop);
            }
            f.chat("não me pega!", now);
            fl.next = now + 500;
            self.flee = Some(fl);
            return true;
        }
        if now >= fl.next && f.settled() && p.settled() && !caught {
            if close_in(p, f, d, now) {
                self.beats.push(Beat::Hop);
            }
            self.beats.push(Beat::Chase);
            if self.rng.chance(0.4) {
                p.chat("volta aqui!", now);
            }
            fl.next = now + 300;
        }
        self.flee = Some(fl);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Win;

    /// Dois monitores lado a lado e duas janelas no da esquerda.
    struct Desk {
        wins: Vec<Win>,
        two: bool,
    }

    const LEFT: Rect = Rect::new(0.0, 0.0, 1920.0, 1040.0);
    const RIGHT: Rect = Rect::new(1920.0, 0.0, 3840.0, 1040.0);

    impl Desktop for Desk {
        fn work_area(&self, x: f32, _y: f32) -> Rect {
            if self.two && x >= 1920.0 {
                RIGHT
            } else {
                LEFT
            }
        }
        fn windows(&self) -> &[Win] {
            &self.wins
        }
        fn window_rect(&self, id: u64) -> Option<Rect> {
            self.wins.iter().find(|w| w.id == id).map(|w| w.rect)
        }
        fn is_spot_clear(&self, id: u64, x: f32, y: f32) -> bool {
            for w in &self.wins {
                if w.rect.contains(x, y) {
                    return w.id == id;
                }
            }
            true
        }
        fn cursor(&self) -> (f32, f32) {
            (1800.0, 100.0)
        }
        fn idle_ms(&self) -> u64 {
            0
        }
        fn monitors(&self) -> Vec<Rect> {
            if self.two {
                vec![LEFT, RIGHT]
            } else {
                vec![LEFT]
            }
        }
    }

    fn floor() -> Desk {
        Desk { wins: Vec::new(), two: false }
    }

    fn roomy() -> Desk {
        Desk {
            wins: vec![
                Win { id: 1, rect: Rect::new(200.0, 500.0, 900.0, 900.0), host: 0 },
                Win { id: 2, rect: Rect::new(1100.0, 300.0, 1800.0, 800.0), host: 0 },
            ],
            two: true,
        }
    }

    fn fighters(d: &Desk) -> (Sim, Sim, u64) {
        let mut a = Sim::new(d, 3.0, 4, 0);
        let mut b = Sim::new(d, 3.0, 9, 0);
        a.multi_monitor = d.two;
        b.multi_monitor = d.two;
        let mut t = 0;
        for _ in 0..100 {
            t += 20;
            a.tick(d, t);
            b.tick(d, t);
        }
        // no chão, longe das janelas
        a.come_down(t);
        b.come_down(t);
        for _ in 0..100 {
            t += 20;
            a.tick(d, t);
            b.tick(d, t);
        }
        a.x = 500.0;
        b.x = 1100.0;
        assert!(!a.perched() && !b.perched());
        (a, b, t)
    }

    /// Roda a luta até acabar (ou até `max_ms`).
    fn play(battle: &mut Battle, a: &mut Sim, b: &mut Sim, d: &Desk, mut t: u64, max_ms: u64) -> (Option<End>, u64, Vec<Action>, Vec<Rect>) {
        let mut seen = Vec::new();
        let mut screens = Vec::new();
        let stop = t + max_ms;
        while t < stop {
            t += 16;
            a.tick(d, t);
            b.tick(d, t);
            for s in [&*a, &*b] {
                let act = s.action();
                if !seen.contains(&act) {
                    seen.push(act);
                }
                let m = d.work_area(s.center(), s.feet - 1.0);
                if !screens.contains(&m) {
                    screens.push(m);
                }
                let (w, h) = s.size();
                assert!(s.x >= -1.0 && s.x + w <= (if d.two { 3841.0 } else { 1921.0 }), "saiu da tela: x={}", s.x);
                assert!(s.feet - h >= -1.0 && s.feet <= 1040.5, "saiu da tela: pés={}", s.feet);
            }
            if let Some(end) = battle.tick(a, b, d, t) {
                return (Some(end), t, seen, screens);
            }
        }
        (None, t, seen, screens)
    }

    #[test]
    fn a_battle_ends_with_a_knockout_and_a_winner() {
        let d = floor();
        let (mut a, mut b, t) = fighters(&d);
        let mut battle = Battle::start(&mut a, &mut b, &d, ("Vini", "Ana"), 7, t);
        assert!(a.fighting() && b.fighting());
        let (end, t_end, seen, _) = play(&mut battle, &mut a, &mut b, &d, t, 200_000);
        let secs = (t_end - t) / 1000;
        assert!((6..=160).contains(&secs), "a luta durou {secs} s");
        let Some(End::Winner(w)) = end else { panic!("não acabou: {end:?}") };
        assert_eq!(battle.hp[1 - w], 0.0);
        assert!(battle.hp[w] > 0.0);
        for act in [Action::Guard, Action::Ko, Action::Celebrate] {
            assert!(seen.contains(&act), "faltou {act:?}: {seen:?}");
        }
        assert!(seen.iter().any(|a| matches!(a, Action::Punch | Action::Kick | Action::Laser | Action::Spin)));
        // acabou: voltam ao normal, sem barra de vida
        assert!(!a.fighting() && !b.fighting());
        assert_eq!((a.frame(&d).hp, b.frame(&d).hp), (None, None));
    }

    #[test]
    fn they_stand_face_to_face_close_enough_to_punch() {
        let d = floor();
        let (mut a, mut b, t) = fighters(&d);
        let mut battle = Battle::start(&mut a, &mut b, &d, ("Vini", "Ana"), 3, t);
        let mut t = t;
        while battle.phase != Phase::Fight {
            t += 16;
            a.tick(&d, t);
            b.tick(&d, t);
            battle.tick(&mut a, &mut b, &d, t);
        }
        let (w, _) = a.size();
        let gap = b.center() - a.center();
        assert!(gap > w * 0.8 && gap < w, "distância {gap} (w = {w})");
        assert_eq!((a.facing, b.facing), (1, -1));
        assert_eq!(a.frame(&d).hp, Some(1.0));
    }

    #[test]
    fn cheering_makes_the_next_hit_stronger() {
        let d = floor();
        let (mut a, mut b, t) = fighters(&d);
        a.x = 500.0;
        b.x = 500.0 + a.size().0 * 0.9;
        let mut battle = Battle::start(&mut a, &mut b, &d, ("Vini", "Ana"), 11, t);
        battle.phase = Phase::Fight;
        battle.turn = 0;
        for _ in 0..5 {
            battle.cheer(0);
        }
        assert_eq!(battle.cheer[0], MAX_CHEER);
        battle.land(Strike { at: t, attacker: 0, mv: Move::Punch, blocked: false }, &mut a, &mut b, &d, t);
        let damage = MAX_HP - battle.hp[1];
        assert!(damage >= 9.0 + 3.0 * CHEER_BONUS - 0.5, "dano {damage}");
        assert_eq!(battle.cheer[0], 0);
    }

    #[test]
    fn a_fighter_that_leaves_calls_the_battle_off() {
        let d = floor();
        let (mut a, mut b, t) = fighters(&d);
        let mut battle = Battle::start(&mut a, &mut b, &d, ("Vini", "Ana"), 5, t);
        b.grab((b.x + 10.0, b.feet - 10.0), t);
        assert_eq!(battle.tick(&mut a, &mut b, &d, t + 16), Some(End::Called));
        assert!(!a.fighting() && !b.fighting());
    }

    #[test]
    fn battles_end_with_any_luck_and_never_leave_the_screens() {
        for two in [false, true] {
            for seed in 1..30 {
                let d = if two { roomy() } else { floor() };
                let (mut a, mut b, t) = fighters(&d);
                let mut battle = Battle::start(&mut a, &mut b, &d, ("Vini", "Ana"), seed, t);
                let (end, t_end, _, _) = play(&mut battle, &mut a, &mut b, &d, t, 200_000);
                assert!(matches!(end, Some(End::Winner(_))), "semente {seed}: {end:?}");
                let secs = (t_end - t) / 1000;
                assert!((5..=165).contains(&secs), "semente {seed}: {secs} s");
            }
        }
    }

    #[test]
    fn the_fight_moves_around_monitors_and_windows() {
        let (mut fled, mut both_screens, mut perched, mut thrown, mut dashed) = (0, 0, 0, 0, 0);
        for seed in 1..40 {
            let d = roomy();
            let (mut a, mut b, t) = fighters(&d);
            let mut battle = Battle::start(&mut a, &mut b, &d, ("Vini", "Ana"), seed, t);
            let mut t = t;
            let mut was_perched = false;
            let mut screens = Vec::new();
            loop {
                t += 16;
                a.tick(&d, t);
                b.tick(&d, t);
                for s in [&a, &b] {
                    was_perched |= s.perched();
                    let m = d.work_area(s.center(), s.feet - 1.0);
                    if !screens.contains(&m) {
                        screens.push(m);
                    }
                }
                if battle.tick(&mut a, &mut b, &d, t).is_some() {
                    break;
                }
            }
            fled += battle.beats.contains(&Beat::Flee) as u32;
            both_screens += (screens.len() == 2) as u32;
            perched += was_perched as u32;
            thrown += battle.beats.contains(&Beat::Throw) as u32;
            dashed += battle.beats.contains(&Beat::Dash) as u32;
        }
        assert!(fled >= 8, "fugiu em {fled} de 39");
        assert!(both_screens >= 6, "passou pelos dois monitores em {both_screens} de 39");
        assert!(perched >= 4, "subiu numa janela em {perched} de 39");
        assert!(thrown >= 10, "arremessou em {thrown} de 39");
        assert!(dashed >= 5, "investida em {dashed} de 39");
    }

    #[test]
    fn starting_on_different_floors_one_hops_over() {
        let d = roomy();
        let (mut a, mut b, t) = fighters(&d);
        b.x = 2500.0;
        let mut battle = Battle::start(&mut a, &mut b, &d, ("Vini", "Ana"), 2, t);
        let mut t = t;
        for _ in 0..600 {
            t += 16;
            a.tick(&d, t);
            b.tick(&d, t);
            battle.tick(&mut a, &mut b, &d, t);
            if battle.phase == Phase::Fight {
                break;
            }
        }
        assert_eq!(battle.phase, Phase::Fight);
        assert!(sim::same_floor(&a, &b, &d), "a={} b={}", a.x, b.x);
    }

    #[test]
    fn a_visitor_still_goes_home_after_fighting() {
        let d = floor();
        let (mut a, mut b, t) = fighters(&d);
        b.online = true;
        b.leave(t + 1000);
        let mut battle = Battle::start(&mut a, &mut b, &d, ("Vini", "Ana"), 21, t);
        let (end, mut t, _, _) = play(&mut battle, &mut a, &mut b, &d, t, 200_000);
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
