//! Lembrete de beber água e de levantar para alongar, mais ou menos de hora em hora no horário de
//! trabalho (dias de semana, 9h às 16h, sem o almoço). Cada dia sorteia uns minutos para lá ou
//! para cá. Se você está longe do PC na hora, espera você voltar (até meia hora depois); passou
//! disso, pula. Fala uma vez só, sem insistir. Tudo puro: hora local e inatividade entram de fora.

use crate::behavior::Action;
use crate::ponto::Local;
use crate::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Water,
    Stretch,
}

/// Horários (hora cheia + 5 min, uma hora depois de cada chegada) e o que lembrar em cada um.
const SLOTS: [(u16, Kind); 6] = [
    (9 * 60 + 5, Kind::Water),
    (10 * 60 + 5, Kind::Stretch),
    (11 * 60 + 5, Kind::Water),
    (14 * 60 + 5, Kind::Water),
    (15 * 60 + 5, Kind::Stretch),
    (16 * 60 + 5, Kind::Water),
];
/// Varia até tantos minutos para cada lado.
const JITTER_MIN: u16 = 10;
const WINDOW_MIN: u16 = 30;
/// Mais que isso sem mexer no mouse/teclado: você não está no PC.
pub const AWAY_MS: u64 = 5 * 60_000;

const WATER: [&str; 4] = ["bora beber uma água?", "hidratação! um gole de água aí", "já bebeu água hoje?", "água! seu cérebro agradece"];
const STRETCH: [&str; 4] =
    ["levanta e alonga um pouquinho!", "estica as costas e o pescoço aí", "dá uma voltinha rápida, faz bem!", "pausa pra alongar: braços pra cima!"];

#[derive(Default)]
pub struct Saude {
    day: u32,
    when: [u16; 6],
    done: [bool; 6],
    said: u32,
}

impl Saude {
    /// Chamado de vez em quando. `away`: você está longe do PC. Devolve a fala e a animação.
    pub fn tick(&mut self, local: Local, away: bool) -> Option<(&'static str, Action)> {
        if local.day != self.day {
            self.new_day(local.day);
        }
        if !(1..=5).contains(&local.weekday) {
            return None;
        }
        let mut due = None;
        for (i, &at) in self.when.iter().enumerate() {
            if self.done[i] || local.minute < at {
                continue;
            }
            if local.minute >= at + WINDOW_MIN {
                self.done[i] = true;
            } else if !away {
                self.done[i] = true;
                due = Some(SLOTS[i].1);
            }
        }
        let kind = due?;
        self.said += 1;
        let n = (self.said as usize + self.day as usize) % 4;
        Some(match kind {
            Kind::Water => (WATER[n], Action::Coffee),
            Kind::Stretch => (STRETCH[n], Action::Yawn),
        })
    }

    fn new_day(&mut self, day: u32) {
        self.day = day;
        self.done = [false; 6];
        // semente diferente da do ponto
        let mut rng = Rng::new(day as u64 ^ 0x5a5a_1234);
        for (i, (at, _)) in SLOTS.iter().enumerate() {
            let k = ((rng.next() * (2 * JITTER_MIN + 1) as f32) as u16).min(2 * JITTER_MIN);
            self.when[i] = at - JITTER_MIN + k;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &mut Saude, weekday: u8, away: impl Fn(u16) -> bool) -> Vec<(u16, Action)> {
        let mut out = Vec::new();
        for minute in 0..24 * 60 {
            if let Some((_, action)) = s.tick(Local { day: 20261215, weekday, minute }, away(minute)) {
                out.push((minute, action));
            }
        }
        out
    }

    #[test]
    fn six_reminders_in_work_hours_not_at_lunch() {
        let said = day(&mut Saude::default(), 2, |_| false);
        assert_eq!(said.len(), 6, "{said:?}");
        for ((minute, action), (at, kind)) in said.iter().zip(SLOTS) {
            assert!(minute.abs_diff(at) <= JITTER_MIN);
            assert_eq!(*action, if kind == Kind::Water { Action::Coffee } else { Action::Yawn });
            // longe dos avisos do ponto (8h05, 11h55, 13h05, 17h) e fora do almoço
            assert!(!(11 * 60 + 55..13 * 60 + 5).contains(minute));
        }
    }

    #[test]
    fn waits_while_away_then_gives_up() {
        // longe do PC até 9h20: avisa quando volta (se ainda na janela)
        let said = day(&mut Saude::default(), 2, |m| m < 9 * 60 + 20);
        assert_eq!(said[0].0, 9 * 60 + 20);
        // longe a manhã toda: pula as da manhã, nada acumulado
        let said = day(&mut Saude::default(), 2, |m| m < 13 * 60);
        assert_eq!(said.len(), 3);
        assert!(said[0].0 >= 14 * 60 - JITTER_MIN);
    }

    #[test]
    fn quiet_on_weekends() {
        assert!(day(&mut Saude::default(), 0, |_| false).is_empty());
        assert!(day(&mut Saude::default(), 6, |_| false).is_empty());
    }
}
