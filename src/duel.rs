//! Duelo: dois Clawds controlados por gente (teclado), numa arena em cima da barra de tarefas.
//!
//! Aqui fica só a regra do jogo, sem Windows nem rede: posições, pulos, golpes, defesa, vida,
//! combos, golpes especiais, a barra de super, os rounds e quem ganhou. Um PC (o que convidou, ou
//! o seu no treino) roda o `Duel` e manda o `View` para o outro; os dois desenham o mesmo `View`,
//! então os dois veem a mesma luta.
//!
//! Como num jogo de luta: segurar para trás defende (agachado pega golpe baixo, em pé pega golpe
//! pulando), golpes leves emendam nos fortes e nos especiais (combo), e cada acerto congela a luta
//! um instantinho para sentir a pancada.
//!
//! Cada lutador (`fighters`) tem o seu corpo e golpes só dele (`moves`); os outros golpes são iguais
//! para todos. O computador do treino fica em `minds`.
//!
//! Medidas em pixels do sprite (o Clawd tem `sprite::W` de largura) e milissegundos.

pub mod fighters;
mod minds;
pub mod moves;
#[cfg(test)]
mod trials;

use crate::behavior::{self, Action};
use crate::ring::scenes::Scene;
use crate::sprite;
pub use fighters::{Who, FIGHTERS};
pub use minds::Bot;
use moves::Own;

/// Largura da arena.
pub const ARENA_W: f32 = 200.0;
/// Vida do Clawd (os outros têm a deles em `fighters`).
#[cfg(test)]
pub const MAX_HP: f32 = 100.0;
/// Barra de super: dois níveis (o tornado gasta um, o super gasta os dois).
pub const MAX_METER: f32 = 2.0;
/// Contagem antes do primeiro round ("3, 2, 1, já!").
const COUNTDOWN_MS: u64 = 3000;
/// Antes dos outros rounds ("ROUND 2… LUTEM!").
const NEXT_ROUND_MS: u64 = 2200;
/// Tempo de uma luta de um round só; acabou, ganha quem tem mais vida.
pub const ROUND_MS: u64 = 90_000;
/// Tempo de cada round numa melhor de 3 ou de 5.
pub const ROUNDS_MS: u64 = 60_000;
/// Fim de um round (com outros pela frente): mostra quem ganhou e recomeça.
const ROUND_END_MS: u64 = 3000;
/// Depois da luta toda, quanto mostra o resultado antes de acabar.
const END_MS: u64 = 3500;
/// Quanto a faixa do fim do round ("K.O.!", "TEMPO!") fica antes do resultado.
pub const BANNER_MS: u64 = 1400;

const GRAVITY: f32 = 0.0016;
/// Metade da largura do corpo (o sprite tem margem dos lados).
const HALF_BODY: f32 = 7.0;
/// Atrito do empurrão de quem apanha.
const FRICTION: f32 = 0.008;
/// Apertou durante um golpe: ainda vale se der para golpear logo depois.
const BUFFER_MS: u64 = 160;
const LAND_MS: u64 = 120;
/// Golpe que acertou (ou foi defendido) pode emendar no próximo até esse tempo depois.
const CANCEL_MS: u64 = 220;
/// Defendeu: fica preso na defesa um pouquinho.
const BLOCKSTUN_MS: u64 = 200;
/// O super congela a luta um pouco antes de sair (a tela escurece).
const FLASH_MS: u64 = 450;
/// Congelada de cada pancada: leve, forte, defendida.
const HITSTOP_MS: u64 = 70;
const HITSTOP_HEAVY_MS: u64 = 130;
const HITSTOP_BLOCK_MS: u64 = 45;
/// Quanto tempo o contador de combo fica na tela.
const COMBO_SHOW_MS: u64 = 1200;
/// Em que golpe do combo o outro cai de qualquer jeito.
const COMBO_FALL: u8 = 5;
/// Tremida da tela nos golpes fortes.
const SHAKE_MS: u64 = 260;

/// Botões de apertar (o resto é de segurar). Os que vêm de comando (↓ → + soco…) também têm
/// tecla de atalho.
pub const JUMP: usize = 0;
pub const PUNCH: usize = 1;
pub const KICK: usize = 2;
/// Bola de laser (↓ → + soco).
pub const FIREBALL: usize = 3;
/// Especial: tornado com uma barra, super com as duas.
pub const SPECIAL: usize = 4;
/// Agarra e arremessa (passa pela defesa, mas tem que estar colado).
pub const GRAB: usize = 5;
/// Gancho (→ ↓ → + soco).
pub const UPPER: usize = 6;
/// Rasteira giratória (↓ ← + chute).
pub const SWEEP: usize = 7;
/// Super (↓ → ↓ → + soco), precisa das duas barras.
pub const SUPER: usize = 8;
pub const BUTTONS: usize = 9;

/// O que o jogador está apertando. `taps` conta os toques de cada botão (dá a volta no 255),
/// assim um toque rápido não se perde nem se repete, mesmo se um pacote da rede sumir.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub left: bool,
    pub right: bool,
    /// Segurando para baixo: agacha.
    pub down: bool,
    pub taps: [u8; BUTTONS],
}

/// Quantos rounds: 1 (luta única), melhor de 3 ou melhor de 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub rounds: u8,
}

impl Rules {
    pub fn new(rounds: u8) -> Rules {
        Rules { rounds: match rounds { 0 | 1 => 1, 2 | 3 => 3, _ => 5 } }
    }

    /// Rounds que precisa ganhar.
    pub fn need(self) -> u8 {
        self.rounds / 2 + 1
    }

    fn round_ms(self) -> u64 {
        if self.rounds == 1 {
            ROUND_MS
        } else {
            ROUNDS_MS
        }
    }

    /// Para o convite e o placar ("melhor de 3").
    pub fn label(self) -> String {
        if self.rounds == 1 {
            "luta única".into()
        } else {
            format!("melhor de {}", self.rounds)
        }
    }
}

impl Default for Rules {
    fn default() -> Rules {
        Rules::new(1)
    }
}

/// Onde o golpe pega (e como defende).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zone {
    /// Defende em pé ou agachado.
    Mid,
    /// Só defende agachado.
    Low,
    /// Golpe pulando: só defende em pé.
    Overhead,
    /// Agarrão: não dá para defender (pular escapa).
    Throw,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Punch,
    Kick,
    LowPunch,
    LowKick,
    /// Solta a bola de laser (quem acerta é a bola).
    Fireball,
    /// Gancho: sobe batendo, pega quem pula, começa invencível.
    Upper,
    /// Rasteira giratória: baixa, derruba.
    Sweep,
    /// Tornado (gasta uma barra).
    Spin,
    /// Super laser (gasta as duas barras): pega a arena inteira para a frente.
    Super,
    /// Agarra; pegou, arremessa por cima da cabeça.
    Throw,
    /// Golpe que só um lutador tem.
    Own(Own),
}

/// Agarrão: quanto dura a pegada e o arremesso depois dela.
const GRAB_MS: u64 = 380;
const THROW_MS: u64 = 500;

impl Move {
    fn action(self) -> Action {
        match self {
            Move::Punch => Action::Punch,
            Move::Kick => Action::Kick,
            Move::LowPunch => Action::LowPunch,
            Move::LowKick => Action::LowKick,
            Move::Fireball => Action::Fireball,
            Move::Upper => Action::Uppercut,
            Move::Sweep => Action::Sweep,
            Move::Spin => Action::Spin,
            Move::Super => Action::Super,
            Move::Throw => Action::Grab,
            Move::Own(o) => o.spec().action,
        }
    }

    /// Duração da animação no sprite (o golpe pode ser mais rápido: a animação acompanha).
    fn anim_ms(self) -> u64 {
        match self {
            Move::Punch => behavior::PUNCH_MS,
            Move::Kick => behavior::KICK_MS,
            Move::LowPunch => behavior::LOW_PUNCH_MS,
            Move::LowKick => behavior::LOW_KICK_MS,
            Move::Fireball => behavior::FIREBALL_MS,
            Move::Upper => behavior::UPPERCUT_MS,
            Move::Sweep => behavior::SWEEP_MS,
            Move::Spin => behavior::SPIN_MS,
            Move::Super => behavior::SUPER_MS,
            Move::Throw => GRAB_MS + THROW_MS,
            Move::Own(o) => o.spec().total,
        }
    }

    fn total_ms(self) -> u64 {
        match self {
            Move::Punch => 340,
            Move::Kick => 460,
            Move::LowPunch => 300,
            Move::LowKick => 460,
            Move::Fireball => 620,
            Move::Upper => 700,
            Move::Sweep => 700,
            Move::Spin => 750,
            Move::Super => behavior::SUPER_MS,
            Move::Throw => GRAB_MS + THROW_MS,
            Move::Own(o) => o.spec().total,
        }
    }

    /// Quando acerta, depois de começar (bate com a animação).
    fn impact_ms(self) -> u64 {
        match self {
            Move::Punch => 136,
            Move::Kick => 253,
            Move::LowPunch => 120,
            Move::LowKick => 190,
            // a bola sai das mãos
            Move::Fireball => 250,
            Move::Upper => 110,
            Move::Sweep => 330,
            Move::Spin => 263,
            Move::Super => 400,
            Move::Throw => GRAB_MS,
            Move::Own(o) => o.spec().impact,
        }
    }

    fn damage(self) -> f32 {
        match self {
            Move::Punch => 6.0,
            Move::Kick => 10.0,
            Move::LowPunch => 5.0,
            Move::LowKick => 8.0,
            Move::Fireball => 9.0,
            Move::Upper => 14.0,
            Move::Sweep => 11.0,
            Move::Spin => 18.0,
            Move::Super => 32.0,
            Move::Throw => 12.0,
            Move::Own(o) => o.spec().damage,
        }
    }

    /// Alcance a partir do meio de quem bate, para a frente (o tornado pega dos dois lados).
    fn reach(self) -> f32 {
        match self {
            Move::Punch => 15.0,
            Move::Kick => 18.0,
            Move::LowPunch => 15.0,
            Move::LowKick => 19.0,
            Move::Fireball => 0.0,
            Move::Upper => 15.0,
            Move::Sweep => 21.0,
            Move::Spin => 18.0,
            Move::Super => ARENA_W,
            Move::Throw => 11.0,
            // (cada um sabe o seu, que muda com o tempo)
            Move::Own(_) => 0.0,
        }
    }

    /// Diferença de altura que ainda acerta.
    fn height(self) -> f32 {
        match self {
            Move::LowPunch | Move::LowKick | Move::Sweep => 6.0,
            // pega quem pula
            Move::Upper => 30.0,
            Move::Super => 40.0,
            // só pega quem está no chão (pular escapa)
            Move::Throw => 3.0,
            Move::Own(o) => o.spec().height,
            _ => 12.0,
        }
    }

    /// Atordoado depois de apanhar (sem cair).
    fn stun_ms(self) -> u64 {
        match self {
            Move::Punch => 340,
            Move::LowPunch => 320,
            Move::LowKick => 380,
            Move::Own(o) => o.spec().stun,
            _ => 420,
        }
    }

    /// Derruba quem leva.
    fn knocks_down(self) -> bool {
        match self {
            Move::Own(o) => o.spec().down,
            _ => matches!(self, Move::Upper | Move::Sweep | Move::Spin | Move::Super | Move::Throw),
        }
    }

    /// Golpe especial: tira um pouquinho mesmo defendido.
    fn special(self) -> bool {
        matches!(self, Move::Fireball | Move::Upper | Move::Sweep | Move::Spin | Move::Super | Move::Own(_))
    }

    /// Pode emendar `next` logo depois de acertar este (combo).
    fn chains_into(self, next: Move) -> bool {
        match self {
            Move::Punch | Move::LowPunch => next != Move::Throw,
            Move::Kick | Move::LowKick => next.special(),
            _ => false,
        }
    }

    fn shout(self) -> Option<&'static str> {
        Some(match self {
            Move::Fireball => "bola de laser!",
            Move::Upper => "gancho!",
            Move::Sweep => "rasteira!",
            Move::Spin => "tornado!",
            Move::Super => "SUPER LASER!!",
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Strike {
    mv: Move,
    started: u64,
    landed: bool,
    /// Começou no ar (voadora pulando: só defende em pé).
    air: bool,
    /// Golpe próprio: quantas partes já saíram (os três arranhões, o salto do bote).
    step: u8,
    /// Quando acertou ou foi defendido (dá para emendar o próximo até `CANCEL_MS` depois).
    hit_at: Option<u64>,
}

impl Strike {
    /// Pulando, o golpe sai rápido (senão pousa antes de bater).
    fn impact_ms(&self) -> u64 {
        if self.air {
            self.mv.impact_ms().min(140)
        } else {
            self.mv.impact_ms()
        }
    }

    fn zone(&self) -> Zone {
        match self.mv {
            Move::LowKick | Move::Sweep => Zone::Low,
            Move::Throw => Zone::Throw,
            Move::Own(o) => o.spec().zone,
            Move::Punch | Move::Kick if self.air => Zone::Overhead,
            _ => Zone::Mid,
        }
    }
}

/// O que anda pela arena: a bola de laser de sempre, o barril do pirata e o tiro do astronauta.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShotKind {
    #[default]
    Laser,
    Barrel,
    Star,
}

/// Na ordem do código que vai pela rede.
pub const SHOTS: [ShotKind; 3] = [ShotKind::Laser, ShotKind::Barrel, ShotKind::Star];

pub fn shot_code(k: ShotKind) -> u8 {
    SHOTS.iter().position(|&x| x == k).unwrap_or(0) as u8
}

/// Código que esta versão não conhece vira a bola de sempre.
pub fn shot_from(n: u64) -> ShotKind {
    SHOTS.get(n as usize).copied().unwrap_or_default()
}

impl ShotKind {
    fn speed(self) -> f32 {
        match self {
            ShotKind::Laser => 0.14,
            ShotKind::Barrel => 0.085,
            ShotKind::Star => 0.12,
        }
    }

    /// Quanto desce por ms.
    fn fall(self) -> f32 {
        if self == ShotKind::Star {
            0.1
        } else {
            0.0
        }
    }

    /// Altura do meio da bola que anda reto: quem pula mais que isso passa por cima.
    pub fn height(self) -> f32 {
        if self == ShotKind::Barrel {
            4.0
        } else {
            8.0
        }
    }

    fn mv(self) -> Move {
        match self {
            ShotKind::Laser => Move::Fireball,
            ShotKind::Barrel => Move::Own(Own::Barrel),
            ShotKind::Star => Move::Own(Own::Star),
        }
    }
}

/// Bola andando pela arena.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shot {
    /// Meio da bola.
    x: f32,
    y: f32,
    dir: i8,
    kind: ShotKind,
}

#[derive(Clone, Debug)]
pub struct Fighter {
    pub who: Who,
    /// Borda esquerda do sprite, de 0 a `ARENA_W - sprite::W`.
    pub x: f32,
    /// Altura dos pés acima do chão.
    pub y: f32,
    vx: f32,
    vy: f32,
    pub facing: i8,
    pub hp: f32,
    /// Barra de super, de 0 a `MAX_METER`: enche batendo e apanhando.
    pub meter: f32,
    /// Rounds ganhos.
    pub wins: u8,
    action: Action,
    since: u64,
    strike: Option<Strike>,
    stun_until: u64,
    land_until: u64,
    taps: [u8; BUTTONS],
    queued: Option<(usize, u64)>,
    /// Segurando para trás (defende se vier golpe).
    back: bool,
    /// Agachado.
    crouch: bool,
    /// Segurando para baixo (no ar também).
    low: bool,
    /// Astronauta: ainda tem o jato deste pulo.
    fuel: bool,
    /// Voando depois de um golpe que derruba; cai no chão e levanta.
    knocked: bool,
    /// Caído no chão até essa hora (sem levar golpe).
    down_until: u64,
    /// Ninguém acerta até essa hora (começo do gancho, levantando).
    inv_until: u64,
    /// Golpes seguidos que levou sem se recuperar (o combo do outro).
    combo: u8,
    /// Combo que está fazendo agora (para o contador na tela) e quando acertou o último.
    hits: u8,
    hits_at: u64,
    shot: Option<Shot>,
    say: String,
    say_n: u32,
}

impl Fighter {
    fn new(who: Who, x: f32, facing: i8) -> Fighter {
        Fighter {
            who,
            x,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            facing,
            hp: who.stats().hp,
            meter: 0.0,
            wins: 0,
            action: Action::Guard,
            since: 0,
            strike: None,
            stun_until: 0,
            land_until: 0,
            taps: [0; BUTTONS],
            queued: None,
            back: false,
            crouch: false,
            low: false,
            fuel: true,
            knocked: false,
            down_until: 0,
            inv_until: 0,
            combo: 0,
            hits: 0,
            hits_at: 0,
            shot: None,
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

    fn floored(&self) -> bool {
        self.knocked || self.action == Action::Floored
    }

    fn can_act(&self, now: u64) -> bool {
        self.strike.is_none() && now >= self.stun_until && !self.floored()
    }

    /// Ninguém acerta agora (começo do gancho, caído, levantando).
    fn untouchable(&self, now: u64) -> bool {
        now < self.inv_until || self.floored()
    }

    fn gain(&mut self, amount: f32) {
        let before = self.meter;
        self.meter = (self.meter + amount).min(MAX_METER);
        if before < MAX_METER && self.meter >= MAX_METER {
            self.shout("super pronto!");
        } else if before < 1.0 && self.meter >= 1.0 {
            self.shout("especial pronto!");
        }
    }
}

/// Como acabou.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// 0 = o lutador da esquerda (quem convidou), 1 = o da direita.
    Winner(usize),
    Draw,
}

/// Como acabou o round (para a faixa grande).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Finish {
    Ko,
    /// Nocaute sem levar nenhum golpe.
    Perfect,
    Time,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Countdown,
    Fight,
    /// Acabou um round e ainda tem outro: mostrando quem ganhou.
    RoundEnd,
    /// Acabou a luta: mostrando o resultado.
    End,
    Over,
}

/// Um lutador do jeito que aparece na tela.
#[derive(Clone, Debug, PartialEq)]
pub struct FighterView {
    pub who: Who,
    pub x: f32,
    pub y: f32,
    pub facing: i8,
    pub action: Action,
    /// Há quanto tempo está nessa ação (para a animação).
    pub t: u64,
    /// 0 a 1.
    pub hp: f32,
    /// 0 a `MAX_METER`.
    pub meter: f32,
    /// Última fala e um contador (muda a cada fala nova).
    pub say: String,
    pub say_n: u32,
    /// Combo que está fazendo (mostra a partir de 2).
    pub hits: u8,
    pub wins: u8,
}

/// Faísca do último golpe que pegou.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spark {
    pub x: f32,
    /// Altura acima do chão.
    pub y: f32,
    /// 0 = pancada, 1 = defendido, 2 = pancada forte, 3 = aguentou sem parar.
    pub kind: u8,
    /// Há quanto tempo (ms).
    pub age: u64,
}

/// Bola de laser (ou barril, ou tiro) na tela.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotView {
    pub kind: ShotKind,
    pub x: f32,
    /// Altura do meio acima do chão.
    pub y: f32,
    pub dir: i8,
    /// De quem é (para a cor).
    pub owner: usize,
}

/// Tudo que é preciso para desenhar a luta (vai pela rede para o outro PC).
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// O cenário atrás (só para ver: não muda a luta).
    pub scene: Scene,
    pub stage: Stage,
    /// Contagem: segundos até começar. Luta: segundos que faltam.
    pub secs: u32,
    pub outcome: Option<Outcome>,
    pub fighters: [FighterView; 2],
    /// Round atual (começa em 1) e quantos precisa ganhar.
    pub round: u8,
    pub need: u8,
    /// Como acabou o último round (enquanto mostra o fim).
    pub finish: Option<Finish>,
    /// Há quanto tempo está nessa etapa (ms).
    pub stage_t: u64,
    pub shots: Vec<ShotView>,
    pub spark: Option<Spark>,
    /// Tremida da tela agora (pixels do sprite, para os lados).
    pub shake: f32,
    /// Quem está soltando o super (a tela escurece).
    pub flash: Option<usize>,
}

pub struct Duel {
    pub fighters: [Fighter; 2],
    scene: Scene,
    rules: Rules,
    round: u8,
    stage: Stage,
    stage_at: u64,
    outcome: Option<Outcome>,
    finish: Option<Finish>,
    /// Lutador nocauteado, voando até cair.
    ko: Option<usize>,
    /// Relógio do jogo (para nas pancadas e no super).
    now: u64,
    /// Último relógio de verdade que chegou no `tick`.
    real: u64,
    /// Luta congelada até essa hora (relógio de verdade).
    freeze_until: u64,
    flash: Option<usize>,
    spark: Option<(f32, f32, u8, u64)>,
    /// Tremida: quando começou (relógio de verdade) e a força.
    shake: (u64, f32),
}

impl Duel {
    #[cfg(test)]
    pub fn new(now: u64) -> Duel {
        Duel::with_rules(Rules::default(), now)
    }

    /// Clawd contra Clawd, no ringue de sempre.
    #[cfg(test)]
    pub fn with_rules(rules: Rules, now: u64) -> Duel {
        Duel::between([Who::Clawd; 2], Scene::Ring, rules, now)
    }

    pub fn between(who: [Who; 2], scene: Scene, rules: Rules, now: u64) -> Duel {
        let mut d = Duel {
            fighters: [Fighter::new(who[0], 0.0, 1), Fighter::new(who[1], 0.0, -1)],
            scene,
            rules,
            round: 1,
            stage: Stage::Countdown,
            stage_at: now,
            outcome: None,
            finish: None,
            ko: None,
            now,
            real: now,
            freeze_until: 0,
            flash: None,
            spark: None,
            shake: (0, 0.0),
        };
        d.place(now);
        d
    }

    /// Cada um no seu canto, de vida cheia (a barra de super continua).
    fn place(&mut self, now: u64) {
        let starts = [(ARENA_W * 0.22, 1), (ARENA_W * 0.78 - sprite::W, -1)];
        for (f, (x, facing)) in self.fighters.iter_mut().zip(starts) {
            let (meter, wins, taps, say, say_n) = (f.meter, f.wins, f.taps, std::mem::take(&mut f.say), f.say_n);
            *f = Fighter::new(f.who, x, facing);
            (f.meter, f.wins, f.taps, f.say, f.say_n) = (meter, wins, taps, say, say_n);
            f.since = now;
        }
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    #[cfg(test)]
    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// Alguém desistiu (Esc, fechou o app, a rede caiu): o outro ganha.
    pub fn forfeit(&mut self, who: usize, _now: u64) {
        if matches!(self.stage, Stage::End | Stage::Over) {
            return;
        }
        self.freeze_until = 0;
        self.flash = None;
        self.end_match(Outcome::Winner(1 - who), self.now);
        self.fighters[who].shout("desisto!");
    }

    /// Acabou a luta toda.
    fn end_match(&mut self, outcome: Outcome, now: u64) {
        self.outcome = Some(outcome);
        self.stage = Stage::End;
        self.stage_at = now;
        self.celebrate(Some(outcome), now, "venci!");
    }

    /// Quem ganhou comemora, quem perdeu fica atordoado.
    fn celebrate(&mut self, outcome: Option<Outcome>, now: u64, line: &str) {
        for (i, f) in self.fighters.iter_mut().enumerate() {
            f.strike = None;
            f.queued = None;
            f.shot = None;
            match outcome {
                Some(Outcome::Winner(w)) if w == i => {
                    if f.grounded() && !f.floored() {
                        f.set(Action::Celebrate, now);
                    }
                    f.shout(line);
                }
                Some(Outcome::Winner(_)) if self.ko != Some(i) && !f.floored() => f.set(Action::Hurt, now),
                Some(Outcome::Draw) => {
                    if !f.floored() {
                        f.set(Action::Guard, now);
                    }
                    f.shout("empate!");
                }
                _ => {}
            }
        }
    }

    /// Acabou um round: conta o ponto e vê se acabou a luta.
    fn end_round(&mut self, winner: Outcome, finish: Finish, now: u64) {
        self.finish = Some(finish);
        self.freeze_until = 0;
        self.flash = None;
        match winner {
            Outcome::Winner(w) => self.fighters[w].wins += 1,
            Outcome::Draw => {
                for f in self.fighters.iter_mut() {
                    f.wins += 1;
                }
            }
        }
        let need = self.rules.need();
        let done = [self.fighters[0].wins >= need, self.fighters[1].wins >= need];
        let outcome = match done {
            [true, true] => Some(Outcome::Draw),
            [true, false] => Some(Outcome::Winner(0)),
            [false, true] => Some(Outcome::Winner(1)),
            [false, false] => None,
        };
        match outcome {
            Some(o) => self.end_match(o, now),
            None => {
                self.stage = Stage::RoundEnd;
                self.stage_at = now;
                self.celebrate(Some(winner), now, "ganhei o round!");
            }
        }
        if finish == Finish::Time {
            for f in self.fighters.iter_mut() {
                if !f.say.starts_with("venci") && !f.say.starts_with("ganhei") {
                    f.shout("acabou o tempo…");
                }
            }
        }
    }

    fn countdown_ms(&self) -> u64 {
        if self.round == 1 {
            COUNTDOWN_MS
        } else {
            NEXT_ROUND_MS
        }
    }

    /// Um passo da luta com o que cada um está apertando. `real`: relógio de verdade (ms).
    pub fn tick(&mut self, inputs: [Input; 2], real: u64) {
        let dt_real = real.saturating_sub(self.real);
        self.real = real;
        if real < self.freeze_until {
            // congelado: o que apertar agora fica guardado para quando voltar
            if self.stage == Stage::Fight {
                for (i, input) in inputs.iter().enumerate() {
                    self.read_taps(i, input);
                }
            }
            return;
        }
        self.flash = None;
        self.now += dt_real;
        let now = self.now;
        // a física anda no máximo 50 ms por passo (o Windows às vezes atrasa o relógio)
        let dt = dt_real.min(50) as f32;
        match self.stage {
            Stage::Countdown => {
                if now >= self.stage_at + self.countdown_ms() {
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
                self.shots(dt, now);
                self.strikes(now);
                self.face_each_other();
                if self.stage == Stage::Fight && now >= self.stage_at + self.rules.round_ms() {
                    // (cada um tem a sua vida: vale quanto sobra da barra)
                    let [a, b] = [0, 1].map(|i| self.fighters[i].hp / self.fighters[i].who.stats().hp * 100.0);
                    let winner = if (a - b).abs() < 0.5 { Outcome::Draw } else { Outcome::Winner(if a > b { 0 } else { 1 }) };
                    self.end_round(winner, Finish::Time, now);
                }
            }
            Stage::RoundEnd | Stage::End => {
                self.physics(dt, now);
                if let Some(l) = self.ko {
                    let f = &mut self.fighters[l];
                    if f.grounded() && f.action != Action::Ko {
                        f.knocked = false;
                        f.set(Action::Ko, now);
                        if let Some(w) = self.winner_now() {
                            let wf = &mut self.fighters[w];
                            if wf.grounded() {
                                wf.set(Action::Celebrate, now);
                            }
                        }
                    }
                }
                // o nocauteado precisa ter caído (ou desiste de esperar 3 s depois)
                let down = self.ko.is_none_or(|l| self.fighters[l].action == Action::Ko);
                let wait = if self.stage == Stage::End { END_MS } else { ROUND_END_MS };
                if now >= self.stage_at + wait && (down || now >= self.stage_at + wait + 3000) {
                    if self.stage == Stage::End {
                        self.stage = Stage::Over;
                    } else {
                        self.next_round(now);
                    }
                }
            }
            Stage::Over => {}
        }
    }

    /// Quem ganhou o round que acabou de acabar.
    fn winner_now(&self) -> Option<usize> {
        let l = self.ko?;
        Some(1 - l)
    }

    fn next_round(&mut self, now: u64) {
        self.round += 1;
        self.ko = None;
        self.finish = None;
        self.spark = None;
        self.place(now);
        self.stage = Stage::Countdown;
        self.stage_at = now;
    }

    /// Toques novos (contador andou) vão para a fila.
    fn read_taps(&mut self, i: usize, input: &Input) {
        let now = self.now;
        let f = &mut self.fighters[i];
        for b in 0..BUTTONS {
            if input.taps[b] != f.taps[b] {
                f.queued = Some((b, now + BUFFER_MS));
            }
        }
        f.taps = input.taps;
    }

    /// O golpe que o botão faz agora (`None`: não dá; `Some(None)`: não é golpe, já tratou).
    fn pick_move(&mut self, i: usize, b: usize, now: u64) -> Option<Option<Move>> {
        let f = &mut self.fighters[i];
        let grounded = f.grounded();
        if let Some(own) = f.who.own(b, grounded, f.low) {
            // um tiro de cada vez
            return if own.shot().is_some() && f.shot.is_some() { None } else { Some(Some(Move::Own(own))) };
        }
        if b == JUMP && !grounded && f.who == Who::Astronaut {
            return f.jet(now).then_some(None);
        }
        let mv = match b {
            PUNCH if !grounded => Move::Punch,
            KICK if !grounded => Move::Kick,
            PUNCH if f.crouch => Move::LowPunch,
            KICK if f.crouch => Move::LowKick,
            PUNCH => Move::Punch,
            KICK => Move::Kick,
            _ if !grounded => return None,
            FIREBALL if f.shot.is_some() => return None,
            FIREBALL => Move::Fireball,
            UPPER => Move::Upper,
            SWEEP => Move::Sweep,
            GRAB => Move::Throw,
            SUPER | SPECIAL if f.meter >= MAX_METER => Move::Super,
            SPECIAL if f.meter >= 1.0 => f.who.special(),
            SUPER | SPECIAL => {
                f.queued = None;
                f.shout(if b == SUPER { "super não tá pronto!" } else { "especial não tá pronto!" });
                return Some(None);
            }
            JUMP => {
                if f.strike.is_some() {
                    return None;
                }
                f.vy = -f.who.stats().jump;
                f.y = 0.01;
                f.queued = None;
                f.set(Action::Fall, now);
                return Some(None);
            }
            _ => return None,
        };
        Some(Some(mv))
    }

    fn start(&mut self, i: usize, mv: Move, now: u64) {
        let f = &mut self.fighters[i];
        let grounded = f.grounded();
        f.queued = None;
        f.crouch = false;
        f.strike = Some(Strike { mv, started: now, landed: false, air: !grounded, step: 0, hit_at: None });
        f.action = mv.action();
        f.since = now;
        if grounded {
            f.vx = 0.0;
        }
        match mv {
            Move::Spin | Move::Own(Own::Axe) => f.meter = (f.meter - 1.0).max(0.0),
            Move::Super => f.meter = 0.0,
            _ => {}
        }
        if let Some(line) = f.who.shout(mv) {
            f.shout(line);
        }
        match mv {
            Move::Upper => {
                // (quem cai mais devagar sai mais devagar, para não sumir lá em cima)
                f.vy = -0.36 * (f.who.stats().gravity / GRAVITY).sqrt();
                f.y = 0.01;
                f.vx = f.facing as f32 * 0.03;
                f.inv_until = now + 180;
            }
            Move::Sweep => f.vx = f.facing as f32 * 0.02,
            Move::Super => {
                // a tela escurece e a luta para um pouco
                self.freeze_until = self.real + FLASH_MS;
                self.flash = Some(i);
            }
            _ => {}
        }
    }

    fn control(&mut self, i: usize, input: &Input, now: u64) {
        self.read_taps(i, input);
        let threat = {
            let foe = &self.fighters[1 - i];
            foe.strike.is_some_and(|s| !s.landed) || foe.shot.is_some()
        };
        let f = &mut self.fighters[i];
        if f.queued.is_some_and(|(_, until)| now > until) {
            f.queued = None;
        }
        let dir = input.right as i8 - input.left as i8;
        f.back = dir != 0 && dir == -f.facing;
        f.low = input.down;
        // emendar: o golpe acertou há pouco e o próximo combina com ele
        let cancel = f.strike.filter(|s| s.hit_at.is_some_and(|h| now <= h + CANCEL_MS));
        if !(f.can_act(now) || cancel.is_some() && now >= f.stun_until) {
            return;
        }
        let grounded = f.grounded();
        if cancel.is_none() {
            f.crouch = grounded && input.down;
        }
        if let Some((b, _)) = f.queued {
            match self.pick_move(i, b, now) {
                Some(Some(mv)) if cancel.is_none_or(|s| s.mv.chains_into(mv)) => {
                    self.start(i, mv, now);
                    return;
                }
                Some(None) => return,
                Some(Some(_)) => {}
                None => {
                    if cancel.is_none() {
                        self.fighters[i].queued = None;
                    }
                }
            }
        }
        let f = &mut self.fighters[i];
        if cancel.is_some() {
            return;
        }
        let body = f.who.stats();
        if grounded {
            if f.crouch {
                f.vx = 0.0;
                f.set(if f.back && threat { Action::LowBlock } else { Action::Crouch }, now);
            } else if f.back && threat {
                f.vx = 0.0;
                f.set(Action::Block, now);
            } else if dir != 0 {
                f.vx = dir as f32 * if f.back { body.back } else { body.walk };
                f.set(Action::Walk, now);
            } else {
                f.vx = 0.0;
                if now >= f.land_until {
                    f.set(Action::Guard, now);
                }
            }
        } else {
            // no ar dá para mudar um pouco de direção
            f.vx = dir as f32 * body.air;
        }
    }

    fn physics(&mut self, dt: f32, now: u64) {
        let max_x = ARENA_W - sprite::W;
        let fighting = self.stage == Stage::Fight;
        for f in self.fighters.iter_mut() {
            let stunned = now < f.stun_until || matches!(f.action, Action::Hurt | Action::Ko) || f.knocked;
            f.x += f.vx * dt;
            if stunned && f.grounded() {
                // empurrão de quem apanhou vai parando
                let slow = (1.0 - FRICTION * dt).max(0.0);
                f.vx *= slow;
            }
            if !f.grounded() {
                f.vy += if f.knocked { GRAVITY } else { f.who.stats().gravity } * dt;
                f.y -= f.vy * dt;
                if f.action == Action::Jet && f.vy >= 0.0 {
                    f.set(Action::Fall, now);
                }
                if f.y <= 0.0 {
                    f.y = 0.0;
                    f.vy = 0.0;
                    f.touchdown(now);
                    if f.knocked && f.hp > 0.0 {
                        // caiu: fica no chão um pouco e levanta
                        f.knocked = false;
                        f.vx = 0.0;
                        f.set(Action::Floored, now);
                        f.down_until = now + behavior::FLOORED_MS;
                        f.stun_until = f.down_until;
                        f.inv_until = f.down_until + 150;
                    } else if f.hp > 0.0 {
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
        if gap.abs() < min && (a.y - b.y).abs() < 10.0 && self.ko.is_none() && !a.floored() && !b.floored() {
            let push = (min - gap.abs()) / 2.0;
            let s = if gap >= 0.0 { 1.0 } else { -1.0 };
            a.x -= push * s;
            b.x += push * s;
            for f in [a, b] {
                f.x = f.x.clamp(0.0, max_x);
            }
        }
        for f in self.fighters.iter_mut() {
            // terminou o golpe ou o susto: volta à guarda
            if let Some(s) = f.strike {
                if now >= s.started + s.mv.total_ms() {
                    f.strike = None;
                    f.set(if f.grounded() { Action::Guard } else { Action::Fall }, now);
                }
            }
            if f.action == Action::Hurt && now >= f.stun_until && !f.knocked && fighting {
                f.set(if f.grounded() { Action::Guard } else { Action::Fall }, now);
            }
            if f.action == Action::Floored && now >= f.down_until && fighting {
                f.set(Action::Guard, now);
            }
            if matches!(f.action, Action::Block | Action::LowBlock) && now >= f.stun_until && !f.back {
                f.set(Action::Guard, now);
            }
            if f.action == Action::Land && now >= f.land_until && f.strike.is_none() {
                f.set(Action::Guard, now);
            }
            // recuperou: o combo do outro acabou
            if f.can_act(now) {
                f.combo = 0;
            }
        }
    }

    /// As bolas de laser andam, se batem e acertam.
    fn shots(&mut self, dt: f32, now: u64) {
        for f in self.fighters.iter_mut() {
            if let Some(s) = f.shot.as_mut() {
                s.x += s.dir as f32 * s.kind.speed() * dt;
                s.y -= s.kind.fall() * dt;
                if s.x < -4.0 || s.x > ARENA_W + 4.0 || s.y <= 0.0 {
                    f.shot = None;
                }
            }
        }
        if let (Some(a), Some(b)) = (self.fighters[0].shot, self.fighters[1].shot) {
            if a.dir != b.dir && (a.y - b.y).abs() < 6.0 && ((a.x - b.x).abs() < 5.0 || (a.x - b.x).signum() as i8 == a.dir) {
                // bateram uma na outra: somem as duas
                self.fighters[0].shot = None;
                self.fighters[1].shot = None;
                self.spark = Some(((a.x + b.x) / 2.0, (a.y + b.y) / 2.0, 1, self.real));
            }
        }
        for a in 0..2 {
            let Some(s) = self.fighters[a].shot else { continue };
            let def = &self.fighters[1 - a];
            if (s.x - def.center()).abs() > HALF_BODY + 2.0 || def.y > s.y + 1.0 || s.y > def.y + sprite::H || def.untouchable(now) {
                continue;
            }
            self.fighters[a].shot = None;
            let strike = Strike { mv: s.kind.mv(), started: now, landed: true, air: false, step: 0, hit_at: None };
            self.hit(a, strike, (s.x, s.y), now);
            if self.stage != Stage::Fight {
                return;
            }
        }
    }

    fn strikes(&mut self, now: u64) {
        for a in 0..2 {
            let Some(s) = self.fighters[a].strike else { continue };
            if let Move::Own(o) = s.mv {
                self.own_strike(a, s, o, now);
                if self.stage != Stage::Fight {
                    return;
                }
                continue;
            }
            if s.landed || now < s.started + s.impact_ms() {
                continue;
            }
            if let Some(f) = self.fighters[a].strike.as_mut() {
                f.landed = true;
            }
            if s.mv == Move::Fireball {
                let f = &mut self.fighters[a];
                let kind = ShotKind::Laser;
                f.shot = Some(Shot { x: f.center() + f.facing as f32 * 10.0, y: kind.height(), dir: f.facing, kind });
                continue;
            }
            let d = 1 - a;
            let (att, def) = (&self.fighters[a], &self.fighters[d]);
            let ahead = (def.center() - att.center()) * att.facing as f32;
            let longer = if matches!(s.mv, Move::Punch | Move::Kick | Move::LowPunch | Move::LowKick) { att.who.stats().reach } else { 0.0 };
            let reach = s.mv.reach() + longer + HALF_BODY;
            let in_front = if s.mv == Move::Spin { ahead.abs() <= reach } else { ahead > -2.0 && ahead <= reach };
            if !in_front || (att.y - def.y).abs() > s.mv.height() || def.untouchable(now) {
                continue;
            }
            // agarrão não pega quem está apanhando (senão vira um agarrão atrás do outro)
            if s.mv == Move::Throw && (now < def.stun_until || !def.grounded()) {
                continue;
            }
            let at = (att.center() + att.facing as f32 * (s.mv.reach().min(16.0) - 2.0), att.y + 8.0);
            self.hit(a, s, at, now);
            if self.stage != Stage::Fight {
                return;
            }
        }
    }

    /// Golpe `s` de `a` pegou no outro: defendeu ou levou.
    fn hit(&mut self, a: usize, s: Strike, at: (f32, f32), now: u64) {
        let d = 1 - a;
        let toward_attacker = if self.fighters[a].center() >= self.fighters[d].center() { 1 } else { -1 };
        let def = &self.fighters[d];
        let zone = s.zone();
        let can_block = def.grounded() && def.strike.is_none() && def.action != Action::Hurt && def.facing == toward_attacker && def.back;
        let blocked = can_block
            && match zone {
                Zone::Mid => true,
                Zone::Low => def.crouch,
                Zone::Overhead => !def.crouch,
                Zone::Throw => false,
            };
        // combo: cada golpe a mais tira um pouco menos
        let n = if blocked { 0 } else { def.combo.saturating_add(1) };
        let scale = if n >= 3 { (1.0 - 0.1 * (n - 2) as f32).max(0.5) } else { 1.0 };
        let mut damage = s.mv.damage() * self.fighters[a].who.stats().power * scale;
        if blocked {
            damage = if s.mv.special() { damage / 4.0 } else { 0.0 };
        }
        let heavy = s.mv.knocks_down() || s.mv == Move::Kick;
        let away = -(toward_attacker as f32);
        // no meio de uma investida (ou aguentando firme), o golpe tira vida mas não para nem derruba
        let strong = matches!(s.mv, Move::Super | Move::Throw);
        let armored = !blocked && !strong && def.armored(now);
        // puxão e garras emendariam para sempre: quem tem golpe próprio derruba no quinto do combo
        let long = n >= COMBO_FALL && self.fighters[a].who != Who::Clawd;
        let falls = long || s.mv.knocks_down() && (strong || !def.who.sturdy() || !def.grounded() || n >= 3);
        if let Some(st) = self.fighters[a].strike.as_mut() {
            st.hit_at = Some(now);
        }
        self.freeze_until = self.real
            + if blocked {
                HITSTOP_BLOCK_MS
            } else if heavy {
                HITSTOP_HEAVY_MS
            } else {
                HITSTOP_MS
            };
        self.spark = Some((at.0, at.1, if armored { 3 } else if blocked { 1 } else if heavy { 2 } else { 0 }, self.real));
        if !blocked && !armored && (falls || n >= 4) {
            self.shake = (self.real, if s.mv == Move::Super { 3.0 } else { 1.5 });
        }
        if s.mv == Move::Throw {
            // pegou: arremessa por cima da cabeça
            let att = &mut self.fighters[a];
            att.action = Action::Throw;
            att.since = now;
            att.shout("lá vai!");
        }
        let def = &mut self.fighters[d];
        def.hp = (def.hp - damage.round()).max(0.0);
        def.gain(damage / 60.0);
        if def.hp <= 0.0 {
            def.strike = None;
            def.vx = away * 0.22;
            def.vy = -0.3;
            def.y = def.y.max(0.01);
            def.knocked = true;
            def.set(Action::Hurt, now);
            def.shout("aaai!");
            self.ko = Some(d);
            self.freeze_until = self.real + 260;
            self.shake = (self.real, 3.0);
            let perfect = self.fighters[a].hp >= self.fighters[a].who.stats().hp;
            self.fighters[a].gain(damage / 40.0);
            self.end_round(Outcome::Winner(a), if perfect { Finish::Perfect } else { Finish::Ko }, now);
            return;
        }
        if blocked {
            def.vx = away * 0.06;
            def.stun_until = now + BLOCKSTUN_MS;
            def.set(if def.crouch { Action::LowBlock } else { Action::Block }, now);
            self.fighters[a].gain(0.02);
            if let Move::Own(o) = s.mv {
                self.own_hit(a, o, true, now);
            }
            return;
        }
        if armored {
            self.fighters[a].gain(damage / 40.0);
            return;
        }
        let push = def.who.stats().push;
        def.strike = None;
        def.queued = None;
        def.crouch = false;
        def.combo = n;
        def.since = now;
        def.action = Action::Hurt;
        if falls {
            // sai voando e cai no chão
            def.knocked = true;
            def.vx = away * push * if s.mv == Move::Throw { 0.18 } else { 0.14 };
            def.vy = if s.mv == Move::Upper { -0.34 } else { -0.26 };
            def.y = def.y.max(0.01);
            def.stun_until = now + 60_000;
        } else {
            // (quem não cai com golpe que derruba escorrega para trás)
            def.vx = away * push * if s.mv.knocks_down() { 0.14 } else { 0.05 };
            def.stun_until = now + s.mv.stun_ms();
            if !def.grounded() {
                def.vy = def.vy.min(-0.1);
            }
        }
        let att = &mut self.fighters[a];
        att.hits = n;
        att.hits_at = now;
        att.gain(damage / 40.0);
        if n == 3 {
            att.shout("combo!");
        }
        if let Move::Own(o) = s.mv {
            self.own_hit(a, o, false, now);
        }
    }

    /// Parados no chão, ficam de frente um para o outro.
    fn face_each_other(&mut self) {
        let (ca, cb) = (self.fighters[0].center(), self.fighters[1].center());
        for (i, f) in self.fighters.iter_mut().enumerate() {
            let other = if i == 0 { cb } else { ca };
            let busy = matches!(f.action, Action::Hurt | Action::Ko | Action::Celebrate | Action::Floored);
            if f.strike.is_none() && f.grounded() && !busy && (other - f.center()).abs() > 1.0 {
                f.facing = if other > f.center() { 1 } else { -1 };
            }
        }
    }

    pub fn view(&self) -> View {
        let now = self.now;
        let fighter = |f: &Fighter| {
            let mut t = now.saturating_sub(f.since);
            if let Some(s) = f.strike.filter(|s| s.mv.action() == f.action) {
                // golpe mais rápido que a animação: a animação acompanha
                t = t * s.mv.anim_ms() / s.mv.total_ms();
            }
            // segurando a defesa, o escudo fica (a animação some sozinha depois de 700 ms)
            if f.action == Action::Block {
                t = t.min(300);
            }
            let combo = f.hits >= 2 && now.saturating_sub(f.hits_at) < COMBO_SHOW_MS;
            FighterView {
                who: f.who,
                x: f.x,
                y: f.y,
                facing: f.facing,
                action: f.action,
                t,
                hp: f.hp / f.who.stats().hp,
                meter: f.meter,
                say: f.say.clone(),
                say_n: f.say_n,
                hits: if combo { f.hits } else { 0 },
                wins: f.wins,
            }
        };
        let secs = match self.stage {
            Stage::Countdown => (self.stage_at + self.countdown_ms()).saturating_sub(now).div_ceil(1000) as u32,
            Stage::Fight => (self.stage_at + self.rules.round_ms()).saturating_sub(now).div_ceil(1000) as u32,
            _ => 0,
        };
        let shots = (0..2).filter_map(|i| self.fighters[i].shot.map(|s| ShotView { kind: s.kind, x: s.x, y: s.y, dir: s.dir, owner: i })).collect();
        let spark = self.spark.and_then(|(x, y, kind, at)| {
            let age = self.real.saturating_sub(at);
            (age < 300).then_some(Spark { x, y, kind, age })
        });
        let shake = {
            let age = self.real.saturating_sub(self.shake.0);
            if age < SHAKE_MS && self.shake.1 > 0.0 {
                let side = if (age / 40).is_multiple_of(2) { 1.0 } else { -1.0 };
                (side * self.shake.1 * (1.0 - age as f32 / SHAKE_MS as f32) * 2.0).round() / 2.0
            } else {
                0.0
            }
        };
        View {
            scene: self.scene,
            stage: self.stage,
            secs,
            outcome: self.outcome,
            fighters: [fighter(&self.fighters[0]), fighter(&self.fighters[1])],
            round: self.round,
            need: self.rules.need(),
            finish: self.finish,
            stage_t: now.saturating_sub(self.stage_at),
            shots,
            spark,
            shake,
            flash: self.flash.filter(|_| self.real < self.freeze_until),
        }
    }
}

/* ---------- Ações pela rede ---------- */

/// Ações que aparecem num duelo, na ordem do código que vai pela rede.
pub const ACTIONS: [Action; 33] = [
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
    Action::Crouch,
    Action::LowBlock,
    Action::LowPunch,
    Action::LowKick,
    Action::Uppercut,
    Action::Sweep,
    Action::Fireball,
    Action::Super,
    Action::Floored,
    // os golpes próprios de cada lutador
    Action::Lunge,
    Action::Claws,
    Action::Hook,
    Action::Barrel,
    Action::Charge,
    Action::Quake,
    Action::Axe,
    Action::Jet,
    Action::Star,
    Action::Meteor,
];

pub fn action_code(a: Action) -> u8 {
    ACTIONS.iter().position(|&x| x == a).unwrap_or(0) as u8
}

pub fn action_from(code: u64) -> Action {
    ACTIONS.get(code as usize).copied().unwrap_or(Action::Guard)
}

/* ---------- Teclado ---------- */

/// Para que serve cada tecla no duelo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Left,
    Right,
    Down,
    Tap(usize),
    Quit,
}

/// Teclas do duelo (códigos de tecla do Windows): WASD + JKLIUOP, ou setas + espaço + ZXCVBNM.
pub fn key_for(vk: u16) -> Option<Key> {
    Some(match vk {
        0x41 | 0x25 => Key::Left,             // A, ←
        0x44 | 0x27 => Key::Right,            // D, →
        0x53 | 0x28 => Key::Down,             // S, ↓
        0x57 | 0x26 | 0x20 => Key::Tap(JUMP), // W, ↑, espaço
        0x4A | 0x5A => Key::Tap(PUNCH),       // J, Z
        0x4B | 0x58 => Key::Tap(KICK),        // K, X
        0x4C | 0x43 => Key::Tap(FIREBALL),    // L, C
        0x49 | 0x56 => Key::Tap(SPECIAL),     // I, V
        0x55 | 0x42 => Key::Tap(GRAB),        // U, B
        0x4F | 0x4E => Key::Tap(UPPER),       // O, N
        0x50 | 0x4D => Key::Tap(SWEEP),       // P, M
        0x1B => Key::Quit,                    // Esc
        _ => return None,
    })
}

/// Direção apertada, do ponto de vista de quem luta.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Dir {
    Down,
    Fwd,
    Back,
}

/// Comandos: as setas na ordem em que foram apertadas (não precisa de diagonal: ↓ e depois →
/// vale, segurando ↓ ou não), terminando no soco ou no chute. `window`: tempo máximo do comando.
const MOTIONS: [(usize, &[Dir], u64, usize); 4] = [
    (PUNCH, &[Dir::Down, Dir::Fwd, Dir::Down, Dir::Fwd], 1100, SUPER),
    (PUNCH, &[Dir::Fwd, Dir::Down, Dir::Fwd], 650, UPPER),
    (PUNCH, &[Dir::Down, Dir::Fwd], 500, FIREBALL),
    (KICK, &[Dir::Down, Dir::Back], 500, SWEEP),
];
/// Entre a última seta e o botão.
const MOTION_LAST_MS: u64 = 300;

/// O que está apertado agora (o Windows repete a tecla segurada: conta um toque só), e os
/// comandos de golpe especial.
#[derive(Default)]
pub struct Pad {
    down: Vec<u16>,
    taps: [u8; BUTTONS],
    /// Para que lado o seu Clawd está virado (o "para a frente" dos comandos).
    pub facing: i8,
    dirs: Vec<(Dir, u64)>,
}

impl Pad {
    /// Tecla apertada ou solta (`now` em ms). `None` se não é tecla do jogo.
    pub fn key(&mut self, vk: u16, pressed: bool, now: u64) -> Option<Key> {
        let k = key_for(vk)?;
        if pressed {
            if !self.down.contains(&vk) {
                self.down.push(vk);
                let facing = if self.facing < 0 { -1 } else { 1 };
                match k {
                    Key::Down => self.push_dir(Dir::Down, now),
                    Key::Left => self.push_dir(if facing < 0 { Dir::Fwd } else { Dir::Back }, now),
                    Key::Right => self.push_dir(if facing > 0 { Dir::Fwd } else { Dir::Back }, now),
                    Key::Tap(b) => {
                        let b = self.motion(b, now).unwrap_or(b);
                        self.taps[b] = self.taps[b].wrapping_add(1);
                    }
                    Key::Quit => {}
                }
            }
        } else {
            self.down.retain(|&v| v != vk);
        }
        Some(k)
    }

    fn push_dir(&mut self, d: Dir, now: u64) {
        self.dirs.retain(|&(_, at)| now.saturating_sub(at) < 1500);
        self.dirs.push((d, now));
        if self.dirs.len() > 8 {
            self.dirs.remove(0);
        }
    }

    /// O botão completou um comando? Devolve o golpe especial.
    fn motion(&mut self, button: usize, now: u64) -> Option<usize> {
        let found = MOTIONS.iter().find(|(b, seq, window, _)| {
            if *b != button || self.dirs.len() < seq.len() {
                return false;
            }
            let tail = &self.dirs[self.dirs.len() - seq.len()..];
            tail.iter().map(|(d, _)| *d).eq(seq.iter().copied())
                && now.saturating_sub(tail[0].1) <= *window
                && now.saturating_sub(tail[tail.len() - 1].1) <= MOTION_LAST_MS
        })?;
        self.dirs.clear();
        Some(found.3)
    }

    /// Perdeu o foco: solta tudo (senão ele anda sozinho para sempre).
    pub fn release_all(&mut self) {
        self.down.clear();
        self.dirs.clear();
    }

    pub fn input(&self) -> Input {
        let held = |want: Key| self.down.iter().any(|&vk| key_for(vk) == Some(want));
        Input { left: held(Key::Left), right: held(Key::Right), down: held(Key::Down), taps: self.taps }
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
        ready_with(Rules::default(), gap)
    }

    fn ready_with(rules: Rules, gap: f32) -> (Duel, u64) {
        let mut d = Duel::with_rules(rules, 0);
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

    /// Segurando para trás (o da direita olha para a esquerda: trás é a direita).
    fn back(i: usize) -> Input {
        if i == 0 {
            Input { left: true, ..Input::default() }
        } else {
            Input { right: true, ..Input::default() }
        }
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
        assert!(d.fighters[0].x < x0 - 12.0);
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
        assert_eq!(d.fighters[1].hp, MAX_HP - 6.0);
        assert_eq!(d.fighters[1].action, Action::Hurt);
        assert!(d.fighters[0].meter > 0.0 && d.fighters[1].meter > 0.0);
        // um toque, um soco só
        run(&mut d, [i, Input::default()], t, 1500);
        assert_eq!(d.fighters[1].hp, MAX_HP - 6.0);
    }

    #[test]
    fn a_hit_freezes_the_fight_for_a_moment() {
        let (mut d, t) = ready(18.0);
        let mut i = Input::default();
        tap(&mut i, PUNCH);
        let mut t = t;
        while d.fighters[1].hp == MAX_HP {
            t += 16;
            d.tick([i, Input::default()], t);
        }
        let (clock, x) = (d.now, d.fighters[1].x);
        d.tick([i, Input::default()], t + 16);
        d.tick([i, Input::default()], t + 32);
        assert_eq!(d.now, clock, "congelado");
        assert_eq!(d.fighters[1].x, x);
        assert!(d.view().spark.is_some());
        run(&mut d, [i, Input::default()], t + 32, 200);
        assert!(d.now > clock);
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
    fn holding_back_blocks_and_walks_back_when_nothing_comes() {
        let (mut d, t) = ready(18.0);
        // ninguém batendo: segurar para trás anda para trás
        let x0 = d.fighters[1].x;
        let t = run(&mut d, [Input::default(), back(1)], t, 200);
        assert!(d.fighters[1].x > x0, "andou para trás");
        assert_eq!(d.fighters[1].action, Action::Walk);
        d.fighters[1].x = 78.0;
        let mut i = Input::default();
        tap(&mut i, KICK);
        run(&mut d, [i, back(1)], t, 600);
        assert_eq!(d.fighters[1].hp, MAX_HP, "golpe normal defendido não tira vida");
        assert!(matches!(d.fighters[1].action, Action::Block | Action::Walk | Action::Guard));
    }

    #[test]
    fn low_attacks_need_a_crouching_guard_and_jump_attacks_a_standing_one() {
        // chute baixo contra defesa em pé: pega
        let (mut d, t) = ready(18.0);
        let mut a = Input { down: true, ..Input::default() };
        let t = run(&mut d, [a, back(1)], t, 50);
        tap(&mut a, KICK);
        run(&mut d, [a, back(1)], t, 600);
        assert_eq!(d.fighters[1].hp, MAX_HP - 8.0, "chute baixo passa pela defesa em pé");
        // agachado defendendo: não pega
        let (mut d, t) = ready(18.0);
        let low = Input { down: true, ..back(1) };
        let mut a = Input { down: true, ..Input::default() };
        let t = run(&mut d, [a, low], t, 50);
        tap(&mut a, KICK);
        run(&mut d, [a, low], t, 600);
        assert_eq!(d.fighters[1].hp, MAX_HP);
        assert_eq!(d.fighters[1].action, Action::Crouch);
        // voadora pulando contra defesa agachada: pega
        let (mut d, t) = ready(22.0);
        let mut a = Input::default();
        tap(&mut a, JUMP);
        let t = run(&mut d, [a, low], t, 220);
        assert!(d.fighters[0].y > 5.0);
        tap(&mut a, KICK);
        run(&mut d, [a, low], t, 700);
        assert_eq!(d.fighters[1].hp, MAX_HP - 10.0, "voadora pulando passa pela defesa agachada");
    }

    #[test]
    fn a_punch_chains_into_a_kick_and_the_combo_counts() {
        let (mut d, mut t) = ready(18.0);
        let mut a = Input::default();
        tap(&mut a, PUNCH);
        while d.fighters[1].hp == MAX_HP {
            t += 16;
            d.tick([a, Input::default()], t);
        }
        // logo depois do soco pegar, chute: emenda antes do outro se recuperar
        tap(&mut a, KICK);
        t = run(&mut d, [a, Input::default()], t, 500);
        assert_eq!(d.fighters[1].hp, MAX_HP - 16.0);
        assert_eq!(d.view().fighters[0].hits, 2, "combo de 2");
        // soco, fim do golpe e soco de novo bem depois: não é combo
        run(&mut d, [a, Input::default()], t, 1500);
        assert_eq!(d.view().fighters[0].hits, 0);
    }

    #[test]
    fn a_kick_cannot_chain_into_a_punch() {
        let (mut d, mut t) = ready(18.0);
        let mut a = Input::default();
        tap(&mut a, KICK);
        while d.fighters[1].hp == MAX_HP {
            t += 16;
            d.tick([a, Input::default()], t);
        }
        tap(&mut a, PUNCH);
        d.tick([a, Input::default()], t + 16);
        assert_eq!(d.fighters[0].strike.map(|s| s.mv), Some(Move::Kick), "chute não emenda em soco");
    }

    #[test]
    fn the_fireball_travels_and_can_be_jumped() {
        let (mut d, t) = ready(90.0);
        let mut a = Input::default();
        tap(&mut a, FIREBALL);
        let t = run(&mut d, [a, Input::default()], t, 300);
        let x = d.view().shots.first().map(|s| s.x).expect("soltou a bola");
        let t = run(&mut d, [a, Input::default()], t, 150);
        assert!(d.view().shots[0].x > x, "a bola anda");
        // só uma de cada vez
        tap(&mut a, FIREBALL);
        run(&mut d, [a, Input::default()], t, 1500);
        assert_eq!(d.fighters[1].hp, MAX_HP - 9.0);
        // pulando no tempo certo, passa por baixo
        let (mut d, t) = ready(90.0);
        let mut a = Input::default();
        tap(&mut a, FIREBALL);
        let t = run(&mut d, [a, Input::default()], t, 600);
        let mut b = Input::default();
        tap(&mut b, JUMP);
        run(&mut d, [a, b], t, 1200);
        assert_eq!(d.fighters[1].hp, MAX_HP, "pulou a bola");
    }

    #[test]
    fn two_fireballs_cancel_out() {
        let (mut d, t) = ready(120.0);
        let mut a = Input::default();
        tap(&mut a, FIREBALL);
        let t = run(&mut d, [a, a], t, 600);
        run(&mut d, [a, a], t, 1500);
        assert_eq!((d.fighters[0].hp, d.fighters[1].hp), (MAX_HP, MAX_HP));
        assert!(d.view().shots.is_empty());
    }

    #[test]
    fn the_uppercut_catches_a_jump_and_knocks_down() {
        let (mut d, t) = ready(20.0);
        let mut b = Input::default();
        tap(&mut b, JUMP);
        let t = run(&mut d, [Input::default(), b], t, 120);
        let mut a = Input::default();
        tap(&mut a, UPPER);
        let t = run(&mut d, [a, b], t, 400);
        assert_eq!(d.fighters[1].hp, MAX_HP - 14.0);
        let mut floored = false;
        let mut t = t;
        for _ in 0..200 {
            t += 16;
            d.tick([a, b], t);
            floored |= d.fighters[1].action == Action::Floored;
        }
        assert!(floored, "caiu no chão");
        assert_eq!(d.fighters[1].action, Action::Guard, "e levantou");
    }

    #[test]
    fn nobody_hits_a_fighter_on_the_floor() {
        let (mut d, t) = ready(18.0);
        let mut a = Input::default();
        tap(&mut a, SWEEP);
        let mut t = run(&mut d, [a, Input::default()], t, 400);
        assert_eq!(d.fighters[1].hp, MAX_HP - 11.0);
        while d.fighters[1].action != Action::Floored {
            t += 16;
            d.tick([a, Input::default()], t);
        }
        d.fighters[0].x = d.fighters[1].x - 18.0;
        tap(&mut a, PUNCH);
        run(&mut d, [a, Input::default()], t, 300);
        assert_eq!(d.fighters[1].hp, MAX_HP - 11.0, "caído não apanha");
    }

    #[test]
    fn the_special_needs_a_bar_and_the_super_needs_two() {
        let (mut d, t) = ready(18.0);
        let mut a = Input::default();
        tap(&mut a, SPECIAL);
        let t = run(&mut d, [a, Input::default()], t, 900);
        assert_eq!(d.fighters[1].hp, MAX_HP);
        d.fighters[0].meter = 1.2;
        tap(&mut a, SPECIAL);
        run(&mut d, [a, Input::default()], t, 900);
        assert_eq!(d.fighters[1].hp, MAX_HP - 18.0, "tornado");
        assert!(d.fighters[0].meter < 1.0, "gastou uma barra");
        // super de longe: pega a arena inteira, com a tela escurecendo antes
        let (mut d, t) = ready(120.0);
        d.fighters[0].meter = MAX_METER;
        let mut a = Input::default();
        tap(&mut a, SUPER);
        d.tick([a, Input::default()], t + 16);
        assert_eq!(d.view().flash, Some(0));
        run(&mut d, [a, Input::default()], t + 16, 1500);
        assert_eq!(d.fighters[1].hp, MAX_HP - 32.0);
        assert_eq!(d.fighters[0].meter, 32.0 / 40.0);
    }

    #[test]
    fn a_grab_goes_through_the_guard_and_throws_far() {
        let (mut d, t) = ready(16.0);
        let x0 = d.fighters[1].x;
        let mut a = Input::default();
        tap(&mut a, GRAB);
        let t = run(&mut d, [a, back(1)], t, GRAB_MS + 40);
        assert_eq!(d.fighters[1].hp, MAX_HP - 12.0, "defender não adianta");
        assert_eq!(d.fighters[0].action, Action::Throw);
        assert!(d.fighters[1].y > 0.0, "saiu do chão");
        run(&mut d, [Input::default(); 2], t, 2500);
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
        t = run(&mut d, [a, Input::default()], t, 600);
        assert_eq!(d.outcome(), Some(Outcome::Winner(0)));
        assert_eq!(d.stage(), Stage::End);
        assert_eq!(d.view().finish, Some(Finish::Perfect));
        run(&mut d, [a, Input::default()], t, END_MS + 1500);
        assert_eq!(d.stage(), Stage::Over);
        assert_eq!(d.fighters[1].action, Action::Ko);
        assert_eq!(d.fighters[0].action, Action::Celebrate);
    }

    #[test]
    fn best_of_three_goes_on_after_the_first_round() {
        let (mut d, mut t) = ready_with(Rules::new(3), 18.0);
        assert_eq!(d.view().need, 2);
        let mut a = Input::default();
        for round in 1..=2 {
            assert_eq!(d.view().round, round);
            d.fighters[0].x = 60.0;
            d.fighters[1].x = 78.0;
            d.fighters[1].hp = 5.0;
            tap(&mut a, PUNCH);
            t = run(&mut d, [a, Input::default()], t, 600);
            assert_eq!(d.fighters[0].wins, round);
            if round == 1 {
                assert_eq!(d.stage(), Stage::RoundEnd);
                assert_eq!(d.outcome(), None);
                t = run(&mut d, [a, Input::default()], t, ROUND_END_MS + 300);
                assert_eq!(d.stage(), Stage::Countdown);
                assert_eq!(d.fighters[1].hp, MAX_HP, "vida cheia de novo");
                assert_eq!(d.view().fighters[0].wins, 1);
                while d.stage() == Stage::Countdown {
                    t += 16;
                    d.tick([a, Input::default()], t);
                }
            }
        }
        assert_eq!(d.outcome(), Some(Outcome::Winner(0)));
        assert_eq!(d.stage(), Stage::End);
    }

    #[test]
    fn time_out_goes_to_who_has_more_life() {
        let (mut d, t) = ready(80.0);
        d.fighters[0].hp = 40.0;
        run(&mut d, [Input::default(); 2], t, ROUND_MS + 100);
        assert_eq!(d.outcome(), Some(Outcome::Winner(1)));
        assert_eq!(d.view().finish, Some(Finish::Time));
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
            let rules = Rules::new(if seed % 2 == 0 { 3 } else { 1 });
            let mut d = Duel::with_rules(rules, 0);
            let (mut a, mut b) = (Bot::new(seed), Bot::new(seed * 77));
            let mut t = 0;
            let mut seen = Vec::new();
            while d.stage() != Stage::Over && t < 5 * ROUND_MS {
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
            for act in [Action::Walk, Action::Punch, Action::Hurt, Action::Fireball] {
                assert!(seen.contains(&act), "semente {seed}: faltou {act:?}");
            }
        }
    }

    /// O Clawd é a referência de equilíbrio: Clawd contra Clawd luta exatamente como antes de
    /// existirem os outros lutadores (os números são da versão de então).
    #[test]
    fn clawd_against_clawd_fights_like_it_always_did() {
        let mut got = Vec::new();
        for seed in 1..=8u64 {
            let mut d = Duel::with_rules(Rules::new(if seed % 2 == 0 { 3 } else { 1 }), 0);
            let (mut a, mut b) = (Bot::new(seed), Bot::new(seed * 77));
            let (mut t, mut sum) = (0, 0u32);
            while d.stage() != Stage::Over && t < 5 * ROUND_MS {
                t += 16;
                let inputs = [a.input(&d, 0, t), b.input(&d, 1, t)];
                d.tick(inputs, t);
                for f in &d.fighters {
                    sum = sum.wrapping_mul(31).wrapping_add((f.x * 8.0) as u32 ^ (f.y * 8.0) as u32 ^ f.hp as u32 ^ ((f.meter * 64.0) as u32) << 8);
                }
            }
            got.push((t, sum));
        }
        assert_eq!(
            got,
            [(21744, 179837107), (73536, 704064201), (23520, 4044354413), (63024, 2008570959), (21808, 3488539166), (68368, 483668228), (29120, 1966764528), (47040, 1368392976)]
        );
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

    #[test]
    fn rules_round_to_odd_counts() {
        assert_eq!(Rules::new(0).rounds, 1);
        assert_eq!(Rules::new(2).rounds, 3);
        assert_eq!(Rules::new(9).rounds, 5);
        assert_eq!((Rules::new(1).need(), Rules::new(3).need(), Rules::new(5).need()), (1, 2, 3));
    }
}

#[cfg(test)]
mod pad_tests {
    use super::*;

    #[test]
    fn held_keys_and_taps() {
        let mut p = Pad { facing: 1, ..Pad::default() };
        assert_eq!(p.key(0x41, true, 0), Some(Key::Left));
        assert!(p.input().left);
        // repetição do Windows não conta outro toque
        p.key(0x4A, true, 10);
        p.key(0x4A, true, 20);
        assert_eq!(p.input().taps[PUNCH], 1);
        p.key(0x4A, false, 30);
        p.key(0x5A, true, 40);
        assert_eq!(p.input().taps[PUNCH], 2, "Z também é soco");
        // A e ← juntos: soltar um ainda deixa andando
        p.key(0x25, true, 50);
        p.key(0x41, false, 60);
        assert!(p.input().left);
        p.release_all();
        assert!(!p.input().left);
        assert_eq!(p.key(0x1B, true, 70), Some(Key::Quit));
        assert_eq!(p.key(0x55, true, 80), Some(Key::Tap(GRAB)));
        assert_eq!(p.key(0x51, true, 90), None);
        p.key(0x53, true, 100);
        assert!(p.input().down);
    }

    /// Aperta e solta.
    fn press(p: &mut Pad, vk: u16, at: u64) {
        p.key(vk, true, at);
        p.key(vk, false, at + 30);
    }

    #[test]
    fn motions_without_diagonals() {
        // ↓ → J: bola de laser (olhando para a direita)
        let mut p = Pad { facing: 1, ..Pad::default() };
        press(&mut p, 0x53, 0);
        press(&mut p, 0x44, 100);
        press(&mut p, 0x4A, 200);
        assert_eq!((p.input().taps[FIREBALL], p.input().taps[PUNCH]), (1, 0));
        // segurando ↓ enquanto aperta → também vale
        p.key(0x28, true, 1000);
        p.key(0x27, true, 1080);
        p.key(0x28, false, 1100);
        press(&mut p, 0x5A, 1150);
        assert_eq!(p.input().taps[FIREBALL], 2);
        // olhando para a esquerda, "para a frente" é ←
        let mut p = Pad { facing: -1, ..Pad::default() };
        press(&mut p, 0x53, 0);
        press(&mut p, 0x41, 100);
        press(&mut p, 0x4A, 200);
        assert_eq!(p.input().taps[FIREBALL], 1);
        // → ↓ → J: gancho; ↓ ← K: rasteira; ↓ → ↓ → J: super
        let mut p = Pad { facing: 1, ..Pad::default() };
        press(&mut p, 0x44, 0);
        press(&mut p, 0x53, 100);
        press(&mut p, 0x44, 200);
        press(&mut p, 0x4A, 280);
        assert_eq!(p.input().taps[UPPER], 1);
        press(&mut p, 0x53, 1000);
        press(&mut p, 0x41, 1100);
        press(&mut p, 0x4B, 1200);
        assert_eq!(p.input().taps[SWEEP], 1);
        for (i, vk) in [0x53, 0x44, 0x53, 0x44].into_iter().enumerate() {
            press(&mut p, vk, 2000 + i as u64 * 120);
        }
        press(&mut p, 0x4A, 2500);
        assert_eq!(p.input().taps[SUPER], 1);
        // devagar demais: soco normal
        press(&mut p, 0x53, 5000);
        press(&mut p, 0x44, 5800);
        press(&mut p, 0x4A, 6300);
        assert_eq!(p.input().taps[FIREBALL], 0);
        assert_eq!(p.input().taps[PUNCH], 1);
        // atalhos de uma tecla
        press(&mut p, 0x4C, 7000);
        press(&mut p, 0x4F, 7100);
        press(&mut p, 0x50, 7200);
        assert_eq!((p.input().taps[FIREBALL], p.input().taps[UPPER], p.input().taps[SWEEP]), (1, 2, 2));
    }
}
