//! O mapa do dia: a data escolhe o terreno, o vento e as caixas, iguais para todo mundo. Sempre
//! contra o robô normal e com as regras normais, para o placar valer.

use super::{Rules, War};
use crate::rng::Rng;
use crate::warmap::{Map, MAPS};

/// Mapa e sorteio do dia (AAAAMMDD).
pub fn pick(day: u32) -> (Map, u64) {
    let seed = u64::from(day).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0xc1a3d;
    let i = (Rng::new(seed).next() * MAPS.len() as f32) as usize;
    (MAPS[i.min(MAPS.len() - 1)], seed)
}

pub fn war(day: u32) -> War {
    let (map, seed) = pick(day);
    War::with_rules(map, seed, Rules::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_gets_the_same_map_and_it_changes_with_the_day() {
        assert!(war(20261222).world.land == war(20261222).world.land);
        assert_ne!(pick(20261222).1, pick(20261223).1);
        // no mês aparecem quase todos os mapas
        let seen: std::collections::HashSet<_> = (20261201..=20261231).map(|d| pick(d).0.code()).collect();
        assert!(seen.len() >= 6, "{}", seen.len());
    }
}
