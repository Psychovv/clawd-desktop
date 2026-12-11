//! Caixa de entrada dos eventos: cada gancho grava um arquivo `.json` (via `.tmp` + renomear,
//! para o app nunca ler pela metade) e o app lê e apaga. Funciona igual no Windows e no WSL
//! (que escreve em /mnt/c/...), sem rede nem firewall no caminho.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Eventos mais velhos que isso (o app estava fechado) são descartados sem reação.
pub const MAX_AGE_SECS: u64 = 120;

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Monta a linha do evento. `data` é o JSON que o agente mandou; se não for JSON, vira `null`.
pub fn event_line(agent: &str, data: &str, ts: u64) -> String {
    let data = data.trim();
    let data = if serde_json::from_str::<serde_json::Value>(data).is_ok() { data } else { "null" };
    let agent: String = agent.chars().filter(|c| c.is_ascii_alphanumeric()).take(16).collect();
    format!("{{\"agent\":\"{agent}\",\"ts\":{ts},\"data\":{}}}\n", data.replace(['\r', '\n'], ""))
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
    let name = format!("{}-{}-{}", ts, std::process::id(), nanos());
    let tmp = dir.join(format!("{name}.tmp"));
    if fs::write(&tmp, event_line(agent, &data, ts)).is_ok() {
        let _ = fs::rename(&tmp, dir.join(format!("{name}.json")));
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
        let ts: u64 = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.split('-').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or(now);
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
            event_line("claude", "{\"a\":\n1}\n", 5),
            "{\"agent\":\"claude\",\"ts\":5,\"data\":{\"a\":1}}\n"
        );
        assert_eq!(event_line("cl\"aude", "oops", 5), "{\"agent\":\"claude\",\"ts\":5,\"data\":null}\n");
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
