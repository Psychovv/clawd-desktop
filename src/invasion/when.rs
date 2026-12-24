//! Quando a invasão pode acontecer. Ela nunca atrapalha: reunião, tela cheia, modo foco, lembrete
//! chamando, agente esperando você… nada disso começa uma, e qualquer um acaba com a que estiver
//! rolando, na hora.

use crate::rng::Rng;

/// De quanto em quanto tempo vem uma de surpresa (sorteado entre os dois).
const EVERY_MIN_MS: u64 = 60 * 60_000;
const EVERY_MAX_MS: u64 = 120 * 60_000;
/// Chegou a hora e não dava: tenta de novo daqui a pouco.
const RETRY_MS: u64 = 60_000;
/// Digitou há menos que isto: ainda está no embalo.
const TYPING_MS: u64 = 15_000;
/// Longe do PC não tem graça.
const AWAY_MS: u64 = 3 * 60_000;

/// O que está acontecendo no PC (o app preenche).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Signs {
    pub paused: bool,
    pub fullscreen: bool,
    pub meeting: bool,
    pub focus: bool,
    pub silent: bool,
    pub still: bool,
    /// Duelo, guerra ou assistindo a um duelo.
    pub game: bool,
    /// Convite de alguém esperando resposta.
    pub invite: bool,
    /// Lembrete no balão, ou um agente esperando você.
    pub calling: bool,
    /// Ele está fora, indo visitar alguém ou no meio de uma brincadeira com um colega.
    pub busy: bool,
}

impl Signs {
    /// Por que não dá agora (`None`: dá).
    pub fn why(&self) -> Option<&'static str> {
        // do mais sério para o menos
        [
            (self.paused, "o Clawd está pausado"),
            (self.fullscreen, "tem um app em tela cheia"),
            (self.meeting, "você está em reunião"),
            (self.focus, "o modo foco está ligado"),
            (self.calling, "tem alguém chamando você"),
            (self.game, "termine o jogo que está aberto"),
            (self.invite, "tem um convite esperando resposta"),
            (self.silent, "o Silencioso está ligado"),
            (self.still, "o Ficar parado está ligado"),
            (self.busy, "o Clawd está ocupado"),
        ]
        .into_iter()
        .find_map(|(on, line)| on.then_some(line))
    }
}

/// O sorteio das invasões de surpresa.
#[derive(Clone, Copy, Debug, Default)]
pub struct Surprise {
    /// Quando vem a próxima (0: ainda não sorteou).
    at: u64,
    typed_at: u64,
}

impl Surprise {
    /// Você apertou teclas agora há pouco.
    pub fn typed(&mut self, now: u64) {
        self.typed_at = now.max(1);
    }

    /// Está digitando (ou acabou de parar).
    pub fn typing(&self, now: u64) -> bool {
        self.typed_at > 0 && now < self.typed_at + TYPING_MS
    }

    /// Teve uma agora (chamada ou de surpresa): a próxima fica para daqui a uma ou duas horas.
    pub fn again(&mut self, rng: &mut Rng, now: u64) {
        self.at = now + EVERY_MIN_MS + (rng.next() * (EVERY_MAX_MS - EVERY_MIN_MS) as f32) as u64;
    }

    /// Chame de vez em quando. `true`: começa uma agora.
    pub fn due(&mut self, on: bool, signs: &Signs, idle_ms: u64, rng: &mut Rng, now: u64) -> bool {
        if !on {
            self.at = 0;
            return false;
        }
        if self.at == 0 {
            self.again(rng, now);
            return false;
        }
        if now < self.at {
            return false;
        }
        if signs.why().is_some() || idle_ms > AWAY_MS {
            self.at = now + RETRY_MS;
            return false;
        }
        // no meio de uma frase: espera você parar, sem perder a vez
        if self.typing(now) {
            return false;
        }
        self.again(rng, now);
        true
    }
}
