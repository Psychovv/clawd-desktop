//! Duelo: dois Clawds controlados por gente (teclado), numa arena em cima da barra de tarefas.
//!
//! Aqui fica só a regra do jogo, sem Windows nem rede: posições, pulos, golpes, defesa, vida,
//! especial e quem ganhou. Um PC (o que convidou, ou o seu no treino) roda o `Duel` e manda o
//! `View` para o outro; os dois desenham o mesmo `View`, então os dois veem a mesma luta.
//!
//! Medidas em pixels do sprite (o Clawd tem `sprite::W` de largura) e milissegundos.

use crate::behavior::{self, Action};
use crate::rng::Rng;
use crate::sprite;

/// Largura da arena.
pub const ARENA_W: f32 = 200.0;
pub const MAX_HP: f32 = 100.0;
/// Contagem antes de começar ("3, 2, 1, já!").
const COUNTDOWN_MS: u64 = 3000;
/// Tempo de luta; acabou, ganha quem tem mais vida.
pub const ROUND_MS: u64 = 90_000;
/// Depois do nocaute (ou do tempo), quanto mostra o resultado antes de acabar.
const END_MS: u64 = 3500;

const WALK: f32 = 0.075;
const JUMP_V: f32 = 0.32;
const GRAVITY: f32 = 0.0016;
/// Metade da largura do corpo (o sprite tem margem dos lados).
const HALF_BODY: f32 = 7.0;
/// Atrito do empurrão de quem apanha.
const FRICTION: f32 = 0.008;
/// Apertou durante um golpe: ainda vale se der para golpear logo depois.
const BUFFER_MS: u64 = 160;
/// Atordoado depois de apanhar.
const STUN_MS: u64 = 320;
const LAND_MS: u64 = 120;
const LASER_COOLDOWN_MS: u64 = 1500;

/// Botões de apertar (o resto é de segurar).
pub const JUMP: usize = 0;
pub const PUNCH: usize = 1;
pub const KICK: usize = 2;
pub const LASER: usize = 3;
pub const SPECIAL: usize = 4;
/// Agarra e arremessa (passa pela defesa, mas tem que estar colado).
pub const GRAB: usize = 5;
pub const BUTTONS: usize = 6;

/// O que o jogador está apertando. `taps` conta os toques de cada botão (dá a volta no 255),
/// assim um toque rápido não se perde nem se repete, mesmo se um pacote da rede sumir.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub left: bool,
    pub right: bool,
    pub block: bool,
    pub taps: [u8; BUTTONS],
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Move {
    Punch,
    Kick,
    Laser,
    Spin,
    /// Agarra; pegou, arremessa por cima da cabeça.
    Throw,
}

/// Agarrão: quanto dura a pegada e o arremesso depois dela.
const GRAB_MS: u64 = 380;
const THROW_MS: u64 = 500;

impl Move {
    fn action(self) -> Action {
        match self {
            Move::Punch => Action::Punch,
            Move::Kick => Action::Kick,
            Move::Laser => Action::Laser,
            Move::Spin => Action::Spin,
            Move::Throw => Action::Grab,
        }
    }

    fn total_ms(self) -> u64 {
        match self {
            Move::Punch => behavior::PUNCH_MS,
            Move::Kick => behavior::KICK_MS,
            Move::Laser => behavior::LASER_MS,
            Move::Spin => behavior::SPIN_MS,
            Move::Throw => GRAB_MS + THROW_MS,
        }
    }

    /// Quando acerta, depois de começar (bate com a animação).
    fn impact_ms(self) -> u64 {
        match self {
            Move::Punch => behavior::PUNCH_MS * 2 / 5,
            Move::Kick => behavior::KICK_MS * 3 / 5,
            Move::Laser => behavior::LASER_MS / 2,
            Move::Spin => behavior::SPIN_MS * 3 / 5,
            Move::Throw => GRAB_MS,
        }
    }

    fn damage(self) -> f32 {
        match self {
            Move::Punch => 7.0,
            Move::Kick => 11.0,
            Move::Laser => 9.0,
            Move::Spin => 22.0,
            Move::Throw => 12.0,
        }
    }

    /// Alcance a partir do meio de quem bate, para a frente (o especial pega dos dois lados).
    fn reach(self) -> f32 {
        match self {
            Move::Punch => 15.0,
            Move::Kick => 18.0,
            Move::Laser => 26.0,
            Move::Spin => 17.0,
            Move::Throw => 11.0,
        }
    }

    /// Diferença de altura que ainda acerta (pular desvia do laser).
    fn height(self) -> f32 {
        match self {
            Move::Laser => 6.0,
            // só pega quem está no chão (pular escapa)
            Move::Throw => 3.0,
            _ => 12.0,
        }
    }

    fn shout(self) -> &'static str {
        match self {
            Move::Punch => "toma!",
            Move::Kick => "voadora!",
            Move::Laser => "laser!",
            Move::Spin => "especial!!",
            Move::Throw => "vem cá!",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Strike {
    mv: Move,
    started: u64,
    landed: bool,
}

#[derive(Clone, Debug)]
pub struct Fighter {
    /// Borda esquerda do sprite, de 0 a `ARENA_W - sprite::W`.
    pub x: f32,
    /// Altura dos pés acima do chão.
    pub y: f32,
    vx: f32,
    vy: f32,
    pub facing: i8,
    pub hp: f32,
    /// Especial: enche batendo e apanhando; cheio, dá para soltar.
    pub meter: f32,
    action: Action,
    since: u64,
    strike: Option<Strike>,
    stun_until: u64,
    land_until: u64,
    laser_at: u64,
    taps: [u8; BUTTONS],
    queued: Option<(usize, u64)>,
    say: String,
    say_n: u32,
}

impl Fighter {
    fn new(x: f32, facing: i8) -> Fighter {
        Fighter {
            x,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            facing,
            hp: MAX_HP,
            meter: 0.0,
            action: Action::Guard,
            since: 0,
            strike: None,
            stun_until: 0,
            land_until: 0,
            laser_at: 0,
            taps: [0; BUTTONS],
            queued: None,
            say: String::new(),
            say_n: 0,
        }
    }

    pub fn center(&self) -> f32 {
        self.x + sprite::W / 2.0
    }

    fn grounded(&self) -> bool {
        self.y <= 0.0 && self.vy >= 0.0
    }

    fn set(&mut self, action: Action, now: u64) {
        if self.action != action {
            self.action = action;
            self.since = now;
        }
    }

    fn shout(&mut self, text: &str) {
        self.say = text.to_string();
        self.say_n = self.say_n.wrapping_add(1);
    }

    fn can_act(&self, now: u64) -> bool {
        self.strike.is_none() && now >= self.stun_until
    }
}

/// Como acabou.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// 0 = o lutador da esquerda (quem convidou), 1 = o da direita.
    Winner(usize),
    Draw,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Countdown,
    Fight,
    /// Nocaute ou tempo esgotado: mostrando o resultado.
    End,
    Over,
}

/// Um lutador do jeito que aparece na tela.
#[derive(Clone, Debug, PartialEq)]
pub struct FighterView {
    pub x: f32,
    pub y: f32,
    pub facing: i8,
    pub action: Action,
    /// Há quanto tempo está nessa ação (para a animação).
    pub t: u64,
    /// 0 a 1.
    pub hp: f32,
    pub meter: f32,
    /// Última fala e um contador (muda a cada fala nova).
    pub say: String,
    pub say_n: u32,
}

/// Tudo que é preciso para desenhar a luta (vai pela rede para o outro PC).
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub stage: Stage,
    /// Contagem: segundos até começar. Luta: segundos que faltam.
    pub secs: u32,
    pub outcome: Option<Outcome>,
    pub fighters: [FighterView; 2],
}

pub struct Duel {
    pub fighters: [Fighter; 2],
    stage: Stage,
    stage_at: u64,
    outcome: Option<Outcome>,
    /// Lutador nocauteado, voando até cair.
    ko: Option<usize>,
    now: u64,
}

impl Duel {
    pub fn new(now: u64) -> Duel {
        let a = Fighter::new(ARENA_W * 0.22, 1);
        let b = Fighter::new(ARENA_W * 0.78 - sprite::W, -1);
        let mut d = Duel { fighters: [a, b], stage: Stage::Countdown, stage_at: now, outcome: None, ko: None, now };
        for f in d.fighters.iter_mut() {
            f.since = now;
        }
        d
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    #[cfg(test)]
    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// Alguém desistiu (Esc, fechou o app, a rede caiu): o outro ganha.
    pub fn forfeit(&mut self, who: usize, now: u64) {
        if matches!(self.stage, Stage::End | Stage::Over) {
            return;
        }
        self.finish(Outcome::Winner(1 - who), now);
        self.fighters[who].shout("desisto!");
    }

    fn finish(&mut self, outcome: Outcome, now: u64) {
        self.outcome = Some(outcome);
        self.stage = Stage::End;
        self.stage_at = now;
        for (i, f) in self.fighters.iter_mut().enumerate() {
            f.strike = None;
            f.queued = None;
            match outcome {
                Outcome::Winner(w) if w == i => {
                    if f.grounded() {
                        f.set(Action::Celebrate, now);
                    }
                    f.shout("venci!");
                }
                Outcome::Winner(_) if self.ko != Some(i) => f.set(Action::Hurt, now),
                Outcome::Draw => {
                    f.set(Action::Guard, now);
                    f.shout("empate!");
                }
                _ => {}
            }
        }
    }

    /// Um passo da luta com o que cada um está apertando.
    pub fn tick(&mut self, inputs: [Input; 2], now: u64) {
        let dt = (now.saturating_sub(self.now) as f32).min(50.0);
        self.now = now;
        match self.stage {
            Stage::Countdown => {
                if now >= self.stage_at + COUNTDOWN_MS {
                    self.stage = Stage::Fight;
                    self.stage_at = now;
                    for f in self.fighters.iter_mut() {
                        f.shout("já!");
                    }
                }
                // segura os toques de antes da luta: só os novos contam
                for (f, input) in self.fighters.iter_mut().zip(inputs.iter()) {
                    f.taps = input.taps;
                }
                self.face_each_other();
            }
            Stage::Fight => {
                for (i, input) in inputs.iter().enumerate() {
                    self.control(i, input, now);
                }
                self.physics(dt, now);
                self.strikes(now);
                self.face_each_other();
                if self.stage == Stage::Fight && now >= self.stage_at + ROUND_MS {
                    let [a, b] = [self.fighters[0].hp, self.fighters[1].hp];
                    let outcome = if (a - b).abs() < 0.5 { Outcome::Draw } else { Outcome::Winner(if a > b { 0 } else { 1 }) };
                    self.finish(outcome, now);
                    for f in self.fighters.iter_mut() {
                        if !matches!(outcome, Outcome::Draw) && f.say != "venci!" {
                            f.shout("acabou o tempo…");
                        }
                    }
                }
            }
            Stage::End => {
                self.physics(dt, now);
                if let Some(l) = self.ko {
                    let f = &mut self.fighters[l];
                    if f.grounded() && f.action != Action::Ko {
                        f.set(Action::Ko, now);
                        if let Some(Outcome::Winner(w)) = self.outcome {
                            let wf = &mut self.fighters[w];
                            if wf.grounded() {
                                wf.set(Action::Celebrate, now);
                            }
                        }
                    }
                }
                // o nocauteado precisa ter caído (ou desiste de esperar 3 s depois)
                let down = self.ko.is_none_or(|l| self.fighters[l].action == Action::Ko);
                if now >= self.stage_at + END_MS && (down || now >= self.stage_at + END_MS + 3000) {
                    self.stage = Stage::Over;
                }
            }
            Stage::Over => {}
        }
    }

    fn control(&mut self, i: usize, input: &Input, now: u64) {
        let f = &mut self.fighters[i];
        // toques novos (contador andou)
        for b in 0..BUTTONS {
            if input.taps[b] != f.taps[b] {
                f.queued = Some((b, now + BUFFER_MS));
            }
        }
        f.taps = input.taps;
        if f.queued.is_some_and(|(_, until)| now > until) {
            f.queued = None;
        }
        let grounded = f.grounded();
        if !f.can_act(now) {
            return;
        }
        if let Some((b, _)) = f.queued {
            let mv = match b {
                PUNCH => Some(Move::Punch),
                KICK => Some(Move::Kick),
                LASER if now >= f.laser_at => Some(Move::Laser),
                SPECIAL if f.meter >= 1.0 => Some(Move::Spin),
                GRAB if grounded => Some(Move::Throw),
                GRAB => {
                    f.queued = None;
                    None
                }
                JUMP if grounded => {
                    f.vy = -JUMP_V;
                    f.y = 0.01;
                    f.queued = None;
                    f.set(Action::Fall, now);
                    None
                }
                LASER => {
                    f.queued = None;
                    None
                }
                SPECIAL => {
                    f.queued = None;
                    f.shout("especial não tá pronto!");
                    None
                }
                _ => None,
            };
            if let Some(mv) = mv {
                f.queued = None;
                f.strike = Some(Strike { mv, started: now, landed: false });
                f.action = mv.action();
                f.since = now;
                if mv == Move::Laser {
                    f.laser_at = now + LASER_COOLDOWN_MS;
                }
                if mv == Move::Spin {
                    f.meter = 0.0;
                }
                if mv == Move::Spin || mv == Move::Laser {
                    f.shout(mv.shout());
                }
                if grounded {
                    f.vx = 0.0;
                }
                return;
            }
        }
        let dir = input.right as i8 - input.left as i8;
        if grounded {
            if input.block {
                f.vx = 0.0;
                f.set(Action::Block, now);
            } else if dir != 0 {
                f.vx = dir as f32 * WALK;
                f.set(Action::Walk, now);
            } else {
                f.vx = 0.0;
                if now >= f.land_until {
                    f.set(Action::Guard, now);
                }
            }
        } else {
            // no ar dá para mudar um pouco de direção
            f.vx = dir as f32 * WALK;
        }
    }

    fn physics(&mut self, dt: f32, now: u64) {
        let max_x = ARENA_W - sprite::W;
        for f in self.fighters.iter_mut() {
            let stunned = now < f.stun_until || f.action == Action::Hurt || f.action == Action::Ko;
            f.x += f.vx * dt;
            if stunned && f.grounded() {
                // empurrão de quem apanhou vai parando
                let slow = (1.0 - FRICTION * dt).max(0.0);
                f.vx *= slow;
            }
            if !f.grounded() {
                f.vy += GRAVITY * dt;
                f.y -= f.vy * dt;
                if f.y <= 0.0 {
                    f.y = 0.0;
                    f.vy = 0.0;
                    if self.ko.is_none() || f.hp > 0.0 {
                        f.vx = if stunned { f.vx } else { 0.0 };
                    }
                    if matches!(f.action, Action::Fall) {
                        f.set(Action::Land, now);
                        f.land_until = now + LAND_MS;
                    }
                }
            }
            if f.x < 0.0 || f.x > max_x {
                f.x = f.x.clamp(0.0, max_x);
                f.vx = 0.0;
            }
        }
        // não entram um no outro (pulando por cima, passa)
        let [a, b] = &mut self.fighters;
        let gap = b.center() - a.center();
        let min = HALF_BODY * 2.0;
        if gap.abs() < min && (a.y - b.y).abs() < 10.0 && self.ko.is_none() {
            let push = (min - gap.abs()) / 2.0;
            let s = if gap >= 0.0 { 1.0 } else { -1.0 };
            a.x -= push * s;
            b.x += push * s;
            for f in [a, b] {
                f.x = f.x.clamp(0.0, max_x);
            }
        }
        // terminou o golpe ou o susto: volta à guarda
        for f in self.fighters.iter_mut() {
            if let Some(s) = f.strike {
                if now >= s.started + s.mv.total_ms() {
                    f.strike = None;
                    f.set(if f.grounded() { Action::Guard } else { Action::Fall }, now);
                }
            }
            if f.action == Action::Hurt && now >= f.stun_until && self.stage == Stage::Fight {
                f.set(if f.grounded() { Action::Guard } else { Action::Fall }, now);
            }
            if f.action == Action::Land && now >= f.land_until && f.strike.is_none() {
                f.set(Action::Guard, now);
            }
        }
    }

    fn strikes(&mut self, now: u64) {
        for a in 0..2 {
            let Some(s) = self.fighters[a].strike else { continue };
            if s.landed || now < s.started + s.mv.impact_ms() {
                continue;
            }
            if let Some(f) = self.fighters[a].strike.as_mut() {
                f.landed = true;
            }
            let d = 1 - a;
            let (att, def) = (&self.fighters[a], &self.fighters[d]);
            let ahead = (def.center() - att.center()) * att.facing as f32;
            let reach = s.mv.reach() + HALF_BODY;
            let in_front = if s.mv == Move::Spin { ahead.abs() <= reach } else { ahead > -2.0 && ahead <= reach };
            if !in_front || (att.y - def.y).abs() > s.mv.height() {
                continue;
            }
            let toward_attacker = if att.center() >= def.center() { 1 } else { -1 };
            // agarrão passa pela defesa
            let blocked = s.mv != Move::Throw && def.action == Action::Block && def.facing == toward_attacker;
            let mut damage = s.mv.damage();
            if blocked {
                damage /= if s.mv == Move::Spin { 2.0 } else { 4.0 };
            }
            let away = -(toward_attacker as f32);
            if s.mv == Move::Throw {
                // pegou: arremessa por cima da cabeça
                let att = &mut self.fighters[a];
                att.action = Action::Throw;
                att.since = now;
                att.shout("lá vai!");
            }
            let def = &mut self.fighters[d];
            def.hp = (def.hp - damage.round()).max(0.0);
            def.meter = (def.meter + damage / 35.0).min(1.0);
            if def.hp <= 0.0 {
                def.strike = None;
                def.vx = away * 0.22;
                def.vy = -0.3;
                def.y = def.y.max(0.01);
                def.set(Action::Hurt, now);
                def.shout("aaai!");
                self.ko = Some(d);
                self.fighters[a].meter = (self.fighters[a].meter + damage / 50.0).min(1.0);
                self.finish(Outcome::Winner(a), now);
                return;
            }
            if blocked {
                def.vx = away * 0.06;
                def.stun_until = now + 120;
                def.shout("defendi!");
            } else {
                def.strike = None;
                def.queued = None;
                def.vx = away * if s.mv == Move::Spin { 0.2 } else { 0.12 };
                def.stun_until = now + STUN_MS;
                def.since = now;
                def.action = Action::Hurt;
                if s.mv == Move::Throw {
                    // sai voando para longe
                    def.vx = away * 0.18;
                    def.vy = -0.28;
                    def.y = def.y.max(0.01);
                    def.stun_until = now + STUN_MS + 250;
                } else if !def.grounded() {
                    def.vy = def.vy.min(-0.1);
                }
            }
            let att = &mut self.fighters[a];
            att.meter = (att.meter + damage / 50.0).min(1.0);
            if att.meter >= 1.0 && att.meter - damage / 50.0 < 1.0 {
                att.shout("especial pronto!");
            }
        }
    }

    /// Parados no chão, ficam de frente um para o outro.
    fn face_each_other(&mut self) {
        let (ca, cb) = (self.fighters[0].center(), self.fighters[1].center());
        for (i, f) in self.fighters.iter_mut().enumerate() {
            let other = if i == 0 { cb } else { ca };
            if f.strike.is_none() && f.grounded() && !matches!(f.action, Action::Hurt | Action::Ko | Action::Celebrate) && (other - f.center()).abs() > 1.0 {
                f.facing = if other > f.center() { 1 } else { -1 };
            }
        }
    }

    pub fn view(&self) -> View {
        let now = self.now;
        let fighter = |f: &Fighter| {
            let mut t = now.saturating_sub(f.since);
            // segurando a defesa, o escudo fica (a animação some sozinha depois de 700 ms)
            if f.action == Action::Block {
                t = t.min(300);
            }
            FighterView {
                x: f.x,
                y: f.y,
                facing: f.facing,
                action: f.action,
                t,
                hp: f.hp / MAX_HP,
                meter: f.meter,
                say: f.say.clone(),
                say_n: f.say_n,
            }
        };
        let secs = match self.stage {
            Stage::Countdown => (self.stage_at + COUNTDOWN_MS).saturating_sub(now).div_ceil(1000) as u32,
            Stage::Fight => (self.stage_at + ROUND_MS).saturating_sub(now).div_ceil(1000) as u32,
            _ => 0,
        };
        View { stage: self.stage, secs, outcome: self.outcome, fighters: [fighter(&self.fighters[0]), fighter(&self.fighters[1])] }
    }
}

/* ---------- Ações pela rede ---------- */

/// Ações que aparecem num duelo, na ordem do código que vai pela rede.
pub const ACTIONS: [Action; 14] = [
    Action::Guard,
    Action::Walk,
    Action::Fall,
    Action::Land,
    Action::Block,
    Action::Punch,
    Action::Kick,
    Action::Laser,
    Action::Spin,
    Action::Hurt,
    Action::Ko,
    Action::Celebrate,
    // novas no fim: quem tem a versão antiga só vê a guarda
    Action::Grab,
    Action::Throw,
];

pub fn action_code(a: Action) -> u8 {
    ACTIONS.iter().position(|&x| x == a).unwrap_or(0) as u8
}

pub fn action_from(code: u64) -> Action {
    ACTIONS.get(code as usize).copied().unwrap_or(Action::Guard)
}

/* ---------- Computador (treino) ---------- */

/// Adversário do treino: chega perto, bate, às vezes defende ou pula o laser.
pub struct Bot {
    rng: Rng,
    input: Input,
    think_at: u64,
    /// Lento para reagir de propósito (dá para ganhar).
    reaction_ms: u64,
}

impl Bot {
    pub fn new(seed: u64) -> Bot {
        Bot { rng: Rng::new(seed), input: Input::default(), think_at: 0, reaction_ms: 260 }
    }

    fn tap(&mut self, b: usize) {
        self.input.taps[b] = self.input.taps[b].wrapping_add(1);
    }

    /// O que o computador aperta agora, lutando como `me`.
    pub fn input(&mut self, duel: &Duel, me: usize, now: u64) -> Input {
        if now < self.think_at {
            return self.input;
        }
        self.think_at = now + self.reaction_ms / 2 + (self.rng.next() * self.reaction_ms as f32) as u64;
        let (f, foe) = (&duel.fighters[me], &duel.fighters[1 - me]);
        let gap = foe.center() - f.center();
        let dist = gap.abs();
        let toward = gap > 0.0;
        self.input.left = false;
        self.input.right = false;
        self.input.block = false;
        // o outro está batendo e eu estou perto: às vezes defende
        if foe.strike.is_some() && dist < 34.0 && self.rng.chance(0.4) {
            if foe.action == Action::Laser && self.rng.chance(0.5) {
                self.tap(JUMP);
            } else {
                self.input.block = true;
            }
            return self.input;
        }
        if f.meter >= 1.0 && dist < 22.0 {
            self.tap(SPECIAL);
        } else if dist < 20.0 && foe.action == Action::Block && self.rng.chance(0.5) {
            // defendendo? agarra
            self.tap(GRAB);
        } else if dist < 21.0 {
            let r = self.rng.next();
            if r < 0.4 {
                self.tap(PUNCH);
            } else if r < 0.47 {
                self.tap(GRAB);
            } else if r < 0.75 {
                self.tap(KICK);
            } else if r < 0.85 {
                // recua um pouco
                self.input.left = toward;
                self.input.right = !toward;
            } else {
                self.input.block = true;
            }
        } else if dist < 33.0 && self.rng.chance(0.35) {
            self.tap(LASER);
        } else {
            self.input.left = !toward;
            self.input.right = toward;
            if self.rng.chance(0.06) {
                self.tap(JUMP);
            }
        }
        self.input
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(input: &mut Input, b: usize) {
        input.taps[b] = input.taps[b].wrapping_add(1);
    }

    /// Passa da contagem e deixa os dois a `gap` de distância (de meio a meio), no chão.
    fn ready(gap: f32) -> (Duel, u64) {
        let mut d = Duel::new(0);
        let mut t = 0;
        while d.stage() == Stage::Countdown {
            t += 16;
            d.tick([Input::default(); 2], t);
        }
        d.fighters[0].x = 60.0;
        d.fighters[1].x = 60.0 + gap;
        d.tick([Input::default(); 2], t + 16);
        (d, t + 16)
    }

    fn run(d: &mut Duel, inputs: [Input; 2], mut t: u64, ms: u64) -> u64 {
        let end = t + ms;
        while t < end {
            t += 16;
            d.tick(inputs, t);
        }
        t
    }

    #[test]
    fn countdown_then_fight() {
        let mut d = Duel::new(1000);
        assert_eq!(d.view().stage, Stage::Countdown);
        assert_eq!(d.view().secs, 3);
        // apertar durante a contagem não faz nada
        let mut i = Input::default();
        tap(&mut i, PUNCH);
        d.tick([i, Input::default()], 1500);
        assert_eq!(d.fighters[0].action, Action::Guard);
        d.tick([i, Input::default()], 4100);
        assert_eq!(d.stage(), Stage::Fight);
        d.tick([i, Input::default()], 4120);
        assert_eq!(d.fighters[0].action, Action::Guard, "toque velho não vira soco");
        assert_eq!((d.fighters[0].facing, d.fighters[1].facing), (1, -1));
    }

    #[test]
    fn walking_moves_and_stays_in_the_arena() {
        let (mut d, t) = ready(80.0);
        let x0 = d.fighters[0].x;
        let left = Input { left: true, ..Input::default() };
        let t = run(&mut d, [left, Input::default()], t, 300);
        assert!(d.fighters[0].x < x0 - 15.0);
        assert_eq!(d.fighters[0].action, Action::Walk);
        run(&mut d, [left, Input::default()], t, 5000);
        assert_eq!(d.fighters[0].x, 0.0);
    }

    #[test]
    fn they_cannot_walk_through_each_other() {
        let (mut d, t) = ready(30.0);
        let right = Input { right: true, ..Input::default() };
        run(&mut d, [right, Input::default()], t, 2000);
        let gap = d.fighters[1].center() - d.fighters[0].center();
        assert!(gap >= HALF_BODY * 2.0 - 0.5, "gap {gap}");
    }

    #[test]
    fn a_punch_in_range_hurts_and_fills_the_meter() {
        let (mut d, t) = ready(18.0);
        let mut i = Input::default();
        tap(&mut i, PUNCH);
        let t = run(&mut d, [i, Input::default()], t, 260);
        assert_eq!(d.fighters[1].hp, MAX_HP - 7.0);
        assert_eq!(d.fighters[1].action, Action::Hurt);
        assert!(d.fighters[0].meter > 0.0 && d.fighters[1].meter > 0.0);
        // um toque, um soco só
        run(&mut d, [i, Input::default()], t, 1500);
        assert_eq!(d.fighters[1].hp, MAX_HP - 7.0);
    }

    #[test]
    fn a_punch_out_of_range_misses() {
        let (mut d, t) = ready(40.0);
        let mut i = Input::default();
        tap(&mut i, PUNCH);
        run(&mut d, [i, Input::default()], t, 600);
        assert_eq!(d.fighters[1].hp, MAX_HP);
    }

    #[test]
    fn blocking_takes_a_quarter() {
        let (mut d, t) = ready(18.0);
        let block = Input { block: true, ..Input::default() };
        let t = run(&mut d, [Input::default(), block], t, 50);
        assert_eq!(d.fighters[1].action, Action::Block);
        let mut i = Input::default();
        tap(&mut i, KICK);
        run(&mut d, [i, block], t, 600);
        assert_eq!(d.fighters[1].hp, MAX_HP - (11.0f32 / 4.0).round());
        assert_eq!(d.fighters[1].action, Action::Block);
    }

    #[test]
    fn jumping_dodges_the_laser() {
        let (mut d, t) = ready(28.0);
        let mut a = Input::default();
        tap(&mut a, LASER);
        let mut b = Input::default();
        let t = run(&mut d, [a, b], t, 120);
        tap(&mut b, JUMP);
        run(&mut d, [a, b], t, 600);
        assert_eq!(d.fighters[1].hp, MAX_HP, "pulou e o laser passou por baixo");
        // parado, leva
        let (mut d, t) = ready(28.0);
        run(&mut d, [a, Input::default()], t, 600);
        assert_eq!(d.fighters[1].hp, MAX_HP - 9.0);
    }

    #[test]
    fn the_laser_needs_to_cool_down() {
        let (mut d, t) = ready(28.0);
        let mut a = Input::default();
        tap(&mut a, LASER);
        let t = run(&mut d, [a, Input::default()], t, 900);
        tap(&mut a, LASER);
        run(&mut d, [a, Input::default()], t, 900);
        assert_eq!(d.fighters[1].hp, MAX_HP - 9.0);
    }

    #[test]
    fn the_special_needs_a_full_meter_and_hits_hard() {
        let (mut d, t) = ready(18.0);
        let mut a = Input::default();
        tap(&mut a, SPECIAL);
        let t = run(&mut d, [a, Input::default()], t, 900);
        assert_eq!(d.fighters[1].hp, MAX_HP);
        d.fighters[0].meter = 1.0;
        tap(&mut a, SPECIAL);
        run(&mut d, [a, Input::default()], t, 900);
        assert_eq!(d.fighters[1].hp, MAX_HP - 22.0);
        assert_eq!(d.fighters[0].meter, 22.0 / 50.0);
    }

    #[test]
    fn a_grab_goes_through_the_guard_and_throws_far() {
        let (mut d, t) = ready(16.0);
        let block = Input { block: true, ..Input::default() };
        let t = run(&mut d, [Input::default(), block], t, 50);
        let x0 = d.fighters[1].x;
        let mut a = Input::default();
        tap(&mut a, GRAB);
        let t = run(&mut d, [a, block], t, GRAB_MS + 40);
        assert_eq!(d.fighters[1].hp, MAX_HP - 12.0, "defender não adianta");
        assert_eq!(d.fighters[0].action, Action::Throw);
        assert!(d.fighters[1].y > 0.0, "saiu do chão");
        run(&mut d, [Input::default(); 2], t, 1500);
        assert!(d.fighters[1].x > x0 + 15.0, "voou longe: {} -> {}", x0, d.fighters[1].x);
        assert_eq!(d.fighters[0].action, Action::Guard);
        // de longe ou pulando, não pega
        let (mut d, t) = ready(30.0);
        run(&mut d, [a, Input::default()], t, 900);
        assert_eq!(d.fighters[1].hp, MAX_HP);
        let (mut d, t) = ready(16.0);
        let t = run(&mut d, [a, Input::default()], t, 150);
        let mut b = Input::default();
        tap(&mut b, JUMP);
        run(&mut d, [a, b], t, 900);
        assert_eq!(d.fighters[1].hp, MAX_HP, "pulou e escapou");
    }

    #[test]
    fn a_knockout_ends_with_a_winner() {
        let (mut d, mut t) = ready(18.0);
        d.fighters[1].hp = 5.0;
        let mut a = Input::default();
        tap(&mut a, PUNCH);
        t = run(&mut d, [a, Input::default()], t, 300);
        assert_eq!(d.outcome(), Some(Outcome::Winner(0)));
        assert_eq!(d.stage(), Stage::End);
        t = run(&mut d, [a, Input::default()], t, END_MS + 1500);
        assert_eq!(d.stage(), Stage::Over);
        assert_eq!(d.fighters[1].action, Action::Ko);
        assert_eq!(d.fighters[0].action, Action::Celebrate);
        let _ = t;
    }

    #[test]
    fn time_out_goes_to_who_has_more_life() {
        let (mut d, t) = ready(80.0);
        d.fighters[0].hp = 40.0;
        run(&mut d, [Input::default(); 2], t, ROUND_MS + 100);
        assert_eq!(d.outcome(), Some(Outcome::Winner(1)));
        let (mut d, t) = ready(80.0);
        run(&mut d, [Input::default(); 2], t, ROUND_MS + 100);
        assert_eq!(d.outcome(), Some(Outcome::Draw));
    }

    #[test]
    fn forfeit_gives_the_win_to_the_other() {
        let (mut d, t) = ready(80.0);
        d.forfeit(1, t);
        assert_eq!(d.outcome(), Some(Outcome::Winner(0)));
        assert_eq!(d.fighters[1].say, "desisto!");
    }

    #[test]
    fn the_bot_fights_to_the_end() {
        for seed in 1..12 {
            let mut d = Duel::new(0);
            let (mut a, mut b) = (Bot::new(seed), Bot::new(seed * 77));
            let mut t = 0;
            let mut seen = Vec::new();
            while d.stage() != Stage::Over && t < ROUND_MS + 20_000 {
                t += 16;
                let inputs = [a.input(&d, 0, t), b.input(&d, 1, t)];
                d.tick(inputs, t);
                for f in &d.fighters {
                    if !seen.contains(&f.action) {
                        seen.push(f.action);
                    }
                }
            }
            assert_eq!(d.stage(), Stage::Over, "semente {seed}");
            assert!(d.outcome().is_some());
            for act in [Action::Walk, Action::Punch, Action::Hurt] {
                assert!(seen.contains(&act), "semente {seed}: faltou {act:?}");
            }
        }
    }

    #[test]
    fn view_actions_round_trip() {
        for a in ACTIONS {
            assert_eq!(action_from(action_code(a) as u64), a);
        }
        assert_eq!(action_from(999), Action::Guard);
        let v = Duel::new(0).view();
        assert_eq!(v.fighters[0].hp, 1.0);
        assert!(v.fighters[0].x < v.fighters[1].x);
    }
}

/* ---------- Teclado ---------- */

/// Para que serve cada tecla no duelo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Left,
    Right,
    Block,
    Tap(usize),
    Quit,
}

/// Teclas do duelo (códigos de tecla do Windows): WASD + JKLIU, ou setas + espaço + ZXCVB.
pub fn key_for(vk: u16) -> Option<Key> {
    Some(match vk {
        0x41 | 0x25 => Key::Left,                 // A, ←
        0x44 | 0x27 => Key::Right,                // D, →
        0x53 | 0x28 => Key::Block,                // S, ↓
        0x57 | 0x26 | 0x20 => Key::Tap(JUMP),     // W, ↑, espaço
        0x4A | 0x5A => Key::Tap(PUNCH),           // J, Z
        0x4B | 0x58 => Key::Tap(KICK),            // K, X
        0x4C | 0x43 => Key::Tap(LASER),           // L, C
        0x49 | 0x56 => Key::Tap(SPECIAL),         // I, V
        0x55 | 0x42 => Key::Tap(GRAB),            // U, B
        0x1B => Key::Quit,                        // Esc
        _ => return None,
    })
}

/// O que está apertado agora (o Windows repete a tecla segurada: conta um toque só).
#[derive(Default)]
pub struct Pad {
    down: Vec<u16>,
    taps: [u8; BUTTONS],
}

impl Pad {
    /// Tecla apertada ou solta. `None` se não é tecla do jogo.
    pub fn key(&mut self, vk: u16, pressed: bool) -> Option<Key> {
        let k = key_for(vk)?;
        if pressed {
            if !self.down.contains(&vk) {
                self.down.push(vk);
                if let Key::Tap(b) = k {
                    self.taps[b] = self.taps[b].wrapping_add(1);
                }
            }
        } else {
            self.down.retain(|&v| v != vk);
        }
        Some(k)
    }

    /// Perdeu o foco: solta tudo (senão ele anda sozinho para sempre).
    pub fn release_all(&mut self) {
        self.down.clear();
    }

    pub fn input(&self) -> Input {
        let held = |want: Key| self.down.iter().any(|&vk| key_for(vk) == Some(want));
        Input { left: held(Key::Left), right: held(Key::Right), block: held(Key::Block), taps: self.taps }
    }
}

#[cfg(test)]
mod pad_tests {
    use super::*;

    #[test]
    fn held_keys_and_taps() {
        let mut p = Pad::default();
        assert_eq!(p.key(0x41, true), Some(Key::Left));
        assert!(p.input().left);
        // repetição do Windows não conta outro toque
        p.key(0x4A, true);
        p.key(0x4A, true);
        assert_eq!(p.input().taps[PUNCH], 1);
        p.key(0x4A, false);
        p.key(0x5A, true);
        assert_eq!(p.input().taps[PUNCH], 2, "Z também é soco");
        // A e ← juntos: soltar um ainda deixa andando
        p.key(0x25, true);
        p.key(0x41, false);
        assert!(p.input().left);
        p.release_all();
        assert!(!p.input().left);
        assert_eq!(p.key(0x1B, true), Some(Key::Quit));
        assert_eq!(p.key(0x55, true), Some(Key::Tap(GRAB)));
        assert_eq!(p.key(0x51, true), None);
    }
}
