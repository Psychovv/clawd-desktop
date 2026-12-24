//! Vitórias nos duelos e o que elas liberam: skins (faixa, óculos, capa, aura de fogo, coroa,
//! dourado) e o título que aparece no placar ("Faixa preta"). As seis últimas saem da Guerra de
//! Clawds.
//!
//! Só vitórias contra colegas contam para quase tudo (contra o computador dá para ganhar
//! sempre); o treino libera só a primeira skin.

use crate::sprite::Skin;

/// Placar de duelos de uma pessoa (fica no config).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    /// Vitórias contra colegas.
    pub wins: u32,
    pub losses: u32,
    /// Vitórias contra o computador.
    pub practice_wins: u32,
    /// Vitórias seguidas contra colegas agora, e a melhor sequência que já fez.
    pub streak: u32,
    pub best_streak: u32,
    /// Recorde de embaixadinhas (pegar o Clawd no ar seguidas vezes).
    pub juggle_best: u32,
    /// Torneios ganhos.
    pub titles: u32,
    /// Guerra de Clawds: contra colegas (ganhas e perdidas) e ganhas do computador.
    pub war_wins: u32,
    pub war_losses: u32,
    pub war_practice: u32,
    /// Chefões da Guerra derrubados, na ordem de `war::BOSSES`, e em quantas vezes foi o mais rápido (0: nenhum).
    pub bosses: [u32; 3],
    pub boss_best: [u32; 3],
}

/// Como acabou um duelo, do seu lado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Result {
    Win,
    Loss,
    Draw,
}

/// O que precisa para liberar uma skin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Practice(u32),
    Wins(u32),
    Streak(u32),
    /// Embaixadinhas seguidas.
    Juggles(u32),
    /// Torneios ganhos.
    Titles(u32),
    /// Guerras ganhas de colegas.
    Wars(u32),
    /// Guerras ganhas do computador.
    WarPractice(u32),
}

pub fn need(skin: Skin) -> Option<Need> {
    Some(match skin {
        Skin::None => return None,
        Skin::Bandana => Need::Practice(5),
        Skin::Shades => Need::Wins(3),
        Skin::Cape => Need::Wins(10),
        Skin::Fire => Need::Streak(3),
        Skin::Mohawk => Need::Juggles(15),
        Skin::Crown => Need::Wins(25),
        Skin::Gold => Need::Wins(50),
        Skin::Champion => Need::Titles(1),
        Skin::Helmet => Need::WarPractice(1),
        Skin::Pirate => Need::WarPractice(5),
        Skin::Worm => Need::WarPractice(10),
        Skin::Viking => Need::Wars(1),
        Skin::Astronaut => Need::Wars(3),
        Skin::General => Need::Wars(10),
    })
}

impl Record {
    pub fn unlocked(&self, skin: Skin) -> bool {
        match need(skin) {
            None => true,
            Some(Need::Practice(n)) => self.practice_wins >= n,
            Some(Need::Wins(n)) => self.wins >= n,
            Some(Need::Streak(n)) => self.best_streak >= n,
            Some(Need::Juggles(n)) => self.juggle_best >= n,
            Some(Need::Titles(n)) => self.titles >= n,
            Some(Need::Wars(n)) => self.war_wins >= n,
            Some(Need::WarPractice(n)) => self.war_practice >= n,
        }
    }

    /// Conta um duelo que acabou. Devolve as skins que acabou de liberar.
    pub fn record(&mut self, practice: bool, result: Result) -> Vec<Skin> {
        let before: Vec<Skin> = crate::sprite::SKINS.into_iter().filter(|&s| self.unlocked(s)).collect();
        match (practice, result) {
            (true, Result::Win) => self.practice_wins += 1,
            (true, _) => {}
            (false, Result::Win) => {
                self.wins += 1;
                self.streak += 1;
                self.best_streak = self.best_streak.max(self.streak);
            }
            (false, Result::Loss) => {
                self.losses += 1;
                self.streak = 0;
            }
            (false, Result::Draw) => {}
        }
        crate::sprite::SKINS.into_iter().filter(|&s| self.unlocked(s) && !before.contains(&s)).collect()
    }

    /// Conta uma guerra que acabou. Devolve as skins que acabou de liberar.
    pub fn war(&mut self, practice: bool, result: Result) -> Vec<Skin> {
        let before = *self;
        match (practice, result) {
            (true, Result::Win) => self.war_practice += 1,
            (false, Result::Win) => self.war_wins += 1,
            (false, Result::Loss) => self.war_losses += 1,
            _ => {}
        }
        crate::sprite::SKINS.into_iter().filter(|&s| self.unlocked(s) && !before.unlocked(s)).collect()
    }

    /// Conta um chefão derrubado em `turns` vezes. `true`: foi o mais rápido com ele.
    pub fn boss(&mut self, which: usize, turns: u32) -> bool {
        let (Some(n), Some(best)) = (self.bosses.get_mut(which), self.boss_best.get_mut(which)) else { return false };
        *n += 1;
        let faster = *best == 0 || turns < *best;
        if faster {
            *best = turns;
        }
        faster
    }

    /// Quanto já tem de quanto precisa para liberar (e do quê), se ainda está trancada.
    pub fn progress(&self, skin: Skin) -> Option<(u32, u32, &'static str)> {
        if self.unlocked(skin) {
            return None;
        }
        Some(match need(skin)? {
            Need::Practice(k) => (self.practice_wins, k, "no treino"),
            Need::Wins(k) => (self.wins, k, "vitórias"),
            Need::Streak(k) => (self.streak, k, "seguidas"),
            Need::Juggles(k) => (self.juggle_best, k, "no ar"),
            Need::Titles(k) => (self.titles, k, "torneio"),
            Need::Wars(k) => (self.war_wins, k, if k == 1 { "guerra" } else { "guerras" }),
            Need::WarPractice(k) => (self.war_practice, k, "do robô"),
        })
    }
}

/// Título pelas vitórias contra colegas (vai no placar do duelo).
pub fn title(wins: u32) -> &'static str {
    match wins {
        0 => "",
        1..=2 => "Novato",
        3..=9 => "Briguento",
        10..=24 => "Lutador",
        25..=49 => "Faixa preta",
        _ => "Lenda",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn practice_only_unlocks_the_bandana() {
        let mut r = Record::default();
        assert!(r.unlocked(Skin::None));
        let mut got = Vec::new();
        for _ in 0..100 {
            got.extend(r.record(true, Result::Win));
        }
        assert_eq!(got, vec![Skin::Bandana]);
        assert_eq!((r.wins, r.streak), (0, 0));
        assert!(!r.unlocked(Skin::Shades));
    }

    #[test]
    fn wins_against_colleagues_unlock_the_rest_in_order() {
        let mut r = Record::default();
        let mut got = Vec::new();
        for _ in 0..50 {
            got.extend(r.record(false, Result::Win));
        }
        // a aura vem da sequência (3 seguidas), antes da capa
        assert_eq!(got, vec![Skin::Shades, Skin::Fire, Skin::Cape, Skin::Crown, Skin::Gold]);
        assert_eq!(r.best_streak, 50);
        assert_eq!(title(r.wins), "Lenda");
    }

    #[test]
    fn a_loss_breaks_the_streak_but_keeps_what_was_unlocked() {
        let mut r = Record::default();
        r.record(false, Result::Win);
        r.record(false, Result::Win);
        r.record(false, Result::Loss);
        r.record(false, Result::Draw);
        r.record(false, Result::Win);
        assert_eq!((r.wins, r.losses, r.streak, r.best_streak), (3, 1, 1, 2));
        assert!(!r.unlocked(Skin::Fire));
        assert_eq!(r.record(false, Result::Win), vec![]);
        assert_eq!(r.record(false, Result::Win), vec![Skin::Fire]);
        r.record(false, Result::Loss);
        assert!(r.unlocked(Skin::Fire), "liberou, fica");
    }

    #[test]
    fn wars_unlock_their_own_skins() {
        let mut r = Record::default();
        let got: Vec<Skin> = (0..10).flat_map(|_| r.war(true, Result::Win)).collect();
        assert_eq!(got, vec![Skin::Helmet, Skin::Pirate, Skin::Worm]);
        assert!(r.war(false, Result::Loss).is_empty() && r.war(true, Result::Loss).is_empty());
        let got: Vec<Skin> = (0..10).flat_map(|_| r.war(false, Result::Win)).collect();
        assert_eq!(got, vec![Skin::Viking, Skin::Astronaut, Skin::General]);
        assert_eq!((r.war_wins, r.war_losses, r.war_practice, r.wins), (10, 1, 10, 0));
    }

    #[test]
    fn bosses_keep_the_fastest() {
        let mut r = Record::default();
        assert!(r.boss(1, 30) && !r.boss(1, 30) && !r.boss(1, 41) && r.boss(1, 22) && !r.boss(9, 1));
        assert_eq!((r.bosses, r.boss_best), ([0, 4, 0], [0, 22, 0]));
    }

    #[test]
    fn progress_says_what_is_missing() {
        let r = Record { wins: 7, practice_wins: 4, ..Record::default() };
        assert_eq!((title(0), title(3), title(25)), ("", "Briguento", "Faixa preta"));
        assert_eq!(r.progress(Skin::Cape), Some((7, 10, "vitórias")));
        assert_eq!(r.progress(Skin::Bandana), Some((4, 5, "no treino")));
        assert_eq!(r.progress(Skin::Fire), Some((0, 3, "seguidas")));
        assert_eq!(r.progress(Skin::Mohawk), Some((0, 15, "no ar")));
        let k = Record { juggle_best: 15, ..r };
        assert!(k.unlocked(Skin::Mohawk) && !r.unlocked(Skin::Mohawk), "moicano: 15 embaixadinhas");
        assert_eq!((r.progress(Skin::Shades), r.progress(Skin::None)), (None, None));
    }
}
