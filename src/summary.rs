//! Resumo do dia do agente: quanto tempo o Claude Code (ou outro agente) trabalhou, quantas
//! tarefas terminou e quantas vezes pediu permissão. Puro: o app manda os eventos e a hora.

use crate::agents::Signal;

/// Um intervalo de trabalho sem notícia por mais que isso não conta inteiro.
const GAP_MS: u64 = 10 * 60_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Day {
    /// AAAAMMDD.
    pub day: u32,
    pub busy_ms: u64,
    pub prompts: u32,
    pub asks: u32,
    pub done: u32,
    /// Trabalhando desde (relógio do app), e o último sinal.
    since: Option<u64>,
    last: u64,
    /// Já falou o resumo hoje.
    pub told: bool,
}

impl Day {
    /// Um evento de agente agora (`day`: hoje).
    pub fn event(&mut self, signal: &Signal, day: u32, now: u64) {
        if day != self.day {
            *self = Day { day, ..Default::default() };
        }
        self.close(now);
        match signal {
            Signal::Prompt => {
                self.prompts += 1;
                self.since = Some(now);
            }
            Signal::Tool(_) => self.since = Some(now),
            Signal::NeedsYou => self.asks += 1,
            Signal::Done => self.done += 1,
            Signal::SessionStart | Signal::SessionEnd => {}
        }
        self.last = now;
    }

    /// Fecha o trecho de trabalho até agora (trabalhando, continua contando a partir daqui).
    fn close(&mut self, now: u64) {
        if let Some(since) = self.since {
            self.busy_ms += now.saturating_sub(since).min(GAP_MS);
            self.since = None;
        }
    }

    /// Uma frase com o dia. `None` se o agente nem trabalhou.
    pub fn line(&self) -> Option<String> {
        if self.prompts == 0 && self.done == 0 {
            return None;
        }
        let mins = self.busy_ms / 60_000;
        let time = if mins >= 60 { format!("{}h{:02}", mins / 60, mins % 60) } else { format!("{mins} min") };
        let tasks = match self.done {
            0 => "nenhuma tarefa terminada".to_string(),
            1 => "1 tarefa".to_string(),
            n => format!("{n} tarefas"),
        };
        let asks = match self.asks {
            0 => "não pediu permissão nenhuma vez".to_string(),
            1 => "pediu permissão 1 vez".to_string(),
            n => format!("pediu permissão {n} vezes"),
        };
        Some(format!("resumo do dia: o agente trabalhou {time}, {tasks}, {asks} 📊"))
    }

    pub fn save(&self) -> String {
        format!("{},{},{},{},{},{}", self.day, self.busy_ms, self.prompts, self.asks, self.done, self.told as u8)
    }

    pub fn load(s: &str) -> Day {
        let n: Vec<u64> = s.split(',').map(|x| x.trim().parse().unwrap_or(0)).collect();
        let g = |i: usize| n.get(i).copied().unwrap_or(0);
        Day { day: g(0) as u32, busy_ms: g(1), prompts: g(2) as u32, asks: g(3) as u32, done: g(4) as u32, told: g(5) != 0, ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::Work;

    #[test]
    fn counts_work_tasks_and_permission_asks() {
        let mut d = Day::default();
        let day = 20261218;
        d.event(&Signal::Prompt, day, 0);
        d.event(&Signal::Tool(Work::Edit), day, 30 * 60_000);
        d.event(&Signal::NeedsYou, day, 40 * 60_000);
        d.event(&Signal::Prompt, day, 50 * 60_000);
        d.event(&Signal::Done, day, 80 * 60_000);
        assert_eq!((d.prompts, d.asks, d.done), (2, 1, 1));
        // 0→30 conta só 10 min (sem notícia), 30→40 conta 10, 50→80 conta 10 (o limite)
        assert_eq!(d.busy_ms, 30 * 60_000);
        let line = d.line().unwrap();
        assert!(line.contains("30 min") && line.contains("1 tarefa") && line.contains("1 vez"), "{line}");
        assert_eq!(Day::load(&d.save()).done, 1);
        // dia novo zera
        d.event(&Signal::Prompt, day + 1, 90 * 60_000);
        assert_eq!((d.prompts, d.done), (1, 0));
    }
}
