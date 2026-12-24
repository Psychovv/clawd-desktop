//! Conquistas: medalhas no painel por coisas que vocês fizeram juntos. A conta é pura: o app
//! junta os números (`Stats`) e pergunta quais ainda não tinha.

/// Tudo que conta para alguma conquista.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub pets: u32,
    pub throws: u32,
    pub notes: u32,
    pub visits: u32,
    pub cookies: u32,
    pub wins: u32,
    pub practice_wins: u32,
    pub juggle_best: u32,
    pub duo_best: u32,
    pub baskets: u32,
    pub hoop_best: u32,
    /// Tipos diferentes de coisinha na coleção (de 10).
    pub found: u32,
    pub castles: u32,
    pub titles: u32,
    /// Maior amizade com o Clawd de um colega (brincadeiras juntos).
    pub friendship: u32,
    pub focus: u32,
    /// Guerras ganhas do computador e de colegas.
    pub war_practice: u32,
    pub war_wins: u32,
    /// Chefões diferentes da Guerra já derrubados (de 3).
    pub bosses: u32,
    /// Mais ondas vencidas numa invasão.
    pub invasion_best: u32,
}

pub struct Achievement {
    pub id: &'static str,
    pub emoji: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    done: fn(&Stats) -> bool,
}

impl Achievement {
    pub fn done(&self, s: &Stats) -> bool {
        (self.done)(s)
    }
}

pub const ALL: [Achievement; 24] = [
    Achievement { id: "carinho", emoji: "💛", name: "Primeiro carinho", about: "Fazer carinho nele", done: |s| s.pets >= 1 },
    Achievement { id: "carinho100", emoji: "🥰", name: "100 carinhos", about: "Muito amor", done: |s| s.pets >= 100 },
    Achievement { id: "arremesso", emoji: "🚀", name: "Lá vai ele!", about: "Arremessar 10 vezes", done: |s| s.throws >= 10 },
    Achievement { id: "recado", emoji: "✉️", name: "Carteiro", about: "Mandar 10 recados", done: |s| s.notes >= 10 },
    Achievement { id: "visita", emoji: "🧳", name: "Viajante", about: "Visitar colegas 10 vezes", done: |s| s.visits >= 10 },
    Achievement { id: "biscoito", emoji: "🍪", name: "Comilão", about: "20 biscoitos", done: |s| s.cookies >= 20 },
    Achievement { id: "duelo", emoji: "🥊", name: "Primeiro duelo", about: "Vencer um colega", done: |s| s.wins >= 1 },
    Achievement { id: "treino", emoji: "🤖", name: "Treinado", about: "10 vitórias no treino", done: |s| s.practice_wins >= 10 },
    Achievement { id: "lenda", emoji: "👑", name: "Lenda", about: "50 vitórias", done: |s| s.wins >= 50 },
    Achievement { id: "embaixadinha", emoji: "⚽", name: "Craque", about: "15 embaixadinhas", done: |s| s.juggle_best >= 15 },
    Achievement { id: "dupla", emoji: "🤝", name: "Tabelinha", about: "10 toques em dupla", done: |s| s.duo_best >= 10 },
    Achievement { id: "cesta", emoji: "🏀", name: "Cestinha", about: "5 cestas seguidas", done: |s| s.hoop_best >= 5 },
    Achievement { id: "cestas", emoji: "🎯", name: "Arremessador", about: "100 cestas", done: |s| s.baskets >= 100 },
    Achievement { id: "colecao", emoji: "🧺", name: "Colecionador", about: "Completar a coleção", done: |s| s.found >= 10 },
    Achievement { id: "castelo", emoji: "🏰", name: "Arquiteto", about: "Terminar um castelinho", done: |s| s.castles >= 1 },
    Achievement { id: "campeao", emoji: "🏆", name: "Campeão", about: "Ganhar um torneio", done: |s| s.titles >= 1 },
    Achievement { id: "amigo", emoji: "💞", name: "Melhores amigos", about: "15 brincadeiras juntos", done: |s| s.friendship >= 15 },
    Achievement { id: "foco", emoji: "🍅", name: "Focado", about: "10 pomodoros", done: |s| s.focus >= 10 },
    Achievement { id: "soldado", emoji: "🪖", name: "Recruta", about: "Ganhar uma guerra", done: |s| s.war_practice + s.war_wins >= 1 },
    Achievement { id: "estrategista", emoji: "🗺️", name: "Estrategista", about: "10 guerras contra o robô", done: |s| s.war_practice >= 10 },
    Achievement { id: "general", emoji: "🎖️", name: "General", about: "5 guerras contra colegas", done: |s| s.war_wins >= 5 },
    Achievement { id: "chefao", emoji: "🐲", name: "Derruba-gigante", about: "Vencer os 3 chefões", done: |s| s.bosses >= 3 },
    Achievement { id: "invasao", emoji: "👾", name: "Caça-grudes", about: "Derrubar o Rei Grude", done: |s| s.invasion_best >= crate::invasion::BOSS_EVERY },
    Achievement { id: "muralha", emoji: "🛡️", name: "Muralha", about: "9 ondas numa invasão", done: |s| s.invasion_best >= 9 },
];

/// Conquistas novas (que ainda não estão em `have`).
pub fn new_ones<'a>(s: &Stats, have: &[String]) -> Vec<&'a Achievement> {
    ALL.iter().filter(|a| a.done(s) && !have.iter().any(|h| h == a.id)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlocks_once() {
        let s = Stats { pets: 3, wins: 1, ..Default::default() };
        let got: Vec<&str> = new_ones(&s, &[]).iter().map(|a| a.id).collect();
        assert_eq!(got, vec!["carinho", "duelo"]);
        assert!(new_ones(&s, &["carinho".into(), "duelo".into()]).is_empty());
        let two = Stats { bosses: 2, ..Default::default() };
        assert!(new_ones(&two, &[]).is_empty());
        assert_eq!(new_ones(&Stats { bosses: 3, ..two }, &[])[0].id, "chefao");
        let ids: Vec<&str> = ALL.iter().map(|a| a.id).collect();
        let mut dedup = ids.clone();
        dedup.sort();
        dedup.dedup();
        assert_eq!(ids.len(), dedup.len(), "ids repetidos");
    }
}
