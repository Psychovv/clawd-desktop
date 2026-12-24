//! O que aconteceu na vez, contado numa frase, e o que alguém tem a dizer sobre isso.

use super::{War, HALF};

/// Dano que já merece comentário.
const BIG: i32 = 45;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Talk {
    /// Se machucou sozinho.
    OwnFoot,
    /// Se eliminou.
    OwnGoal,
    /// Caiu na água na própria vez.
    Fell,
    /// Acertou alguém do time.
    Friend,
    Kill,
    /// Dois ou mais de uma vez.
    Many,
    /// Jogou alguém na água.
    Swim,
    /// Tirou muita vida.
    Ouch,
    /// Não acertou ninguém.
    Miss,
    /// Tirou um bom pedaço do chefe.
    Dent,
    /// Deu o golpe final nele.
    Slay,
}

const TALKS: [Talk; 11] = [Talk::OwnFoot, Talk::OwnGoal, Talk::Fell, Talk::Friend, Talk::Kill, Talk::Many, Talk::Swim, Talk::Ouch, Talk::Miss, Talk::Dent, Talk::Slay];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct News {
    pub talk: Talk,
    /// Quem jogou e quem sofreu (posições em `War::fighters`).
    pub who: usize,
    pub foe: usize,
    /// Qual das frases.
    pub n: u8,
    pub at: u64,
}

impl Talk {
    pub fn code(self) -> u8 {
        TALKS.iter().position(|t| *t == self).unwrap_or(0) as u8
    }

    pub fn from_code(n: u64) -> Option<Talk> {
        TALKS.get(usize::try_from(n).ok()?).copied()
    }

    /// {a} jogou, {b} sofreu.
    fn lines(self) -> &'static [&'static str] {
        match self {
            Talk::OwnFoot => &["{a} acertou o próprio pé", "{a} esqueceu de sair de perto", "{a} atirou em {a}. Acontece"],
            Talk::OwnGoal => &["{a} eliminou… {a}", "{a} foi longe demais nessa"],
            Talk::Fell => &["{a} foi nadar sem querer", "{a} não olhou onde pisava"],
            Talk::Friend => &["{a} acertou {b}, do próprio time", "Fogo amigo: {a} em {b}"],
            Talk::Kill => &["{a} tirou {b} do jogo", "{b} nem viu {a} chegando", "Fim de linha para {b}"],
            Talk::Many => &["{a} levou vários de uma vez!", "Promoção: {a} e o tiro que vale por dois"],
            Talk::Swim => &["{a} mandou {b} nadar", "{b} ganhou um banho de {a}"],
            Talk::Ouch => &["{a} acertou {b} em cheio", "Essa doeu: {a} em {b}"],
            Talk::Miss => &["{a} acertou o vento", "{a} caprichou… e errou", "Quase, {a}. Quase"],
            Talk::Dent => &["{a} acertou o chefe em cheio", "Essa o chefe sentiu. Boa, {a}!", "{a} arrancou um pedaço dele"],
            Talk::Slay => &["{a} deu o golpe final!", "Foi {a} quem derrubou o bicho"],
        }
    }

    /// Quem fala (`true`: quem jogou) e o quê.
    fn speech(self) -> (bool, &'static [&'static str]) {
        match self {
            Talk::OwnFoot => (true, &["ai! meu pé!", "foi de propósito", "ninguém viu, né?"]),
            Talk::OwnGoal | Talk::Fell => (true, &[]),
            Talk::Friend => (false, &["ei! sou do seu time!", "tá de que lado?"]),
            Talk::Kill => (true, &["menos um!", "próximo!", "nada pessoal"]),
            Talk::Many => (true, &["strike!", "leve dois, pague um"]),
            Talk::Swim => (true, &["boa natação!", "a água tá boa?"]),
            Talk::Ouch => (false, &["isso doeu…", "vai ter volta!"]),
            Talk::Miss => (true, &["foi o vento", "tava só testando", "a mira tá torta!"]),
            Talk::Dent => (true, &["toma essa!", "nem é tão grande", "dessa ele lembra"]),
            Talk::Slay => (true, &["caiu!", "quem é o próximo?"]),
        }
    }
}

fn pick(list: &[&'static str], n: u8) -> Option<&'static str> {
    list.get(n as usize % list.len().max(1)).copied()
}

impl News {
    /// A frase no alto da janela.
    pub fn feed(&self, war: &War) -> String {
        let name = |i: usize| war.fighters.get(i).map_or("", |f| f.name.as_str());
        // {b} primeiro: um nome digitado com "{b}" dentro não vira outro nome
        let line = pick(self.talk.lines(), self.n).unwrap_or("");
        let mut out = String::new();
        let mut rest = line;
        while let Some(i) = rest.find('{') {
            out.push_str(&rest[..i]);
            out.push_str(name(if rest[i..].starts_with("{a}") { self.who } else { self.foe }));
            rest = &rest[i + 3..];
        }
        out + rest
    }

    /// Quem fala e o quê. `None`: não sobrou quem falasse.
    pub fn speech(&self, war: &War) -> Option<(usize, &'static str)> {
        let (mine, list) = self.talk.speech();
        let i = if mine { self.who } else { self.foe };
        war.fighters.get(i).filter(|f| f.alive)?;
        Some((i, pick(list, self.n)?))
    }
}

/// Como estava tudo no começo da vez, para saber o que mudou.
#[derive(Clone, Default)]
pub(super) struct Tally {
    before: Vec<(i32, bool)>,
    /// Quem caiu na água.
    pub(super) wet: Vec<usize>,
    /// Usou alguma arma que machuca.
    pub(super) fired: bool,
    pub(super) told: bool,
    /// A vida do chefe.
    boss: i32,
}

impl Tally {
    /// Este já tinha saído, para a conta da vez.
    pub(super) fn spare(&mut self, i: usize) {
        if let Some(b) = self.before.get_mut(i) {
            *b = (0, false);
        }
    }

    pub(super) fn start(war: &War) -> Tally {
        Tally { before: war.fighters.iter().map(|f| (f.hp, f.alive)).collect(), boss: war.boss.as_ref().map_or(0, |b| b.hp), ..Tally::default() }
    }
}

impl War {
    /// O que de mais interessante aconteceu nesta vez.
    pub(super) fn judge(&mut self) -> Option<News> {
        let (me, team) = (self.active, self.acting().team);
        let lost = |i: usize| self.tally.before.get(i).map_or(0, |b| b.0 - self.fighters[i].hp);
        let died = |i: usize| self.tally.before.get(i).is_some_and(|b| b.1) && !self.fighters[i].alive;
        let wet = |i: usize| self.tally.wet.contains(&i);
        let (fighters, war) = (&self.fighters, &*self);
        let ids = |foes: bool| (0..fighters.len()).filter(move |&i| i != me && war.rival(team, fighters[i].team) == foes);
        let hardest = |foes: bool| ids(foes).filter(|&i| lost(i) > 0).max_by_key(|&i| lost(i));
        let dead: Vec<usize> = ids(true).filter(|&i| died(i)).collect();
        // (o que o chefe perdeu; sem ele, zero)
        let left = self.boss.as_ref().map_or(0, |b| b.hp);
        let dent = self.tally.boss - left;
        let (talk, foe) = if died(me) {
            (if wet(me) { Talk::Fell } else { Talk::OwnGoal }, me)
        } else if dent > 0 && left == 0 {
            (Talk::Slay, me)
        } else if dead.len() > 1 {
            (Talk::Many, dead[0])
        } else if let Some(&i) = dead.first() {
            (if wet(i) { Talk::Swim } else { Talk::Kill }, i)
        } else if let Some(i) = hardest(false) {
            (Talk::Friend, i)
        } else if lost(me) > 0 {
            (Talk::OwnFoot, me)
        } else {
            match hardest(true) {
                Some(i) if lost(i) >= BIG => (Talk::Ouch, i),
                None if dent >= BIG => (Talk::Dent, me),
                None if self.tally.fired && dent <= 0 => (Talk::Miss, me),
                _ => return None,
            }
        };
        let n = (self.rng.next() * 6.0) as u8;
        Some(News { talk, who: me, foe, n, at: self.now })
    }

    /// Pontos do time `me` numa partida que acabou (é o placar do mapa do dia): o estrago feito e,
    /// se ganhou, 500 mais a vida que sobrou e a pressa.
    pub fn score(&self, me: usize) -> u32 {
        let full = self.rules.team() as i32 * self.rules.hp();
        let hurt = (full - self.team_hp(1 - me)).max(0) as u32;
        let won = matches!(self.phase, super::Phase::Over { winner: Some(w), .. } if w == me);
        hurt + if won { 500 + 2 * self.team_hp(me) as u32 + 10 * 40u32.saturating_sub(self.turn) } else { 0 }
    }

    /// Alguém vivo com o corpo dentro do retângulo?
    pub(super) fn someone_in(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
        let (half, tall) = (HALF as f32 + 1.0, super::TALL as f32);
        self.fighters.iter().any(|f| f.alive && f.x + half > x0 && f.x - half < x1 && f.y > y0 && f.y - tall < y1)
    }
}
