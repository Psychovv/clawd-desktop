//! Liga e desliga os ganchos do Clawd nas configurações dos agentes de IA.
//! Só mexe nas entradas que têm a marca `clawd-hook`; o resto do arquivo fica como estava.

use serde_json::{json, Map, Value};

/// Marca das entradas do Clawd (o caminho do executável ou do script sempre contém isto).
pub const MARKER: &str = "clawd-hook";

/// Eventos do Claude Code que o Clawd escuta.
const CLAUDE_EVENTS: [&str; 7] = ["SessionStart", "UserPromptSubmit", "PreToolUse", "Notification", "Stop", "PreCompact", "SessionEnd"];
/// Eventos do Cursor que só avisam (sem decidir nada, para não interferir nas permissões).
const CURSOR_EVENTS: [&str; 2] = ["afterFileEdit", "stop"];

fn parse_object(existing: Option<&str>) -> Result<Map<String, Value>, String> {
    match existing.map(str::trim) {
        None | Some("") => Ok(Map::new()),
        Some(text) => match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(map)) => Ok(map),
            Ok(_) => Err("o arquivo não é um objeto JSON".into()),
            Err(e) => Err(format!("JSON inválido ({e})")),
        },
    }
}

fn mentions_marker(v: &Value) -> bool {
    match v {
        Value::String(s) => s.contains(MARKER),
        Value::Array(a) => a.iter().any(mentions_marker),
        Value::Object(o) => o.values().any(mentions_marker),
        _ => false,
    }
}

fn to_pretty(map: Map<String, Value>) -> String {
    let mut s = serde_json::to_string_pretty(&Value::Object(map)).unwrap_or_default();
    s.push('\n');
    s
}

/// Tira as entradas do Clawd de `hooks.<evento>`, apagando listas e o objeto `hooks` que ficarem vazios.
fn strip_marked(root: &mut Map<String, Value>) {
    let Some(Value::Object(hooks)) = root.get_mut("hooks") else { return };
    for list in hooks.values_mut() {
        if let Value::Array(items) = list {
            items.retain(|item| !mentions_marker(item));
        }
    }
    hooks.retain(|_, list| !matches!(list, Value::Array(a) if a.is_empty()));
    if hooks.is_empty() {
        root.remove("hooks");
    }
}

/// Adiciona (ou atualiza) os ganchos do Clawd no `settings.json` do Claude Code.
pub fn merge_claude_settings(existing: Option<&str>, command: &str) -> Result<String, String> {
    let mut root = parse_object(existing)?;
    strip_marked(&mut root);
    let hooks = root.entry("hooks").or_insert_with(|| json!({}));
    let Value::Object(hooks) = hooks else { return Err("\"hooks\" não é um objeto".into()) };
    for event in CLAUDE_EVENTS {
        let mut entry = json!({ "hooks": [{ "type": "command", "command": command, "timeout": 5 }] });
        if event == "PreToolUse" {
            entry["matcher"] = json!("*");
        }
        match hooks.entry(event).or_insert_with(|| json!([])) {
            Value::Array(list) => list.push(entry),
            _ => return Err(format!("\"hooks.{event}\" não é uma lista")),
        }
    }
    Ok(to_pretty(root))
}

/// Remove os ganchos do Clawd (Claude Code ou Cursor).
pub fn remove_hooks(existing: &str) -> Result<String, String> {
    let mut root = parse_object(Some(existing))?;
    strip_marked(&mut root);
    Ok(to_pretty(root))
}

/// Adiciona os ganchos do Clawd no `hooks.json` do Cursor.
pub fn merge_cursor_hooks(existing: Option<&str>, command: &str) -> Result<String, String> {
    let mut root = parse_object(existing)?;
    strip_marked(&mut root);
    root.entry("version").or_insert(json!(1));
    let Value::Object(hooks) = root.entry("hooks").or_insert_with(|| json!({})) else {
        return Err("\"hooks\" não é um objeto".into());
    };
    for event in CURSOR_EVENTS {
        match hooks.entry(event).or_insert_with(|| json!([])) {
            Value::Array(list) => list.push(json!({ "command": command })),
            _ => return Err(format!("\"hooks.{event}\" não é uma lista")),
        }
    }
    Ok(to_pretty(root))
}

/// Liga o aviso de fim de turno do Codex (`notify` no `config.toml`).
/// `None` se já existe um `notify` de outra pessoa: o Codex só aceita um, e não vamos trocar o seu.
pub fn add_codex_notify(existing: Option<&str>, argv: &[&str]) -> Option<String> {
    let text = existing.unwrap_or("");
    let cleaned = remove_codex_notify(text);
    if cleaned.lines().any(|l| l.trim_start().starts_with("notify") && l.contains('=')) {
        return None;
    }
    let quoted: Vec<String> = argv.iter().map(|a| format!("\"{}\"", a.replace('\\', "/").replace('"', ""))).collect();
    // Chaves soltas precisam vir antes de qualquer [tabela]: entra no começo do arquivo.
    Some(format!("notify = [{}] # {MARKER}\n{}", quoted.join(", "), cleaned))
}

/// Tira a linha `notify` do Clawd do `config.toml` do Codex.
pub fn remove_codex_notify(existing: &str) -> String {
    let mut out: String = existing
        .lines()
        .filter(|l| !(l.trim_start().starts_with("notify") && l.contains(MARKER)))
        .collect::<Vec<_>>()
        .join("\n");
    if existing.ends_with('\n') && !out.is_empty() {
        out.push('\n');
    }
    out
}

/// Script do gancho para o WSL (e qualquer shell Unix): grava o evento na caixa de entrada do
/// Clawd no Windows e sai na hora, sem segurar o agente. Grava só os campos que o app usa (nas
/// strings do JSON as aspas vêm com barra, então `"campo":"` só casa com uma chave de verdade) e
/// apaga o que venceu, para nada acumular com o app fechado.
pub fn hook_script(inbox: &str) -> String {
    let inbox = inbox.replace('\'', "");
    format!(
        r#"#!/bin/sh
# Clawd ({MARKER}): avisa o Clawd no Windows do que o agente de IA está fazendo.
# Gerado pelo Clawd. Para desligar, use "Desconectar agentes" no menu do Clawd.
dir='{inbox}'
[ -d "$dir" ] || exit 0
if [ -n "$2" ]; then data="$2"; else data=$(cat); fi
(
  name="$(date +%s)-$$"
  data=$(printf '%s' "$data" | tr -d '\r\n')
  fields=''
  for key in hook_event_name session_id conversation_id tool_name type; do
    pair=$(printf '%s' "$data" | grep -o "\"$key\" *: *\"[^\"\\\\]*\"" | head -n 1 | cut -c 1-300)
    case "$pair" in *\") fields="$fields${{fields:+,}}$pair" ;; esac
  done
  if printf '%s' "$data" | grep -qi '"message" *: *"[^"]*waiting for your input\|"notification_type" *: *"idle_prompt"'; then
    fields="$fields${{fields:+,}}\"notification_type\":\"idle_prompt\""
  fi
  find "$dir" -type f \( -name '*.json' -o -name '*.tmp' \) -mmin +2 -exec rm -f {{}} + 2>/dev/null
  printf '{{"agent":"%s","ts":%s,"data":{{%s}}}}\n' "$1" "$(date +%s)" "$fields" > "$dir/$name.tmp" &&
    mv "$dir/$name.tmp" "$dir/$name.json"
) </dev/null >/dev/null 2>&1 &
exit 0
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const CMD: &str = "sh ~/.claude/clawd-hook.sh claude";

    #[test]
    fn adds_claude_hooks_to_an_empty_file() {
        let out = merge_claude_settings(None, CMD).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["hooks"]["PreToolUse"][0]["matcher"], "*");
        assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], CMD);
        assert!(v["hooks"]["Stop"][0].get("matcher").is_none());
    }

    #[test]
    fn keeps_everything_else_and_is_idempotent() {
        let existing = r#"{"model":"opus","hooks":{"Stop":[{"hooks":[{"type":"command","command":"say done"}]}]}}"#;
        let once = merge_claude_settings(Some(existing), CMD).unwrap();
        let twice = merge_claude_settings(Some(&once), CMD).unwrap();
        assert_eq!(once, twice);
        let v: Value = serde_json::from_str(&twice).unwrap();
        assert_eq!(v["model"], "opus");
        assert_eq!(v["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], "say done");
        // a ordem das chaves é mantida
        assert!(twice.find("\"model\"").unwrap() < twice.find("\"hooks\"").unwrap());
    }

    #[test]
    fn removes_only_clawd_entries() {
        let existing = r#"{"model":"opus","hooks":{"Stop":[{"hooks":[{"type":"command","command":"say done"}]}]}}"#;
        let added = merge_claude_settings(Some(existing), CMD).unwrap();
        let removed: Value = serde_json::from_str(&remove_hooks(&added).unwrap()).unwrap();
        assert_eq!(removed, serde_json::from_str::<Value>(existing).unwrap());
        let only_ours = merge_claude_settings(None, CMD).unwrap();
        assert_eq!(remove_hooks(&only_ours).unwrap(), "{}\n");
    }

    #[test]
    fn refuses_broken_files() {
        assert!(merge_claude_settings(Some("{ nope"), CMD).is_err());
        assert!(merge_claude_settings(Some("[]"), CMD).is_err());
        assert!(merge_claude_settings(Some(r#"{"hooks":{"Stop":{}}}"#), CMD).is_err());
    }

    #[test]
    fn cursor_hooks() {
        let out = merge_cursor_hooks(Some(r#"{"version":1,"hooks":{"stop":[{"command":"mine"}]}}"#), CMD).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["hooks"]["stop"].as_array().unwrap().len(), 2);
        assert_eq!(v["hooks"]["afterFileEdit"][0]["command"], CMD);
        let back: Value = serde_json::from_str(&remove_hooks(&out).unwrap()).unwrap();
        assert_eq!(back["hooks"]["stop"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn codex_notify() {
        let added = add_codex_notify(Some("model = \"o3\"\n\n[profiles.x]\na = 1\n"), &["sh", "/home/u/.claude/clawd-hook.sh", "codex"]).unwrap();
        assert!(added.starts_with("notify = [\"sh\", \"/home/u/.claude/clawd-hook.sh\", \"codex\"] # clawd-hook\nmodel"));
        assert_eq!(add_codex_notify(Some(&added), &["x"]).unwrap().lines().filter(|l| l.starts_with("notify")).count(), 1);
        assert_eq!(remove_codex_notify(&added), "model = \"o3\"\n\n[profiles.x]\na = 1\n");
        assert_eq!(add_codex_notify(Some("notify = [\"mine\"]\n"), &["x"]), None);
        assert!(add_codex_notify(None, &["C:\\a\\clawd-hook.exe", "hook", "codex"]).unwrap().contains("C:/a/clawd-hook.exe"));
    }

    #[test]
    fn script_mentions_the_inbox_and_the_marker() {
        let s = hook_script("/mnt/c/Users/v/AppData/Local/Clawd/inbox");
        assert!(s.contains("dir='/mnt/c/Users/v/AppData/Local/Clawd/inbox'"));
        assert!(s.contains(MARKER));
        assert!(s.contains("{\"agent\":\"%s\""));
    }

    #[cfg(unix)]
    #[test]
    fn the_wsl_hook_script_writes_events_the_app_understands() {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let dir = std::env::temp_dir().join(format!("clawd-hook-test-{}", std::process::id()));
        let inbox = dir.join("inbox");
        std::fs::create_dir_all(&inbox).unwrap();
        let script = dir.join("clawd-hook.sh");
        std::fs::write(&script, hook_script(inbox.to_str().unwrap())).unwrap();

        let mut child = Command::new("sh").arg(&script).arg("claude").stdin(Stdio::piped()).spawn().unwrap();
        let stop = r#"{"session_id":"a",
 "note":"diz \"hook_event_name\":\"SessionEnd\" segredo","hook_event_name": "Stop","message":"segredo"}"#;
        child.stdin.take().unwrap().write_all(stop.as_bytes()).unwrap();
        assert!(child.wait().unwrap().success());
        let status = Command::new("sh").arg(&script).arg("codex").arg(r#"{"type":"agent-turn-complete"}"#).status().unwrap();
        assert!(status.success());
        let idle = r#"{"hook_event_name":"Notification","session_id":"a","message":"Claude is waiting for your input"}"#;
        assert!(Command::new("sh").arg(&script).arg("claude").arg(idle).status().unwrap().success());

        let mut lines = Vec::new();
        for _ in 0..100 {
            lines.extend(crate::inbox::drain(&inbox));
            if lines.len() >= 3 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let events: Vec<_> = lines.iter().filter_map(|l| crate::agents::parse_event(l)).collect();
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert_eq!(events.len(), 2, "o aviso de espera é ignorado: {lines:?}");
        assert!(events.iter().any(|e| e.session == "a" && e.signal == crate::agents::Signal::Done), "{events:?}");
        assert!(!lines.concat().contains("segredo"), "{lines:?}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
