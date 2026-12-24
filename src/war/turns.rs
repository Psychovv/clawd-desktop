//! A passagem da vez: começar, esperar tudo parar, contar o estrago, passar para o outro time e acabar.

use super::news::Tally;
use super::things::{CRATE_CHANCE, MAX_CRATES};
use super::{guns, moves, Phase, War, Weapon};

/// Resultado na tela antes do replay e do resumo.
const END_MS: u64 = 2200;
/// Depois de tudo parar, quanto espera até o próximo turno.
const CALM_MS: u64 = 700;
/// E um pouco mais quando alguém tem algo a dizer.
const TALK_MS: u64 = 600;
/// Quantas vezes a mais a maré espera no Chefão.
const LATE: u32 = 8;
/// Ninguém para quieto por esse tempo: segue o jogo assim mesmo.
const SETTLE_MAX_MS: u64 = 9000;

impl War {
    /// O resultado já ficou tempo bastante na tela?
    pub fn finished(&self) -> Option<Option<usize>> {
        match self.phase {
            Phase::Over { winner, at } if self.now >= at + END_MS => Some(winner),
            _ => None,
        }
    }

    pub fn tide(&self) -> bool {
        self.turn >= self.tide_turn()
    }

    /// Turno em que a maré começa. Contra um chefe ela espera mais: quem tem que apertar é ele.
    pub fn tide_turn(&self) -> u32 {
        self.rules.tide_turn(self.map) + if self.boss.is_some() { LATE } else { 0 }
    }

    pub(super) fn begin_turn(&mut self) {
        self.turn += 1;
        self.turn_at = self.now;
        let wind = (self.rng.next() * 2.0 - 1.0).clamp(-1.0, 1.0);
        if self.gale > 0 {
            self.gale -= 1;
        } else {
            self.wind = wind;
        }
        self.throws = 0;
        self.gait = moves::Gait::default();
        self.drop_tools();
        self.glide = false;
        self.sicken();
        self.stand();
        self.picking = false;
        self.tally = Tally::start(self);
        self.boss_rests();
        self.weapon = Weapon::Bazooka;
        self.charge = None;
        (self.fuse, self.barrels) = (guns::FUSE, 0);
        self.armed = false;
        self.strong = false;
        self.phase = Phase::Turn { until: self.now + self.rules.turn_ms() };
        self.raise_tide();
        if self.turn > 1 && self.crates.len() < MAX_CRATES && self.rng.chance(CRATE_CHANCE) {
            self.drop_crate();
        }
        if self.crates.len() < MAX_CRATES {
            self.bait();
        }
    }

    /// Passa a vez para o próximo vivo do outro time, ou acaba.
    fn next_turn(&mut self) {
        if self.boss.is_some() {
            if let Some(winner) = self.verdict() {
                self.phase = Phase::Over { winner, at: self.now };
                return;
            }
        }
        let left = [0, 1].map(|t| if self.king(t).is_some_and(|k| !self.fighters[k].alive) { 0 } else { self.alive(t) });
        if self.boss.is_none() && left.contains(&0) {
            let winner = match left {
                [0, 0] => None,
                [0, _] => Some(1),
                _ => Some(0),
            };
            self.phase = Phase::Over { winner, at: self.now };
            return;
        }
        let team = self.next_team();
        // (no Chefão, com um time todo fora, o outro joga as duas)
        let team = if left[team] == 0 { 1 - team } else { team };
        let size = self.rules.team();
        let pick = (0..size).map(|i| (self.next[team] + i) % size).find(|&i| self.fighters[team * size + i].alive).unwrap_or(0);
        self.next[team] = (pick + 1) % size;
        self.active = team * size + pick;
        self.begin_turn();
    }

    pub(super) fn settle(&mut self) {
        self.charge = None;
        self.barrels = 0;
        self.drop_tools();
        self.glide = false;
        self.fighters[self.active].walking = false;
        self.phase = Phase::Settle { since: self.now, calm: self.now };
    }

    /// Espera todo mundo parar; quem zerou a vida explode, um de cada vez.
    pub(super) fn count_damage(&mut self, since: u64, calm: u64) {
        let late = self.now > since + SETTLE_MAX_MS;
        let moving = self.fighters.iter().any(|f| f.alive && !f.grounded) || self.props.iter().any(|p| p.fuse.is_some() || p.vy > 0.0) || !self.shells.is_empty();
        if moving && !late {
            self.phase = Phase::Settle { since, calm: self.now };
            return;
        }
        if self.now < calm + CALM_MS && !late {
            return;
        }
        if let Some(i) = self.fighters.iter().position(|f| f.alive && f.hp <= 0) {
            let (x, y) = (self.fighters[i].x, self.fighters[i].y - 3.0);
            self.fighters[i].alive = false;
            self.explode(x, y, 10.0, 18.0);
            self.phase = Phase::Settle { since: self.now, calm: self.now };
            return;
        }
        if !std::mem::replace(&mut self.tally.told, true) {
            if let Some(news) = self.judge() {
                self.news = Some(news);
                self.phase = Phase::Settle { since: self.now, calm: self.now + TALK_MS };
                return;
            }
        }
        if !self.surprise() && !self.boss_turn() {
            self.next_turn();
        }
    }

    /// O time desistiu: o outro ganha na hora.
    pub fn forfeit(&mut self, team: usize) {
        if !matches!(self.phase, Phase::Over { .. }) {
            self.charge = None;
            self.drop_tools();
            self.shells.clear();
            let winner = if self.boss.is_some() { None } else { Some(1 - team) };
            self.phase = Phase::Over { winner, at: self.now };
        }
    }
}
