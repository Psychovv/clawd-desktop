//! Reuniões do Teams: avisa uns minutos antes e na hora. As reuniões vêm do próprio app do
//! Teams no PC (`teams`). Tudo puro: a hora entra de fora.

/// Avisa estes minutos antes.
pub const LEAD_MIN: i64 = 5;

#[derive(Clone, Debug, PartialEq)]
pub struct Meeting {
    /// Segundos Unix (UTC).
    pub start: i64,
    pub end: i64,
    pub title: String,
    /// Link para entrar na reunião do Teams.
    pub join: Option<String>,
}

/// Dias desde 1970-01-01 (calendário gregoriano).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/* ---------- Avisos ---------- */

/// O que falar das reuniões agora.
#[derive(Default)]
pub struct Agenda {
    pub list: Vec<Meeting>,
    /// (início, título, 0 = "daqui a pouco" / 1 = "começou") já avisados.
    said: Vec<(i64, String, u8)>,
}

pub struct Say {
    pub text: String,
    pub join: Option<String>,
}

impl Agenda {
    /// `now` em segundos Unix. Fala no máximo uma coisa por vez.
    pub fn tick(&mut self, now: i64) -> Option<Say> {
        self.said.retain(|(start, _, _)| *start > now - 86_400);
        for m in &self.list {
            let until = m.start - now;
            let stage = if until > 0 && until <= LEAD_MIN * 60 {
                0
            } else if until <= 0 && until > -120 {
                1
            } else {
                continue;
            };
            if self.said.iter().any(|(s, t, st)| *s == m.start && *t == m.title && *st >= stage) {
                continue;
            }
            // começou e o "daqui a pouco" nem saiu (PC desligado): só o "começou"
            self.said.push((m.start, m.title.clone(), stage));
            let title = short(&m.title);
            let mins = (until + 59) / 60;
            let text = match stage {
                0 if m.join.is_some() => format!("reunião em {mins} min: {title} (clica no balão para entrar)"),
                0 => format!("reunião em {mins} min: {title}"),
                _ if m.join.is_some() => format!("começou: {title}! clica no balão para entrar"),
                _ => format!("começou a reunião: {title}!"),
            };
            return Some(Say { text, join: m.join.clone() });
        }
        None
    }

    /// Próximas reuniões de hoje (para o menu).
    pub fn upcoming(&self, now: i64, n: usize) -> impl Iterator<Item = &Meeting> {
        self.list.iter().filter(move |m| m.end > now).take(n)
    }
}

fn short(t: &str) -> String {
    let t: String = t.chars().take(48).collect();
    if t.chars().count() == 48 {
        format!("{}…", t.trim_end())
    } else {
        t
    }
}

/// "14:30" na hora local.
pub fn clock(utc: i64, local: i64) -> String {
    let s = (utc + local).rem_euclid(86_400);
    format!("{:02}:{:02}", s / 3600, (s % 3600) / 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warns_before_and_at_start_once() {
        let mut a = Agenda { list: vec![Meeting { start: 10_000, end: 11_800, title: "Daily".into(), join: Some("https://teams.microsoft.com/l/meetup-join/x".into()) }], ..Default::default() };
        assert!(a.tick(10_000 - 6 * 60).is_none());
        let s = a.tick(10_000 - 5 * 60).unwrap();
        assert!(s.text.starts_with("reunião em 5 min: Daily"), "{}", s.text);
        assert!(s.join.is_some());
        assert!(a.tick(10_000 - 60).is_none());
        assert!(a.tick(10_000).unwrap().text.starts_with("começou"));
        assert!(a.tick(10_030).is_none());
        // PC ligado depois que começou (mais de 2 min): nada
        let mut b = Agenda { list: a.list.clone(), ..Default::default() };
        assert!(b.tick(10_000 + 300).is_none());
    }

    #[test]
    fn clock_and_days() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2026, 12, 15), 20_802);
        assert_eq!(clock(days_from_civil(2026, 12, 15) * 86_400 + 12 * 3600 + 30 * 60, -3 * 3600), "09:30");
    }
}
