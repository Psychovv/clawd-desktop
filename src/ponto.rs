//! Lembrete de bater o ponto e dar play/pause no card: chegada, almoço, volta do almoço e saída.
//! Só em dia de semana, "por volta" dos horários (cada dia sorteia uns minutinhos para lá ou
//! para cá). Se o PC estava desligado ou bloqueado na hora, avisa quando voltar, até uma hora
//! depois. Insiste mais duas vezes, até você clicar nele ou no balão.
//! Tudo puro: a hora local entra de fora, para os testes.

use crate::rng::Rng;

/// Hora local que importa aqui.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Local {
    /// Um número por dia (ex.: 20261215): troca de dia, sorteia de novo.
    pub day: u32,
    /// 0 = domingo … 6 = sábado.
    pub weekday: u8,
    /// Minutos desde a meia-noite.
    pub minute: u16,
}

struct Mark {
    /// Horário (minutos desde a meia-noite).
    at: u16,
    /// Até quantos minutos antes e depois ele pode variar (o almoço não passa do meio-dia).
    early: u16,
    late: u16,
    text: &'static str,
}

const MARKS: [Mark; 4] = [
    Mark { at: 8 * 60 + 5, early: 3, late: 3, text: "bom dia! bate o ponto e dá play no card" },
    Mark { at: 11 * 60 + 55, early: 3, late: 2, text: "hora do almoço! bate o ponto e dá pause no card" },
    Mark { at: 13 * 60 + 5, early: 3, late: 3, text: "voltou do almoço? bate o ponto e dá play no card" },
    Mark { at: 17 * 60, early: 3, late: 3, text: "hora de ir embora! bate o ponto e dá pause no card" },
];

/// Até quanto tempo depois do horário ainda vale avisar (PC estava desligado, por exemplo).
const WINDOW_MIN: u16 = 60;
/// Insiste mais estas vezes, de tanto em tanto tempo, se você não clicar.
const NAGS: u8 = 2;
const NAG_EVERY_MS: u64 = 4 * 60_000;
const NAG_TEXTS: [&str; 2] = ["e aí, já bateu o ponto? e o card?", "não esquece do ponto e do card, hein!"];

pub struct Ponto {
    day: u32,
    /// Horário de hoje de cada aviso (já com o sorteio).
    when: [u16; 4],
    done: [bool; 4],
    /// Aviso esperando o clique: qual, quando insistir de novo e quantas vezes ainda.
    nag: Option<(usize, u64, u8)>,
}

impl Default for Ponto {
    fn default() -> Self {
        Ponto { day: 0, when: [0; 4], done: [false; 4], nag: None }
    }
}

impl Ponto {
    /// Chamado de vez em quando (a cada segundo basta). Devolve o que ele deve falar agora.
    pub fn tick(&mut self, local: Local, now: u64) -> Option<&'static str> {
        if local.day != self.day {
            self.new_day(local.day);
        }
        if !(1..=5).contains(&local.weekday) {
            self.nag = None;
            return None;
        }
        // o horário mais recente que já passou (e ainda está na janela) ganha dos anteriores
        let mut due = None;
        for (i, &at) in self.when.iter().enumerate() {
            if self.done[i] || local.minute < at {
                continue;
            }
            self.done[i] = true;
            if local.minute < at + WINDOW_MIN {
                due = Some(i);
            }
        }
        if let Some(i) = due {
            self.nag = Some((i, now + NAG_EVERY_MS, NAGS));
            return Some(MARKS[i].text);
        }
        if let Some((i, at, left)) = self.nag {
            if now >= at {
                self.nag = (left > 1).then(|| (i, now + NAG_EVERY_MS, left - 1));
                return Some(NAG_TEXTS[(NAGS - left) as usize % NAG_TEXTS.len()]);
            }
        }
        None
    }

    /// Clicou nele ou no balão: entendido, para de insistir. `true` se tinha aviso esperando.
    pub fn ack(&mut self) -> bool {
        self.nag.take().is_some()
    }

    /// Tem aviso do ponto esperando o clique (os outros lembretes esperam).
    pub fn nagging(&self) -> bool {
        self.nag.is_some()
    }

    fn new_day(&mut self, day: u32) {
        self.day = day;
        self.done = [false; 4];
        self.nag = None;
        let mut rng = Rng::new(day as u64);
        for (i, m) in MARKS.iter().enumerate() {
            let span = (m.early + m.late + 1) as f32;
            let k = ((rng.next() * span) as u16).min(m.early + m.late);
            self.when[i] = m.at - m.early + k;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TUE: u8 = 2;

    fn at(h: u16, m: u16) -> Local {
        Local { day: 20261215, weekday: TUE, minute: h * 60 + m }
    }

    /// Roda o dia minuto a minuto e devolve (minuto, texto) do que ele falou.
    fn run_day(p: &mut Ponto, weekday: u8, from: u16, to: u16, click: bool) -> Vec<(u16, &'static str)> {
        let mut said = Vec::new();
        for minute in from..to {
            let now = minute as u64 * 60_000;
            if let Some(t) = p.tick(Local { day: 20261215, weekday, minute }, now) {
                said.push((minute, t));
                if click {
                    p.ack();
                }
            }
        }
        said
    }

    #[test]
    fn four_reminders_around_the_times_on_a_weekday() {
        let mut p = Ponto::default();
        let said = run_day(&mut p, TUE, 7 * 60, 18 * 60, true);
        assert_eq!(said.len(), 4, "{said:?}");
        for ((minute, text), mark) in said.iter().zip(&MARKS) {
            assert_eq!(*text, mark.text);
            assert!(*minute >= mark.at - mark.early && *minute <= mark.at + mark.late, "{minute} perto de {}", mark.at);
        }
        // almoço nunca depois do meio-dia
        assert!(said[1].0 < 12 * 60);
    }

    #[test]
    fn nothing_on_weekends() {
        let mut p = Ponto::default();
        assert!(run_day(&mut p, 0, 0, 24 * 60, true).is_empty());
        let mut p = Ponto::default();
        assert!(run_day(&mut p, 6, 0, 24 * 60, true).is_empty());
    }

    #[test]
    fn insists_twice_until_clicked() {
        let mut p = Ponto::default();
        let said = run_day(&mut p, TUE, 7 * 60, 9 * 60, false);
        assert_eq!(said.len(), 3, "{said:?}");
        assert_eq!(said[1].0 - said[0].0, 4);
        assert!(!p.nagging());

        let mut p = Ponto::default();
        p.tick(at(8, 10), 0).unwrap();
        assert!(p.ack());
        assert_eq!(p.tick(at(8, 20), 10 * 60_000), None);
    }

    #[test]
    fn late_start_warns_once_and_skips_old_ones() {
        // ligou o PC às 8h40: ainda avisa da chegada
        let mut p = Ponto::default();
        assert_eq!(p.tick(at(8, 40), 0), Some(MARKS[0].text));
        // ligou às 13h20 (depois de tudo de manhã): só o da volta do almoço
        let mut p = Ponto::default();
        assert_eq!(p.tick(at(13, 20), 0), Some(MARKS[2].text));
        assert_eq!(p.tick(at(13, 21), 60_000), None);
        // ligou às 10h: nada até o almoço
        let mut p = Ponto::default();
        assert_eq!(p.tick(at(10, 0), 0), None);
    }

    #[test]
    fn next_day_starts_over() {
        let mut p = Ponto::default();
        run_day(&mut p, TUE, 7 * 60, 18 * 60, true);
        let next = Local { day: 20261216, weekday: 3, minute: 8 * 60 + 30 };
        assert_eq!(p.tick(next, 0), Some(MARKS[0].text));
    }
}
