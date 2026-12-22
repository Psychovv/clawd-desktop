//! Caixa de entrada dos eventos: cada gancho grava um arquivo `.json` (via `.tmp` + renomear,
//! para o app nunca ler pela metade) e o app lê e apaga. Funciona igual no Windows e no WSL
//! (que escreve em /mnt/c/...), sem rede nem firewall no caminho.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value};

/// Eventos mais velhos que isso (o app estava fechado) são descartados sem reação.
pub const MAX_AGE_SECS: u64 = 120;

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Os únicos campos do agente que vão para o disco. Prompt, comandos e código ficam de fora.
const FIELDS: [&str; 6] = ["hook_event_name", "session_id", "conversation_id", "tool_name", "type", "notification_type"];
const MAX_FIELD: usize = 200;

/// Só o que o app usa do JSON do agente. `None` se não é um objeto JSON.
fn slim(data: &str) -> Option<Value> {
    let v: Value = serde_json::from_str(data).ok()?;
    let v = v.as_object()?;
    let text = |k: &str| v.get(k).and_then(Value::as_str);
    let mut out = Map::new();
    for k in FIELDS {
        if let Some(s) = text(k) {
            out.insert(k.into(), s.chars().take(MAX_FIELD).collect::<String>().into());
        }
    }
    // a mensagem não vai, mas ela pode ser o único sinal de que o aviso é só "esperando você"
    if crate::agents::is_idle_notice("", text("message").unwrap_or("")) {
        out.insert("notification_type".into(), "idle_prompt".into());
    }
    Some(Value::Object(out))
}

/// Monta a linha do evento. `data` é o JSON que o agente mandou; se não for um objeto, vira `null`.
pub fn event_line(agent: &str, data: &str, ts: u64) -> String {
    let data = slim(data).unwrap_or(Value::Null);
    let agent: String = agent.chars().filter(|c| c.is_ascii_alphanumeric()).take(16).collect();
    format!("{{\"agent\":\"{agent}\",\"ts\":{ts},\"data\":{data}}}\n")
}

/// Modo gancho: lê o JSON (do argumento ou da entrada padrão) e grava na caixa de entrada.
/// Nunca falha nem escreve na saída: o agente lê a saída de alguns ganchos como contexto.
pub fn run_hook(dir: &Path, agent: &str, arg: Option<String>) {
    let data = match arg {
        Some(a) => a,
        None => {
            let mut s = String::new();
            let _ = std::io::stdin().take(1 << 20).read_to_string(&mut s);
            s
        }
    };
    if !dir.is_dir() {
        return;
    }
    let ts = now_secs();
    // com o app fechado ninguém lê a pasta: tira o que já venceu, para não acumular
    remove_expired(dir, ts);
    let name = format!("{}-{}-{}", ts, std::process::id(), nanos());
    let tmp = dir.join(format!("{name}.tmp"));
    if fs::write(&tmp, event_line(agent, &data, ts)).is_ok() {
        let _ = fs::rename(&tmp, dir.join(format!("{name}.json")));
    }
}

/// Hora em que o evento foi gravado (o nome do arquivo começa com ela).
fn stamp(path: &Path) -> Option<u64> {
    path.file_name()?.to_str()?.split('-').next()?.parse().ok()
}

/// Apaga os eventos (e restos de `.tmp`) velhos demais para o app reagir.
fn remove_expired(dir: &Path, now: u64) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for path in entries.flatten().map(|e| e.path()) {
        let ours = path.extension().is_some_and(|x| x == "json" || x == "tmp");
        if ours && stamp(&path).is_some_and(|ts| now.saturating_sub(ts) > MAX_AGE_SECS) {
            let _ = fs::remove_file(path);
        }
    }
}

fn nanos() -> u32 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0)
}

/// Lê e apaga os eventos que chegaram, do mais antigo ao mais novo. Velhos demais são só apagados.
pub fn drain(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    let now = now_secs();
    let mut lines = Vec::new();
    for path in files {
        let content = fs::read_to_string(&path).unwrap_or_default();
        let _ = fs::remove_file(&path);
        let ts = stamp(&path).unwrap_or(now);
        if now.saturating_sub(ts) <= MAX_AGE_SECS {
            lines.extend(content.lines().map(str::to_string));
        }
    }
    // Restos de .tmp de um gancho interrompido.
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            let old = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok());
            if p.extension().is_some_and(|x| x == "tmp") && old.is_some_and(|d| d.as_secs() > 60) {
                let _ = fs::remove_file(p);
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_a_single_line() {
        assert_eq!(
            event_line("claude", "{\"type\":\n\"x\"}\n", 5),
            "{\"agent\":\"claude\",\"ts\":5,\"data\":{\"type\":\"x\"}}\n"
        );
        assert_eq!(event_line("cl\"aude", "oops", 5), "{\"agent\":\"claude\",\"ts\":5,\"data\":null}\n");
    }

    #[test]
    fn prompts_commands_and_code_never_reach_the_disk() {
        let tool = r#"{"hook_event_name":"PreToolUse","session_id":"s","cwd":"/segredo","tool_name":"Bash","tool_input":{"command":"segredo"}}"#;
        let line = event_line("claude", tool, 5);
        assert!(!line.contains("segredo"), "{line}");
        assert_eq!(crate::agents::parse_event(&line), crate::agents::parse_event(&format!(r#"{{"agent":"claude","data":{tool}}}"#)));
        assert!(crate::agents::parse_event(&line).is_some());
        // o aviso de "esperando você" continua ignorado, e o pedido de permissão não
        let notice = |m: &str| event_line("claude", &format!(r#"{{"hook_event_name":"Notification","session_id":"s","message":"{m}"}}"#), 5);
        assert_eq!(crate::agents::parse_event(&notice("Claude is waiting for your input")), None);
        assert!(crate::agents::parse_event(&notice("Claude needs your permission")).is_some());
    }

    #[test]
    fn old_events_do_not_pile_up_while_the_app_is_closed() {
        let dir = std::env::temp_dir().join(format!("clawd-test-pile-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let old = now_secs() - MAX_AGE_SECS - 10;
        for name in [format!("{old}-1.json"), format!("{old}-2.tmp"), format!("{}-3.json", now_secs()), "outro.txt".into()] {
            fs::write(dir.join(name), "x").unwrap();
        }
        run_hook(&dir, "claude", Some("{}".into()));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 3);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn hook_then_drain() {
        let dir = std::env::temp_dir().join(format!("clawd-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        run_hook(&dir, "claude", Some("{\"hook_event_name\":\"Stop\"}".into()));
        run_hook(&dir, "codex", Some("{\"type\":\"agent-turn-complete\"}".into()));
        let lines = drain(&dir);
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().any(|l| l.contains("Stop")));
        assert!(drain(&dir).is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn hook_without_inbox_does_nothing() {
        run_hook(Path::new("/nao/existe/clawd"), "claude", Some("{}".into()));
    }
}
