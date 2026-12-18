//! Memória dos colegas: quem faz carinho, quem arremessa ele longe, quem sumiu há dias e quem
//! voltou. Fica salva no config (JSON) e vira falas.

use serde_json::{json, Value};

/// Um colega de quem ele lembra.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Friend {
    pub name: String,
    pub pets: u32,
    pub throws: u32,
    pub whips: u32,
    pub visits: u32,
    /// Brincadeiras que os Clawds fizeram juntos (amizade).
    pub games: u32,
    /// Última vez que viu online (segundos Unix).
    pub seen: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory {
    pub friends: Vec<Friend>,
    /// Último dia (segundos Unix / 86400) em que falou de saudade.
    missed_day: u64,
}

const DAY: u64 = 86_400;
/// Sumido há tanto tempo: dá saudade.
const MISS_AFTER: u64 = 3 * DAY;
/// Lembra de no máximo tantos colegas.
const MAX_FRIENDS: usize = 40;

impl Memory {
    pub fn load(v: &Value) -> Memory {
        let friends = v["friends"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|f| {
                        let name = f["name"].as_str()?.trim().to_string();
                        (!name.is_empty()).then(|| {
                            let n = |k: &str| f[k].as_u64().unwrap_or(0).min(1_000_000) as u32;
                            Friend { name, pets: n("pets"), throws: n("throws"), whips: n("whips"), visits: n("visits"), games: n("games"), seen: f["seen"].as_u64().unwrap_or(0) }
                        })
                    })
                    .take(MAX_FRIENDS)
                    .collect()
            })
            .unwrap_or_default();
        Memory { friends, missed_day: v["missed_day"].as_u64().unwrap_or(0) }
    }

    pub fn to_json(&self) -> Value {
        let friends: Vec<Value> = self
            .friends
            .iter()
            .map(|f| json!({ "name": f.name, "pets": f.pets, "throws": f.throws, "whips": f.whips, "visits": f.visits, "games": f.games, "seen": f.seen }))
            .collect();
        json!({ "friends": friends, "missed_day": self.missed_day })
    }

    fn friend(&mut self, name: &str) -> &mut Friend {
        if let Some(i) = self.friends.iter().position(|f| f.name == name) {
            return &mut self.friends[i];
        }
        if self.friends.len() >= MAX_FRIENDS {
            // esquece quem não vê faz mais tempo
            if let Some(i) = (0..self.friends.len()).min_by_key(|&i| self.friends[i].seen) {
                self.friends.remove(i);
            }
        }
        self.friends.push(Friend { name: name.to_string(), ..Default::default() });
        self.friends.last_mut().unwrap()
    }

    /// Voltou de uma visita: guarda o que fizeram com ele e, às vezes, comenta.
    pub fn trip(&mut self, name: &str, pets: u32, throws: u32, whips: u32) -> Option<String> {
        let f = self.friend(name);
        f.visits += 1;
        f.pets += pets;
        f.throws += throws;
        f.whips += whips;
        let first = first_name(name);
        if throws > 0 && f.throws >= 5 && f.throws > f.pets {
            return Some(format!("{first} sempre me arremessa! 😤"));
        }
        if pets > 0 && f.pets >= 10 && f.pets >= f.throws * 2 {
            return Some(format!("{first} faz o melhor carinho 💛"));
        }
        if whips > 0 && f.whips >= 5 {
            return Some(format!("{first} vive me dando chicotada! 😵"));
        }
        if f.visits == 10 {
            return Some(format!("já visitei {first} 10 vezes! 🏠"));
        }
        None
    }

    /// Viu o colega online. Sumido há dias: comemora a volta.
    pub fn seen(&mut self, name: &str, now: u64) -> Option<String> {
        let f = self.friend(name);
        let before = f.seen;
        f.seen = now;
        if before > 0 && now.saturating_sub(before) >= MISS_AFTER {
            let days = now.saturating_sub(before) / DAY;
            return Some(format!("{} voltou! que saudade! {} dias! 🥹", first_name(name), days));
        }
        None
    }

    /// Uma vez por dia: sente falta de alguém que sumiu (e não está online agora).
    pub fn miss(&mut self, online: &[&str], now: u64) -> Option<String> {
        let today = now / DAY;
        if today == self.missed_day {
            return None;
        }
        let gone = self
            .friends
            .iter()
            .filter(|f| f.seen > 0 && f.visits + f.pets + f.throws > 0 && !online.contains(&f.name.as_str()) && now.saturating_sub(f.seen) >= MISS_AFTER && now.saturating_sub(f.seen) < 60 * DAY)
            .max_by_key(|f| f.visits + f.pets)?;
        self.missed_day = today;
        Some(format!("cadê {}? faz {} dias… 🥺", first_name(&gone.name), now.saturating_sub(gone.seen) / DAY))
    }

    /// Melhor amigo (quem mais faz carinho, recebe visita e brinca junto).
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn best_friend(&self) -> Option<&Friend> {
        self.friends.iter().filter(|f| f.visits + f.pets + f.games > 2).max_by_key(|f| f.pets * 2 + f.visits + f.games * 2)
    }

    /// Brincaram juntos: a amizade sobe (e às vezes ele comenta).
    pub fn played(&mut self, name: &str) -> Option<String> {
        let f = self.friend(name);
        f.games += 1;
        let first = first_name(name);
        match f.games {
            5 => Some(format!("eu e o Clawd do {first} somos amigos! 🤝")),
            15 => Some(format!("o Clawd do {first} é meu melhor amigo! 💛")),
            50 => Some(format!("50 brincadeiras com o Clawd do {first}! 🏆")),
            _ => None,
        }
    }

    /// Quanto já brincaram juntos.
    pub fn friendship(&self, name: &str) -> u32 {
        self.friends.iter().find(|f| f.name == name).map_or(0, |f| f.games)
    }
}

fn first_name(name: &str) -> String {
    let first = name.split_whitespace().next().unwrap_or(name);
    first.chars().take(16).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_who_throws_and_who_pets() {
        let mut m = Memory::default();
        assert_eq!(m.trip("Ana Souza", 0, 2, 0), None);
        assert_eq!(m.trip("Ana Souza", 0, 3, 0).as_deref(), Some("Ana sempre me arremessa! 😤"));
        m.trip("Bruno", 6, 0, 0);
        assert!(m.trip("Bruno", 5, 0, 0).unwrap().contains("carinho"));
        assert_eq!(m.best_friend().unwrap().name, "Bruno");
    }

    #[test]
    fn misses_friends_who_vanished_and_celebrates_their_return() {
        let mut m = Memory::default();
        let day0 = 100 * DAY;
        m.seen("Carla", day0);
        m.trip("Carla", 2, 0, 0);
        assert_eq!(m.miss(&[], day0 + DAY), None, "um dia só não dá saudade");
        let later = day0 + 5 * DAY;
        assert!(m.miss(&[], later).unwrap().contains("Carla"));
        assert_eq!(m.miss(&[], later + 60), None, "uma vez por dia");
        assert!(m.seen("Carla", later).unwrap().contains("5 dias"));
        assert_eq!(m.seen("Carla", later + 60), None);
    }

    #[test]
    fn survives_the_config_round_trip() {
        let mut m = Memory::default();
        m.seen("Ana", 1000);
        m.trip("Ana", 1, 2, 3);
        let back = Memory::load(&m.to_json());
        assert_eq!(back, m);
        assert_eq!(Memory::load(&Value::Null), Memory::default());
    }
}
