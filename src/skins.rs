//! Vitórias nos duelos e o que elas liberam: skins (faixa, óculos, capa, aura de fogo, coroa,
//! dourado) e o título que aparece no placar ("Faixa preta").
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
}

pub fn need(skin: Skin) -> Option<Need> {
    Some(match skin {
        Skin::None => return None,
        Skin::Bandana => Need::Practice(5),
        Skin::Shades => Need::Wins(3),
        Skin::Cape => Need::Wins(10),
        Skin::Fire => Need::Streak(3),
        Skin::Crown => Need::Wins(25),
        Skin::Gold => Need::Wins(50),
    })
}

fn plural(n: u32, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

impl Record {
    pub fn unlocked(&self, skin: Skin) -> bool {
        match need(skin) {
            None => true,
            Some(Need::Practice(n)) => self.practice_wins >= n,
            Some(Need::Wins(n)) => self.wins >= n,
            Some(Need::Streak(n)) => self.best_streak >= n,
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

    /// Linha do menu para uma skin: o nome e, trancada, quanto falta.
    pub fn label(&self, skin: Skin) -> String {
        let Some(n) = need(skin) else { return skin.name().into() };
        if self.unlocked(skin) {
            return skin.name().into();
        }
        let (goal, left) = match n {
            Need::Practice(k) => (plural(k, "vitória contra o computador", "vitórias contra o computador"), k - self.practice_wins),
            Need::Wins(k) => (plural(k, "vitória contra colegas", "vitórias contra colegas"), k - self.wins),
            Need::Streak(k) => (format!("{k} vitórias seguidas contra colegas"), k.saturating_sub(self.streak)),
        };
        format!("🔒 {} — {goal} (falta{} {left})", skin.name(), if left == 1 { "" } else { "m" })
    }

    /// Resumo para o menu.
    pub fn summary(&self) -> String {
        format!(
            "{} contra colegas · {} · melhor sequência: {}",
            plural(self.wins, "vitória", "vitórias"),
            plural(self.practice_wins, "no treino", "no treino"),
            self.best_streak
        )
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
    fn labels_say_what_is_missing() {
        let r = Record { wins: 7, practice_wins: 4, ..Record::default() };
        assert_eq!(r.label(Skin::Shades), "Óculos escuros");
        assert_eq!(r.label(Skin::Cape), "🔒 Capa de herói — 10 vitórias contra colegas (faltam 3)");
        assert_eq!(r.label(Skin::Bandana), "🔒 Faixa de lutador — 5 vitórias contra o computador (falta 1)");
        assert_eq!(r.label(Skin::Fire), "🔒 Aura de fogo — 3 vitórias seguidas contra colegas (faltam 3)");
        assert_eq!(r.summary(), "7 vitórias contra colegas · 4 no treino · melhor sequência: 0");
        assert_eq!((title(0), title(3), title(25)), ("", "Briguento", "Faixa preta"));
    }
}
