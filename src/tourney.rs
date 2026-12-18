//! Torneio de duelo (chaveamento de 4 ou 8). Entram você, colegas online e o computador para
//! completar. As suas lutas são duelos de verdade (com o colega, se ele aceitar; senão é W.O.;
//! com o computador, um treino). As lutas entre os outros são sorteadas pelo placar de cada um.
//! Quem ganha a final leva a skin exclusiva de campeão.

use crate::rng::Rng;

/// Quem está no torneio.
#[derive(Clone, Debug, PartialEq)]
pub struct Entrant {
    pub name: String,
    /// Colega da rede (`None`: computador, ou você).
    pub peer: Option<u64>,
    /// Vitórias contra colegas (pesa no sorteio das lutas dos outros).
    pub wins: u32,
}

/// Com quem é a sua próxima luta.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    /// Duelo com um colega (convite).
    Peer { id: u64, name: String },
    /// Treino contra o computador.
    Bot { name: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Esperando a sua luta da rodada.
    Waiting,
    /// Você perdeu (e quem ganhou o torneio no fim).
    Out { champion: String },
    /// Você é o campeão!
    Champion,
}

pub struct Tourney {
    pub players: Vec<Entrant>,
    /// Quem ainda está na disputa, na ordem do chaveamento.
    alive: Vec<usize>,
    pub state: State,
    rng: Rng,
}

/// Nomes do computador para completar a chave.
const BOTS: [&str; 7] = ["Robô Laranja", "Robô Azul", "Robô Verde", "Robô Roxo", "Robô Rosa", "Robô Cinza", "Robô Dourado"];

impl Tourney {
    /// `size`: 4 ou 8. Você é sempre o jogador 0.
    pub fn new(me: &str, my_wins: u32, colleagues: &[(u64, String, u32)], size: usize, seed: u64) -> Tourney {
        let size = if size >= 8 { 8 } else { 4 };
        let mut rng = Rng::new(seed);
        let mut players = vec![Entrant { name: me.to_string(), peer: None, wins: my_wins }];
        for (id, name, wins) in colleagues.iter().take(size - 1) {
            players.push(Entrant { name: name.clone(), peer: Some(*id), wins: *wins });
        }
        let mut b = 0;
        while players.len() < size {
            players.push(Entrant { name: BOTS[b % BOTS.len()].to_string(), peer: None, wins: 2 });
            b += 1;
        }
        // embaralha o chaveamento
        let mut alive: Vec<usize> = (0..size).collect();
        for i in (1..alive.len()).rev() {
            let j = ((rng.next() * (i + 1) as f32) as usize).min(i);
            alive.swap(i, j);
        }
        Tourney { players, alive, state: State::Waiting, rng }
    }

    /// Nome da rodada de agora ("quartas", "semifinal", "final").
    pub fn round(&self) -> &'static str {
        match self.alive.len() {
            8 => "quartas de final",
            4 => "semifinal",
            2 => "final",
            _ => "torneio",
        }
    }

    fn opponent(&self) -> Option<usize> {
        let pos = self.alive.iter().position(|&p| p == 0)?;
        self.alive.get(pos ^ 1).copied()
    }

    /// A sua próxima luta (enquanto você está no torneio).
    pub fn next(&self) -> Option<Next> {
        if self.state != State::Waiting {
            return None;
        }
        let o = &self.players[self.opponent()?];
        Some(match o.peer {
            Some(id) => Next::Peer { id, name: o.name.clone() },
            None => Next::Bot { name: o.name.clone() },
        })
    }

    /// Luta entre dois que não são você: ganha quem tem mais vitórias, mais ou menos.
    fn simulate(&mut self, a: usize, b: usize) -> usize {
        let (wa, wb) = (self.players[a].wins as f32 + 3.0, self.players[b].wins as f32 + 3.0);
        if self.rng.next() < wa / (wa + wb) {
            a
        } else {
            b
        }
    }

    /// Acabou a sua luta da rodada (`won`: você ganhou, ou foi W.O.). Sorteia as outras lutas,
    /// passa para a próxima rodada e devolve as falas do que aconteceu.
    pub fn report(&mut self, won: bool) -> Vec<String> {
        let mut lines = Vec::new();
        if self.state != State::Waiting {
            return lines;
        }
        let round = self.round();
        let mut next = Vec::new();
        for pair in self.alive.clone().chunks(2) {
            let (a, b) = (pair[0], pair[1]);
            let w = if a == 0 || b == 0 {
                let other = if a == 0 { b } else { a };
                if won {
                    0
                } else {
                    other
                }
            } else {
                let w = self.simulate(a, b);
                let l = if w == a { b } else { a };
                lines.push(format!("{round}: {} venceu {}", self.players[w].name, self.players[l].name));
                w
            };
            next.push(w);
        }
        self.alive = next;
        if !won {
            // fora: o resto se resolve sozinho
            while self.alive.len() > 1 {
                let mut n = Vec::new();
                for pair in self.alive.clone().chunks(2) {
                    n.push(self.simulate(pair[0], pair[1]));
                }
                self.alive = n;
            }
            let champion = self.players[self.alive[0]].name.clone();
            lines.push(format!("{champion} é o campeão do torneio! 🏆"));
            self.state = State::Out { champion };
        } else if self.alive.len() == 1 {
            self.state = State::Champion;
        }
        lines
    }

    /// Como está a chave (para o painel).
    pub fn summary(&self) -> String {
        match &self.state {
            State::Champion => "Você é o campeão! 🏆".to_string(),
            State::Out { champion } => format!("Você caiu. Campeão: {champion}"),
            State::Waiting => match self.next() {
                Some(Next::Peer { name, .. } | Next::Bot { name }) => format!("{}: você x {name}", capital(self.round())),
                None => String::new(),
            },
        }
    }

    pub fn over(&self) -> bool {
        self.state != State::Waiting
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winning_every_fight_makes_you_champion() {
        let mates = vec![(10, "Ana".to_string(), 5), (11, "Bruno".to_string(), 1)];
        let mut t = Tourney::new("Vini", 3, &mates, 8, 7);
        assert_eq!(t.players.len(), 8);
        assert_eq!(t.players.iter().filter(|p| p.peer.is_some()).count(), 2);
        let rounds = ["quartas de final", "semifinal", "final"];
        for r in rounds {
            assert_eq!(t.round(), r);
            assert!(t.next().is_some());
            t.report(true);
        }
        assert_eq!(t.state, State::Champion);
        assert!(t.next().is_none());
    }

    #[test]
    fn losing_ends_it_and_names_a_champion() {
        let mut t = Tourney::new("Vini", 0, &[], 4, 3);
        assert!(matches!(t.next(), Some(Next::Bot { .. })));
        let lines = t.report(false);
        let State::Out { champion } = &t.state else { panic!("{:?}", t.state) };
        assert_ne!(champion, "Vini");
        assert!(lines.last().unwrap().contains("campeão"));
        assert!(t.over());
    }

    #[test]
    fn colleagues_fight_you_for_real() {
        let mates = vec![(10, "Ana".to_string(), 5), (11, "Bruno".to_string(), 1), (12, "Carla".to_string(), 2)];
        let mut saw_peer = false;
        for seed in 0..10 {
            let t = Tourney::new("Vini", 3, &mates, 4, seed);
            saw_peer |= matches!(t.next(), Some(Next::Peer { .. }));
            assert!(t.summary().starts_with("Semifinal: você x "));
        }
        assert!(saw_peer);
    }
}
