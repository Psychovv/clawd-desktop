//! Quem luta no duelo: o Clawd (a referência de equilíbrio), o gatinho, o pirata, o viking e o
//! astronauta. Aqui ficam os atributos, o nome, a roupa, as falas e o que sai em cada botão; o que
//! cada golpe próprio faz fica em `moves`.

use super::{Move, FIREBALL, KICK, SWEEP};
use super::moves::Own;
use crate::sprite::{self, Kind, Skin};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Who {
    #[default]
    Clawd,
    Cat,
    Pirate,
    Viking,
    Astronaut,
}

/// Todos, na ordem do painel e do código que vai pela rede (novos, só no fim).
pub const FIGHTERS: [Who; 5] = [Who::Clawd, Who::Cat, Who::Pirate, Who::Viking, Who::Astronaut];

/// O corpo de cada um. Velocidades em pixels do sprite por ms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub walk: f32,
    /// Andar para trás é mais devagar (e segurar para trás é defender).
    pub back: f32,
    /// Para os lados, no ar.
    pub air: f32,
    pub jump: f32,
    pub gravity: f32,
    pub hp: f32,
    /// Multiplica o dano de tudo que ele acerta.
    pub power: f32,
    /// Quanto o soco e o chute alcançam a mais (ou a menos).
    pub reach: f32,
    /// Quanto ele é empurrado quando apanha (1 = como o Clawd).
    pub push: f32,
}

const CLAWD: Stats = Stats { walk: 0.075, back: 0.055, air: 0.075, jump: 0.32, gravity: 0.0016, hp: 100.0, power: 1.0, reach: 0.0, push: 1.0 };

impl Who {
    /// Nome na rede e no config.
    pub fn id(self) -> &'static str {
        match self {
            Who::Clawd => "clawd",
            Who::Cat => "gato",
            Who::Pirate => "pirata",
            Who::Viking => "viking",
            Who::Astronaut => "astronauta",
        }
    }

    /// Nome que esta versão não conhece vira o Clawd.
    pub fn from_id(s: &str) -> Who {
        FIGHTERS.into_iter().find(|w| w.id() == s).unwrap_or_default()
    }

    pub fn code(self) -> u8 {
        FIGHTERS.iter().position(|&w| w == self).unwrap_or(0) as u8
    }

    pub fn from_code(n: u64) -> Who {
        FIGHTERS.get(n as usize).copied().unwrap_or_default()
    }

    pub fn name(self) -> &'static str {
        match self {
            Who::Clawd => "Clawd",
            Who::Cat => "Gatinho",
            Who::Pirate => "Pirata",
            Who::Viking => "Viking",
            Who::Astronaut => "Astronauta",
        }
    }

    /// Uma frase para escolher.
    pub fn about(self) -> &'static str {
        match self {
            Who::Clawd => "Equilibrado: tem tiro, gancho e rasteira para toda hora.",
            Who::Cat => "Rápido: dá o bote de longe e rasga de perto, mas aguenta pouco.",
            Who::Pirate => "Puxa você com o arpéu lá de longe e rola barril pelo chão.",
            Who::Viking => "Lento e pesado: bate forte, não para com golpe e quase não cai.",
            Who::Astronaut => "Flutua: jato no ar, tiro de cima para baixo e pisão de meteoro.",
        }
    }

    pub fn stats(self) -> Stats {
        match self {
            Who::Clawd => CLAWD,
            Who::Cat => Stats { walk: 0.105, back: 0.08, air: 0.095, jump: 0.34, hp: 88.0, power: 0.92, reach: -1.0, push: 1.15, ..CLAWD },
            Who::Pirate => Stats { walk: 0.07, back: 0.052, reach: 1.0, hp: 94.0, power: 0.92, ..CLAWD },
            Who::Viking => Stats { walk: 0.056, back: 0.042, air: 0.06, jump: 0.3, hp: 110.0, power: 1.08, reach: 1.0, push: 0.6, ..CLAWD },
            Who::Astronaut => Stats { walk: 0.066, back: 0.05, air: 0.085, jump: 0.25, gravity: 0.0009, hp: 96.0, push: 1.1, ..CLAWD },
        }
    }

    /// O golpe dele nesse botão, quando não é o de sempre. `low`: segurando para baixo.
    pub(super) fn own(self, button: usize, grounded: bool, low: bool) -> Option<Own> {
        Some(match (self, button, grounded) {
            (Who::Cat, FIREBALL, true) => Own::Lunge,
            (Who::Cat, SWEEP, true) => Own::Claws,
            (Who::Pirate, FIREBALL, true) => Own::Hook,
            (Who::Pirate, SWEEP, true) => Own::Barrel,
            (Who::Viking, FIREBALL, true) => Own::Charge,
            (Who::Viking, SWEEP, true) => Own::Quake,
            (Who::Astronaut, FIREBALL, false) => Own::Star,
            (Who::Astronaut, SWEEP, false) => Own::Meteor,
            (Who::Astronaut, KICK, false) if low => Own::Meteor,
            _ => return None,
        })
    }

    /// O que sai com uma barra de especial.
    pub(super) fn special(self) -> Move {
        match self {
            Who::Viking => Move::Own(Own::Axe),
            _ => Move::Spin,
        }
    }

    /// Aguenta firme: rasteira e gancho só balançam, quem derruba é super, arremesso ou combo.
    pub(super) fn sturdy(self) -> bool {
        self == Who::Viking
    }

    /// O bicho e a roupa em cima da skin da pessoa: o pirata, o viking e o astronauta vestem a
    /// deles; os outros ficam com a que ela usa, menos a que confunde com outro lutador.
    pub fn dress(self, skin: Skin) -> (Kind, Skin) {
        let free = if matches!(skin, Skin::Pirate | Skin::Viking | Skin::Astronaut) { Skin::None } else { skin };
        match self {
            Who::Clawd => (Kind::Clawd, free),
            Who::Cat => (Kind::Cat, free),
            Who::Pirate => (Kind::Clawd, Skin::Pirate),
            Who::Viking => (Kind::Clawd, Skin::Viking),
            Who::Astronaut => (Kind::Clawd, Skin::Astronaut),
        }
    }

    /// Cor da borda e do miolo do raio do super.
    pub fn beam(self) -> (u32, u32) {
        let (kind, skin) = self.dress(Skin::None);
        sprite::beam(kind, skin)
    }

    /// Como se chama o que ele faz em L, O, P e I (na dica do ringue e no painel).
    pub fn moves(self) -> [&'static str; 4] {
        match self {
            Who::Clawd => ["laser", "gancho", "rasteira", "tornado"],
            Who::Cat => ["bote", "gancho", "garras", "tornado"],
            Who::Pirate => ["arpéu", "sabre", "barril", "tornado"],
            Who::Viking => ["investida", "gancho", "terremoto", "machadada"],
            Who::Astronaut => ["laser", "decolar", "rasteira", "tornado"],
        }
    }

    /// Os comandos dele, para a segunda linha de dica do ringue.
    pub fn hint(self) -> &'static str {
        match self {
            Who::Clawd => "↓ → J bola de laser (L) · → ↓ → J gancho (O) · ↓ ← K rasteira (P) · ↓ → ↓ → J super (2 barras)",
            Who::Cat => "↓ → J bote (L) · → ↓ → J gancho (O) · ↓ ← K garras (P) · ↓ → ↓ → J super (2 barras)",
            Who::Pirate => "↓ → J arpéu (L) · → ↓ → J sabre (O) · ↓ ← K barril (P) · ↓ → ↓ → J super (2 barras)",
            Who::Viking => "↓ → J investida (L) · → ↓ → J gancho (O) · ↓ ← K terremoto (P) · ↓ → ↓ → J super (2 barras)",
            Who::Astronaut => "No ar: W jato · L tiro para baixo · P ou S+K meteoro. No chão: L laser · O decolar · P rasteira",
        }
    }

    pub(super) fn shout(self, mv: Move) -> Option<&'static str> {
        Some(match (mv, self) {
            (Move::Own(o), _) => o.shout(),
            (Move::Upper, Who::Pirate) => "sabre!",
            (Move::Upper, Who::Astronaut) => "decolando!",
            (Move::Super, Who::Cat) => "MIAAAAU!!",
            (Move::Super, Who::Pirate) => "FOGO!!",
            (Move::Super, Who::Viking) => "TROVÃO!!",
            (Move::Super, Who::Astronaut) => "RAIO ESTELAR!!",
            _ => return mv.shout(),
        })
    }
}
