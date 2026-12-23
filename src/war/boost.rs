//! As caixas de efeito: valem na hora, para quem pegou.

use super::{Fx, Loot, War, Weapon};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boost {
    /// O próximo ataque deste Clawd tira o dobro.
    Double,
    /// Vida azul por cima da outra: acaba primeiro.
    Shield,
    /// O time joga outra vez assim que esta acabar.
    Again,
}

pub const BOOSTS: [Boost; 3] = [Boost::Double, Boost::Shield, Boost::Again];
/// O peso de cada um no sorteio: a vez extra é rara.
const ODDS: [f32; 3] = [5.0, 5.0, 1.5];
/// Quanto o escudo aguenta.
pub const SHIELD: i32 = 40;

impl Boost {
    pub fn name(self) -> &'static str {
        match self {
            Boost::Double => "Dano em dobro",
            Boost::Shield => "Escudo",
            Boost::Again => "Vez extra",
        }
    }

    /// Escolhe um, com `roll` de 0 a 1.
    pub(super) fn pick(roll: f32) -> Boost {
        let mut left = roll * ODDS.iter().sum::<f32>();
        let at = ODDS.iter().position(|w| {
            left -= w;
            left < 0.0
        });
        BOOSTS[at.unwrap_or(0)]
    }
}

impl War {
    /// O Clawd `i` pegou uma caixa de efeito.
    pub(super) fn boost(&mut self, i: usize, boost: Boost) {
        let f = &mut self.fighters[i];
        match boost {
            Boost::Double => f.double = true,
            Boost::Shield => f.shield = SHIELD,
            Boost::Again => self.again[f.team] = true,
        }
    }

    /// Vai atacar: o dano em dobro, se tiver, vale até o fim desta vez.
    pub(super) fn wind_up(&mut self) {
        self.tally.fired = true;
        self.strong |= std::mem::take(&mut self.fighters[self.active].double);
    }

    /// Quantas vezes o dano desta arma vale agora. (O que o mapa solta não conta.)
    pub(super) fn power(&self, w: Weapon) -> f32 {
        let wild = matches!(w, Weapon::Ember | Weapon::Snow | Weapon::Rocket | Weapon::Paper | Weapon::Train | Weapon::Snake | Weapon::Boulder);
        if self.strong && !wild { 2.0 } else { 1.0 }
    }

    /// O escudo segura o que der; devolve o que passou.
    pub(super) fn block(&mut self, i: usize, dmg: i32) -> i32 {
        let f = &mut self.fighters[i];
        let held = dmg.min(f.shield);
        if held > 0 {
            f.shield -= held;
            let (x, y) = (f.x, f.y - 16.0);
            self.effect(Fx::Block(held), x, y);
        }
        dmg - held
    }

    /// De quem é a próxima vez, contando a vez extra.
    pub(super) fn next_team(&mut self) -> usize {
        let team = self.acting().team;
        if std::mem::take(&mut self.again[team]) { team } else { 1 - team }
    }

    /// Uma caixa de efeito, ou de vida.
    pub(super) fn treat(&mut self) -> Loot {
        if self.rng.chance(0.4) { Loot::Boost(Boost::pick(self.rng.next())) } else { Loot::Health }
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    use crate::warmap::Map;

    /// Dois times num chão liso, com o inimigo a 90 pixels.
    fn flat() -> War {
        let mut war = War::with_rules(Map::Isles, 7, Rules::from_picks([1, 1, 1, 1, 1]));
        war.world.land = Land::empty(warmap::W, warmap::H);
        war.world.land.rect(0, 200, warmap::W, 100, 1);
        war.props.clear();
        for (i, f) in war.fighters.iter_mut().enumerate() {
            (f.x, f.y, f.grounded, f.dir) = ([60.0, 700.0, 150.0, 800.0][i], 200.0, true, 1.0);
        }
        (war.active, war.wind, war.turn) = (0, 0.0, 3);
        war
    }

    fn gift(war: &mut War, i: usize, boost: Boost) {
        let (x, y) = (war.fighters[i].x, war.fighters[i].y);
        war.crates.push(Crate { x, y, loot: Loot::Boost(boost), grounded: true });
        war.step(Input::default());
        assert!(war.crates.is_empty());
    }

    fn end_turn(war: &mut War) {
        let turn = war.turn;
        while war.turn == turn && !matches!(war.phase, Phase::Over { .. }) {
            war.step(Input::default());
        }
    }

    /// Um tiro de espingarda no inimigo da frente.
    fn hit(war: &mut War) -> i32 {
        let before = war.fighters[2].hp;
        war.fighters[0].aim = 0.0;
        war.step(Input { weapon: Some(Weapon::Shotgun), ..Input::default() });
        war.step(Input { fire: true, ..Input::default() });
        war.step(Input::default());
        before - war.fighters[2].hp
    }

    #[test]
    fn double_damage_lasts_for_one_attack_turn() {
        let one = hit(&mut flat());
        let mut war = flat();
        gift(&mut war, 0, Boost::Double);
        // andar e esperar não gasta
        assert!(war.fighters[0].double && !war.strong);
        assert_eq!(hit(&mut war), 2 * one);
        assert!(!war.fighters[0].double);
        end_turn(&mut war);
        assert!(!war.strong, "a vez do outro é normal");
    }

    #[test]
    fn the_shield_goes_first_and_small_hits_only_wear_it() {
        let mut war = flat();
        gift(&mut war, 0, Boost::Shield);
        war.hurt(0, 10);
        assert_eq!((war.fighters[0].hp, war.fighters[0].shield), (100, 30));
        assert!(war.fighters[0].hurt_until <= war.now, "o escudo não encerra a vez");
        war.hurt(0, 50);
        assert_eq!((war.fighters[0].hp, war.fighters[0].shield), (80, 0));
    }

    #[test]
    fn the_extra_turn_happens_once() {
        let mut war = flat();
        gift(&mut war, 0, Boost::Again);
        war.step(Input { skip: true, ..Input::default() });
        end_turn(&mut war);
        assert_eq!(war.acting().team, 0);
        war.step(Input { skip: true, ..Input::default() });
        end_turn(&mut war);
        assert_eq!(war.acting().team, 1);
    }

    #[test]
    fn every_boost_shows_up_and_the_extra_turn_is_rare() {
        let mut war = flat();
        let mut seen = [0; 3];
        for _ in 0..3000 {
            if let Loot::Boost(b) = war.treat() {
                seen[BOOSTS.iter().position(|k| *k == b).unwrap()] += 1;
            }
        }
        assert!(seen.iter().all(|n| *n > 50) && seen[2] * 2 < seen[0], "{seen:?}");
    }
}
