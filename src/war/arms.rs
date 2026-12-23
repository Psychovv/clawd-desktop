//! As armas: quais são, a ordem das teclas, com quanto cada time começa e o que cada uma faz.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weapon {
    Bazooka,
    Grenade,
    Shove,
    /// Gatinho-bomba: sai andando, pula e explode. Um por time.
    Cat,
    /// Passarinho: voa mais longe e mergulha reto quando você aperta de novo.
    Bird,
    /// Bomba tripla: explode e solta três pedaços.
    Triple,
    /// Dinamite: cai no pé; dá tempo de sair correndo.
    Dynamite,
    /// Ataque aéreo: clique onde e caem cinco bombas.
    Strike,
    /// Teleporte: clique para onde ir.
    Teleport,
    /// Mochila a jato: voa enquanto tiver combustível, e a vez continua.
    Jet,
    /// Estátua de concreto: cai do céu e vai quebrando tudo até o mar. Só em caixa.
    Statue,
    /// Parede de pedra, para se esconder ou fazer ponte. A vez continua.
    Wall,
    /// Furadeira: abre um túnel na direção da mira. A vez continua.
    Drill,
    /// Ventilador: escolhe o vento desta vez e das próximas. A vez continua.
    Fan,
    /// Corda: prende onde a mira aponta e balança. A vez continua.
    Rope,
    /// Espingarda: tiro reto, sem vento nem curva. Dois por vez.
    Shotgun,
    /// Guarda-chuva: até o fim da vez, desce devagar e o vento carrega.
    Umbrella,
    /// Reverter: a terra volta a ser o que era num círculo. A vez continua.
    Undo,
    /// Granada grudenta: para onde bater, até no teto.
    Sticky,
    /// Toupeira: cava no rumo em que caiu e explode lá embaixo.
    Mole,
    /// Mina de mão: fica no chão e acorda na próxima vez.
    Mine,
    /// Bomba de fedor: envenena quem estiver perto. Só em caixa.
    Stink,
    /// Pombo-correio: faz a curva até onde você clicar. Só em caixa.
    Pigeon,
    /// Panela de pressão: rola, para, apita e explode. Só em caixa.
    Cooker,
    /// Escolher o Clawd: troca quem joga nesta vez. A vez continua.
    Swap,
    /// Pedaço da bomba tripla (não se escolhe).
    Shard,
    /// Bomba do ataque aéreo (não se escolhe).
    Bomb,
    /// O que os mapas soltam (não se escolhe): brasa do vulcão, bola de neve, foguete, folha de papel e o
    /// trem fantasma.
    Ember,
    Snow,
    Rocket,
    Paper,
    Train,
    /// A cobra gigante da Selva.
    Snake,
    /// A pedra que rola quando tiram o ídolo do altar.
    Boulder,
}

/// As que dá para escolher, na ordem das teclas.
pub const WEAPONS: [Weapon; 25] = [
    Weapon::Bazooka,
    Weapon::Grenade,
    Weapon::Shove,
    Weapon::Cat,
    Weapon::Bird,
    Weapon::Triple,
    Weapon::Dynamite,
    Weapon::Strike,
    Weapon::Teleport,
    Weapon::Jet,
    Weapon::Statue,
    Weapon::Wall,
    Weapon::Drill,
    Weapon::Fan,
    Weapon::Rope,
    Weapon::Shotgun,
    Weapon::Umbrella,
    Weapon::Undo,
    Weapon::Sticky,
    Weapon::Mole,
    Weapon::Mine,
    Weapon::Stink,
    Weapon::Pigeon,
    Weapon::Cooker,
    Weapon::Swap,
];

/// As que não se escolhem; na rede, os números continuam daqui.
const EXTRAS: [Weapon; 9] = [Weapon::Shard, Weapon::Bomb, Weapon::Ember, Weapon::Snow, Weapon::Rocket, Weapon::Paper, Weapon::Train, Weapon::Snake, Weapon::Boulder];

/// Munição que não acaba.
pub const ENDLESS: u8 = u8::MAX;

/// Com quanto de cada arma um time começa. Zero: só vem em caixa.
pub(super) const AMMO: [u8; WEAPONS.len()] = [ENDLESS, ENDLESS, ENDLESS, 0, 1, 1, 1, 0, 2, 2, 0, 2, 2, 1, 3, 1, 2, 0, 1, 1, 1, 0, 0, 0, 1];

/// O peso de cada uma no sorteio das caixas: o que só vem nelas sai mais (menos a estátua, que é rara).
pub(super) const LOOT: [u8; WEAPONS.len()] = [0, 0, 0, 5, 2, 2, 2, 5, 2, 2, 1, 1, 1, 1, 1, 1, 1, 3, 2, 2, 2, 5, 3, 2, 1];

impl Weapon {
    pub fn name(self) -> &'static str {
        match self {
            Weapon::Bazooka => "Bazuca",
            Weapon::Grenade => "Granada",
            Weapon::Shove => "Empurrão",
            Weapon::Cat => "Gatinho-bomba",
            Weapon::Bird => "Passarinho",
            Weapon::Triple | Weapon::Shard => "Bomba tripla",
            Weapon::Dynamite => "Dinamite",
            Weapon::Strike | Weapon::Bomb => "Ataque aéreo",
            Weapon::Teleport => "Teleporte",
            Weapon::Jet => "Mochila a jato",
            Weapon::Statue => "Estátua de concreto",
            Weapon::Wall => "Parede",
            Weapon::Drill => "Furadeira",
            Weapon::Fan => "Ventilador",
            Weapon::Rope => "Corda",
            Weapon::Shotgun => "Espingarda",
            Weapon::Umbrella => "Guarda-chuva",
            Weapon::Undo => "Reverter",
            Weapon::Sticky => "Granada grudenta",
            Weapon::Mole => "Toupeira",
            Weapon::Mine => "Mina de mão",
            Weapon::Stink => "Bomba de fedor",
            Weapon::Pigeon => "Pombo-correio",
            Weapon::Cooker => "Panela de pressão",
            Weapon::Swap => "Escolher o Clawd",
            Weapon::Ember => "Vulcão",
            Weapon::Snow => "Avalanche",
            Weapon::Rocket => "Foguete",
            Weapon::Paper => "Papel",
            Weapon::Train => "Trem fantasma",
            Weapon::Snake => "Cobra gigante",
            Weapon::Boulder => "Pedra do templo",
        }
    }

    /// Como usar, em poucas palavras (no menu de armas).
    pub fn about(self) -> &'static str {
        match self {
            Weapon::Bazooka => "segure para dar força; o vento empurra",
            Weapon::Grenade => "quica; a roda do mouse (ou 2) muda o pavio",
            Weapon::Shove => "joga longe quem está colado",
            Weapon::Cat => "corre até o inimigo; Espaço explode",
            Weapon::Bird => "Espaço no ar faz ele mergulhar",
            Weapon::Triple | Weapon::Shard => "explode e solta mais três",
            Weapon::Dynamite => "solta no pé: corra!",
            Weapon::Strike | Weapon::Bomb => "clique onde caem as bombas",
            Weapon::Teleport => "clique para onde ir",
            Weapon::Jet => "W sobe, A/D para os lados",
            Weapon::Statue => "clique: cai do céu quebrando tudo",
            Weapon::Wall => "clique perto de você; a vez continua",
            Weapon::Drill => "abre um túnel para onde você mira",
            Weapon::Fan => "segure: escolhe o vento de 3 vezes",
            Weapon::Rope => "balança e dobra nas quinas; Espaço solta",
            Weapon::Shotgun => "tiro reto, sem vento; são dois por vez",
            Weapon::Umbrella => "desça devagar, com o vento, até o fim da vez",
            Weapon::Undo => "clique: a terra dali volta a ser como era",
            Weapon::Sticky => "gruda onde bater; a roda (ou Q) muda o pavio",
            Weapon::Mole => "cava onde cair; Espaço explode antes",
            Weapon::Mine => "solta no pé: acorda na próxima vez",
            Weapon::Stink => "envenena: tira 8 em 3 vezes do time",
            Weapon::Pigeon => "mire a saída e clique aonde ele vai",
            Weapon::Cooker => "rola, para, apita e… corra!",
            Weapon::Swap => "Espaço troca quem joga, antes de andar",
            Weapon::Ember | Weapon::Snow | Weapon::Rocket | Weapon::Paper | Weapon::Train | Weapon::Snake | Weapon::Boulder => "",
        }
    }

    /// (raio do buraco, dano no meio)
    pub(super) fn blast(self) -> (f32, f32) {
        match self {
            Weapon::Bazooka => (15.0, 50.0),
            Weapon::Grenade => (17.0, 50.0),
            Weapon::Shove => (0.0, 20.0),
            Weapon::Cat => (18.0, 55.0),
            Weapon::Bird => (16.0, 50.0),
            Weapon::Triple => (12.0, 30.0),
            Weapon::Shard => (11.0, 22.0),
            Weapon::Dynamite => (26.0, 75.0),
            Weapon::Strike | Weapon::Bomb => (14.0, 28.0),
            Weapon::Statue => (24.0, 60.0),
            Weapon::Ember => (10.0, 20.0),
            Weapon::Snow => (9.0, 16.0),
            Weapon::Rocket => (26.0, 60.0),
            Weapon::Sticky => (15.0, 40.0),
            Weapon::Mole => (16.0, 40.0),
            Weapon::Stink => (24.0, 15.0),
            Weapon::Pigeon => (14.0, 35.0),
            Weapon::Cooker => (28.0, 70.0),
            Weapon::Mine | Weapon::Swap => (0.0, 0.0),
            Weapon::Teleport | Weapon::Jet | Weapon::Wall | Weapon::Drill | Weapon::Fan | Weapon::Rope | Weapon::Shotgun | Weapon::Umbrella | Weapon::Undo | Weapon::Paper | Weapon::Train | Weapon::Snake | Weapon::Boulder => (0.0, 0.0),
        }
    }

    /// Segura para dar força.
    pub fn charges(self) -> bool {
        matches!(self, Weapon::Bazooka | Weapon::Grenade | Weapon::Bird | Weapon::Triple | Weapon::Fan | Weapon::Sticky | Weapon::Mole | Weapon::Stink | Weapon::Cooker)
    }

    /// Número da arma na rede.
    pub fn code(self) -> u8 {
        EXTRAS.iter().position(|e| *e == self).map_or(self.slot(), |i| WEAPONS.len() + i) as u8
    }

    pub fn from_code(n: u64) -> Weapon {
        WEAPONS.iter().chain(&EXTRAS).nth(n.min(255) as usize).copied().unwrap_or(Weapon::Shard)
    }

    /// Precisa de um lugar no mapa (o do mouse).
    pub fn targets(self) -> bool {
        matches!(self, Weapon::Strike | Weapon::Teleport | Weapon::Statue | Weapon::Wall | Weapon::Undo | Weapon::Pigeon)
    }

    /// O pavio se escolhe.
    pub fn timed(self) -> bool {
        matches!(self, Weapon::Grenade | Weapon::Sticky)
    }

    /// Explode no que encostar.
    pub(super) fn on_contact(self) -> bool {
        matches!(self, Weapon::Bazooka | Weapon::Bird | Weapon::Triple | Weapon::Shard | Weapon::Bomb | Weapon::Statue | Weapon::Ember | Weapon::Rocket | Weapon::Stink | Weapon::Pigeon)
    }

    /// Ninguém começa com ela nas regras normais.
    pub fn crate_only(self) -> bool {
        AMMO[self.slot()] == 0
    }

    pub(super) fn slot(self) -> usize {
        WEAPONS.iter().position(|&w| w == self).unwrap_or(0)
    }
}
