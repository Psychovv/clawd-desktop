//! As regras de uma partida: quantos Clawds, quanta vida, tempo da vez, quando a maré sobe e as
//! armas. Cada regra é uma posição em `RULES`, e é assim que ela vai para o config e para a rede.

use super::arms::AMMO;
use super::{Weapon, ENDLESS, WEAPONS};
use crate::warmap::Map;

pub const COUNT: usize = 6;

/// Uma regra no painel: o nome, a explicação e as opções.
pub struct Rule {
    pub name: &'static str,
    pub about: &'static str,
    pub options: &'static [&'static str],
}

pub const RULES: [Rule; COUNT] = [
    Rule { name: "Clawds por time", about: "Menos gente, partida mais curta.", options: &["1", "2", "3", "4", "5"] },
    Rule { name: "Vida", about: "Com quanto cada um começa.", options: &["50", "100", "150"] },
    Rule { name: "Tempo da vez", about: "Quanto dá para andar e mirar.", options: &["15 s", "30 s", "45 s", "60 s"] },
    Rule { name: "Maré", about: "Quando a água começa a subir.", options: &["Cedo", "Normal", "Tarde"] },
    Rule { name: "Armas", about: "Só as que não acabam, o normal ou fartura.", options: &["Só o básico", "Normal", "Fartura"] },
    Rule { name: "Regra maluca", about: "Muda o jogo todo.", options: &["Nenhuma", "Vampiro", "Rei", "Leveza", "Ventania"] },
];

const TEAMS: [usize; 5] = [1, 2, 3, 4, 5];
const HPS: [i32; 3] = [50, 100, 150];

/// A regra que muda o jogo todo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Twist {
    None,
    /// Quem machuca o outro time se cura.
    Vampire,
    /// Perdeu o rei (o primeiro do time), perdeu o jogo.
    King,
    /// Gravidade baixa.
    Light,
    /// O vento empurra até quem está no ar.
    Gale,
}

const TWISTS: [Twist; 5] = [Twist::None, Twist::Vampire, Twist::King, Twist::Light, Twist::Gale];

impl Twist {
    /// O que muda, para o painel e o começo do jogo.
    pub fn about(self) -> &'static str {
        match self {
            Twist::None => "",
            Twist::Vampire => "vampiro: quem machuca se cura",
            Twist::King => "rei: perdeu o de coroa, perdeu o jogo",
            Twist::Light => "leveza: todo mundo pula mais alto",
            Twist::Gale => "ventania: o vento carrega quem está no ar",
        }
    }
}

const TIMES: [u64; 4] = [15_000, 30_000, 45_000, 60_000];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules([u8; COUNT]);

impl Default for Rules {
    fn default() -> Rules {
        Rules([2, 1, 1, 1, 1, 0])
    }
}

impl Rules {
    /// Posição escolhida em cada regra. O que não existe vira a regra normal.
    pub fn from_picks(picks: impl IntoIterator<Item = u64>) -> Rules {
        let mut rules = Rules::default();
        for (i, n) in picks.into_iter().take(COUNT).enumerate() {
            rules.set(i, n.min(255) as u8);
        }
        rules
    }

    pub fn picks(self) -> [u8; COUNT] {
        self.0
    }

    pub fn set(&mut self, rule: usize, pick: u8) {
        if RULES.get(rule).is_some_and(|r| (pick as usize) < r.options.len()) {
            self.0[rule] = pick;
        }
    }

    /// Clawds por time.
    pub fn team(self) -> usize {
        TEAMS[self.0[0] as usize]
    }

    /// Vida de cada um.
    pub fn hp(self) -> i32 {
        HPS[self.0[1] as usize]
    }

    pub fn turn_ms(self) -> u64 {
        TIMES[self.0[2] as usize]
    }

    /// Turno em que a maré começa a subir (ela sempre sobe: é o que garante que a guerra acaba).
    pub fn tide_turn(self, map: Map) -> u32 {
        let normal = map.tide_turn();
        match self.0[3] {
            0 => normal / 2,
            1 => normal,
            _ => normal + 12,
        }
    }

    pub fn twist(self) -> Twist {
        TWISTS[self.0[5] as usize]
    }

    /// Munição de cada time no começo.
    pub(super) fn ammo(self) -> [u8; WEAPONS.len()] {
        AMMO.map(|n| match self.0[4] {
            _ if n == ENDLESS => n,
            0 => 0,
            1 => n,
            _ => n + 2,
        })
    }

    /// A arma existe nesta partida (as caixas só trazem as que existem)?
    pub(super) fn allows(self, w: Weapon) -> bool {
        self.0[4] > 0 || AMMO[w.slot()] == ENDLESS
    }

    /// "3 contra 3, 100 de vida, 30 s por vez".
    pub fn line(self) -> String {
        let n = self.team();
        format!("{n} contra {n}, {}", self.rest())
    }

    /// O mesmo no Chefão em Dupla, em que ninguém está contra ninguém: "3 Clawds por time, 100 de vida...".
    pub fn line_duo(self) -> String {
        match self.team() {
            1 => format!("1 Clawd por time, {}", self.rest()),
            n => format!("{n} Clawds por time, {}", self.rest()),
        }
    }

    fn rest(self) -> String {
        let arms = match self.0[4] {
            0 => ", só armas básicas",
            1 => "",
            _ => ", fartura de armas",
        };
        let twist = self.twist().about().split(':').next().filter(|t| !t.is_empty()).map_or(String::new(), |t| format!(", regra {t}"));
        format!("{} de vida, {} s por vez{arms}{twist}", self.hp(), self.turn_ms() / 1000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_option_means_something_and_garbage_is_ignored() {
        for (i, r) in RULES.iter().enumerate() {
            for n in 0..r.options.len() {
                let mut rules = Rules::default();
                rules.set(i, n as u8);
                assert_eq!(rules.picks()[i], n as u8);
                assert!(rules.team() > 0 && rules.hp() > 0 && rules.turn_ms() > 0 && rules.tide_turn(Map::Volcano) > 1);
                assert_eq!(Rules::from_picks(rules.picks().map(u64::from)), rules);
            }
            // o rótulo e o valor andam juntos
            assert_eq!(r.options.len(), [TEAMS.len(), HPS.len(), TIMES.len(), 3, 3, TWISTS.len()][i]);
        }
        assert_eq!(Rules::from_picks([99, u64::MAX, 7]), Rules::default());
        assert_eq!(Rules::from_picks([]), Rules::default());
        assert_eq!(Rules::default().line(), "3 contra 3, 100 de vida, 30 s por vez");
        assert_eq!(Rules::default().line_duo(), "3 Clawds por time, 100 de vida, 30 s por vez");
        assert_eq!(Rules::from_picks([0, 0, 0, 1, 1, 1]).line(), "1 contra 1, 50 de vida, 15 s por vez, regra vampiro");
    }

    #[test]
    fn the_basics_leave_only_what_never_ends() {
        let basic = Rules::from_picks([2, 1, 1, 1, 0]);
        assert!(basic.ammo().iter().all(|&n| n == 0 || n == ENDLESS));
        assert!(basic.allows(Weapon::Grenade) && !basic.allows(Weapon::Statue));
    }
}
