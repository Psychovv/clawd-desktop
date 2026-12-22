//! Eventos dos agentes de IA (Claude Code, Cursor, Codex) e o estado que o Clawd mostra.
//!
//! Cada gancho grava um arquivo na caixa de entrada com uma linha JSON:
//! `{"agent":"claude","ts":1700000000,"data":{...o que o agente mandou...}}`.

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Claude,
    Cursor,
    Codex,
    Other,
}

impl Agent {
    pub fn name(self) -> &'static str {
        match self {
            Agent::Claude => "Claude",
            Agent::Cursor => "Cursor",
            Agent::Codex => "Codex",
            Agent::Other => "O agente",
        }
    }

    fn from_str(s: &str) -> Agent {
        match s {
            "claude" => Agent::Claude,
            "cursor" => Agent::Cursor,
            "codex" => Agent::Codex,
            _ => Agent::Other,
        }
    }
}

/// O tipo de trabalho, que escolhe a animação.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Think,
    Shell,
    Edit,
    Read,
    Web,
    Task,
    Todo,
    Compact,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Signal {
    SessionStart,
    Prompt,
    Tool(Work),
    NeedsYou,
    Done,
    SessionEnd,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AgentEvent {
    pub agent: Agent,
    pub session: String,
    pub signal: Signal,
}

/// Ferramenta do Claude Code → tipo de trabalho.
pub fn work_for_tool(name: &str) -> Work {
    match name {
        "Bash" | "BashOutput" | "KillShell" | "PowerShell" => Work::Shell,
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => Work::Edit,
        "Read" | "Grep" | "Glob" | "LS" => Work::Read,
        "WebFetch" | "WebSearch" => Work::Web,
        "Task" | "Agent" => Work::Task,
        "TodoWrite" => Work::Todo,
        n if n.starts_with("mcp__") => Work::Web,
        _ => Work::Think,
    }
}

/// Aviso de "esperando sua resposta" (e não um pedido de permissão).
pub fn is_idle_notice(kind: &str, message: &str) -> bool {
    kind == "idle_prompt" || message.to_lowercase().contains("waiting for your input")
}

/// Lê uma linha da caixa de entrada. `None` para o que não interessa ou não dá para entender.
pub fn parse_event(line: &str) -> Option<AgentEvent> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    let agent = Agent::from_str(v.get("agent")?.as_str()?);
    let data = v.get("data").cloned().unwrap_or(Value::Null);
    let text = |key: &str| data.get(key).and_then(Value::as_str).unwrap_or("").to_string();

    let (session, signal) = match agent {
        Agent::Claude | Agent::Other => {
            let signal = match text("hook_event_name").as_str() {
                "SessionStart" => Signal::SessionStart,
                "UserPromptSubmit" => Signal::Prompt,
                "PreToolUse" => Signal::Tool(work_for_tool(&text("tool_name"))),
                // "Esperando sua resposta" depois de terminar não é pedido de permissão:
                // ele já comemorou no Stop, então ignora.
                "Notification" if is_idle_notice(&text("notification_type"), &text("message")) => return None,
                "Notification" => Signal::NeedsYou,
                "Stop" => Signal::Done,
                "PreCompact" => Signal::Tool(Work::Compact),
                "SessionEnd" => Signal::SessionEnd,
                _ => return None,
            };
            (text("session_id"), signal)
        }
        Agent::Cursor => {
            let signal = match text("hook_event_name").as_str() {
                "beforeSubmitPrompt" => Signal::Prompt,
                "afterFileEdit" => Signal::Tool(Work::Edit),
                "afterShellExecution" | "beforeShellExecution" => Signal::Tool(Work::Shell),
                "beforeReadFile" => Signal::Tool(Work::Read),
                "stop" => Signal::Done,
                _ => return None,
            };
            (text("conversation_id"), signal)
        }
        Agent::Codex => {
            let signal = match text("type").as_str() {
                "agent-turn-complete" => Signal::Done,
                _ => return None,
            };
            ("codex".to_string(), signal)
        }
    };
    Some(AgentEvent { agent, session, signal })
}

/// O que o Clawd deve mostrar agora, olhando para todas as sessões.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Idle,
    Working { agent: Agent, work: Work },
    NeedsYou { agent: Agent },
}

/// Reação imediata a um evento (fala, comemoração).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    Hello(Agent),
    Working(Agent, Work),
    NeedsYou(Agent),
    Done(Agent),
    Bye(Agent),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Working(Work),
    NeedsYou,
}

struct Session {
    id: String,
    agent: Agent,
    status: Status,
    last_ms: u64,
}

/// Trabalhando sem nenhum evento por esse tempo: a sessão provavelmente morreu (fechou o terminal).
pub const WORKING_STALE_MS: u64 = 5 * 60_000;
/// Esperando você por esse tempo: ele desiste de chamar.
pub const NEEDS_YOU_STALE_MS: u64 = 15 * 60_000;

#[derive(Default)]
pub struct Board {
    sessions: Vec<Session>,
}

impl Board {
    pub fn apply(&mut self, ev: &AgentEvent, now_ms: u64) -> Option<Reaction> {
        let key = format!("{:?}:{}", ev.agent, ev.session);
        let index = self.sessions.iter().position(|s| s.id == key);
        let set = |board: &mut Board, status: Status| match index {
            Some(i) => {
                board.sessions[i].status = status;
                board.sessions[i].last_ms = now_ms;
            }
            None => board.sessions.push(Session { id: key.clone(), agent: ev.agent, status, last_ms: now_ms }),
        };
        let remove = |board: &mut Board| {
            if let Some(i) = index {
                board.sessions.remove(i);
            }
        };
        match &ev.signal {
            Signal::SessionStart => Some(Reaction::Hello(ev.agent)),
            Signal::Prompt => {
                set(self, Status::Working(Work::Think));
                Some(Reaction::Working(ev.agent, Work::Think))
            }
            Signal::Tool(work) => {
                let changed = index.map_or(true, |i| self.sessions[i].status != Status::Working(*work));
                set(self, Status::Working(*work));
                changed.then_some(Reaction::Working(ev.agent, *work))
            }
            Signal::NeedsYou => {
                set(self, Status::NeedsYou);
                Some(Reaction::NeedsYou(ev.agent))
            }
            Signal::Done => {
                remove(self);
                Some(Reaction::Done(ev.agent))
            }
            Signal::SessionEnd => {
                remove(self);
                Some(Reaction::Bye(ev.agent))
            }
        }
    }

    /// Esquece sessões abandonadas.
    pub fn expire(&mut self, now_ms: u64) {
        self.sessions.retain(|s| {
            let limit = match s.status {
                Status::Working(_) => WORKING_STALE_MS,
                Status::NeedsYou => NEEDS_YOU_STALE_MS,
            };
            now_ms.saturating_sub(s.last_ms) < limit
        });
    }

    /// Esperar você tem prioridade; depois, o trabalho mais recente.
    pub fn mood(&self) -> Mood {
        if let Some(s) = self.sessions.iter().filter(|s| s.status == Status::NeedsYou).max_by_key(|s| s.last_ms) {
            return Mood::NeedsYou { agent: s.agent };
        }
        match self.sessions.iter().max_by_key(|s| s.last_ms) {
            Some(Session { agent, status: Status::Working(work), .. }) => Mood::Working { agent: *agent, work: *work },
            _ => Mood::Idle,
        }
    }
}

/// Fala curta para cada tipo de trabalho.
pub fn work_line(work: Work) -> &'static str {
    match work {
        Work::Think => "pensando…",
        Work::Shell => "$ rodando comando…",
        Work::Edit => "escrevendo código…",
        Work::Read => "lendo o código…",
        Work::Web => "pesquisando…",
        Work::Task => "chamando ajudantes!",
        Work::Todo => "organizando as tarefas",
        Work::Compact => "resumindo a conversa…",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(agent: &str, data: &str) -> String {
        format!(r#"{{"agent":"{agent}","ts":1,"data":{data}}}"#)
    }

    #[test]
    fn parses_claude_code_hooks() {
        let ev = parse_event(&line("claude", r#"{"hook_event_name":"PreToolUse","session_id":"s1","tool_name":"Bash"}"#)).unwrap();
        assert_eq!(ev, AgentEvent { agent: Agent::Claude, session: "s1".into(), signal: Signal::Tool(Work::Shell) });
        let ev = parse_event(&line("claude", r#"{"hook_event_name":"Notification","session_id":"s1","message":"x"}"#)).unwrap();
        assert_eq!(ev.signal, Signal::NeedsYou);
        assert_eq!(parse_event(&line("claude", r#"{"hook_event_name":"PostToolUse"}"#)), None);
    }

    #[test]
    fn ignores_the_idle_notice_after_a_turn() {
        let idle = r#"{"hook_event_name":"Notification","session_id":"s1","message":"Claude is waiting for your input","notification_type":"idle_prompt"}"#;
        assert_eq!(parse_event(&line("claude", idle)), None);
        let old = r#"{"hook_event_name":"Notification","session_id":"s1","message":"Claude is waiting for your input"}"#;
        assert_eq!(parse_event(&line("claude", old)), None);
        let perm = r#"{"hook_event_name":"Notification","session_id":"s1","message":"Claude needs your permission to use Bash","notification_type":"permission_prompt"}"#;
        assert_eq!(parse_event(&line("claude", perm)).unwrap().signal, Signal::NeedsYou);
    }

    #[test]
    fn parses_cursor_and_codex() {
        let ev = parse_event(&line("cursor", r#"{"hook_event_name":"afterFileEdit","conversation_id":"c"}"#)).unwrap();
        assert_eq!(ev.signal, Signal::Tool(Work::Edit));
        let ev = parse_event(&line("codex", r#"{"type":"agent-turn-complete","turn-id":"1"}"#)).unwrap();
        assert_eq!(ev.signal, Signal::Done);
    }

    #[test]
    fn ignores_garbage() {
        assert_eq!(parse_event("not json"), None);
        assert_eq!(parse_event(r#"{"agent":"claude","data":null}"#), None);
    }

    #[test]
    fn maps_tools() {
        assert_eq!(work_for_tool("Grep"), Work::Read);
        assert_eq!(work_for_tool("WebSearch"), Work::Web);
        assert_eq!(work_for_tool("mcp__github__x"), Work::Web);
        assert_eq!(work_for_tool("Whatever"), Work::Think);
    }

    fn ev(session: &str, signal: Signal) -> AgentEvent {
        AgentEvent { agent: Agent::Claude, session: session.into(), signal }
    }

    #[test]
    fn board_follows_a_session() {
        let mut b = Board::default();
        assert_eq!(b.mood(), Mood::Idle);
        assert_eq!(b.apply(&ev("a", Signal::Prompt), 0), Some(Reaction::Working(Agent::Claude, Work::Think)));
        assert_eq!(b.apply(&ev("a", Signal::Tool(Work::Read)), 1), Some(Reaction::Working(Agent::Claude, Work::Read)));
        // mesma ferramenta de novo: sem nova reação
        assert_eq!(b.apply(&ev("a", Signal::Tool(Work::Read)), 2), None);
        assert_eq!(b.mood(), Mood::Working { agent: Agent::Claude, work: Work::Read });
        b.apply(&ev("a", Signal::NeedsYou), 3);
        assert_eq!(b.mood(), Mood::NeedsYou { agent: Agent::Claude });
        assert_eq!(b.apply(&ev("a", Signal::Done), 4), Some(Reaction::Done(Agent::Claude)));
        assert_eq!(b.mood(), Mood::Idle);
    }

    #[test]
    fn needs_you_wins_over_work_and_stale_sessions_expire() {
        let mut b = Board::default();
        b.apply(&ev("a", Signal::NeedsYou), 0);
        b.apply(&ev("b", Signal::Tool(Work::Edit)), 10);
        assert_eq!(b.mood(), Mood::NeedsYou { agent: Agent::Claude });
        b.expire(NEEDS_YOU_STALE_MS + 1);
        assert_eq!(b.mood(), Mood::Idle);
    }
}
