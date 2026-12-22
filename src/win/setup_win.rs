//! "Conectar agentes": liga os ganchos do Claude Code, Cursor e Codex no Windows e em cada
//! distro do WSL. Roda numa thread à parte e devolve um resumo em texto.

use std::fs;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::{setup, store};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Fim dos "heredocs" que levam o conteúdo dos arquivos para dentro do WSL.
const EOF_MARK: &str = "CLAWD_EOF_7c1e";

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\"))
}

/// Copia o executável para um caminho fixo: os ganchos continuam funcionando se você mover o Clawd.
fn install_hook_exe() -> Result<String, String> {
    let dir = crate::app_dir();
    fs::create_dir_all(dir.join("inbox")).map_err(|e| format!("não consegui criar {}: {e}", dir.display()))?;
    let target = dir.join("clawd-hook.exe");
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    if me != target {
        if let Err(e) = fs::copy(&me, &target) {
            if !target.exists() {
                return Err(format!("não consegui copiar o Clawd para {}: {e}", target.display()));
            }
        }
    }
    Ok(target.to_string_lossy().replace('\\', "/"))
}

/// Depois de atualizar o Clawd, atualiza também a cópia que os ganchos usam (se existe).
pub fn refresh_hook_exe() {
    std::thread::spawn(|| {
        let target = crate::app_dir().join("clawd-hook.exe");
        let (Ok(old), Ok(me)) = (fs::read(&target), std::env::current_exe()) else { return };
        // em uso por um gancho agora: fica para a próxima vez que o Clawd abrir
        if let Some(new) = fs::read(me).ok().filter(|new| *new != old) {
            let _ = store::replace(&target, &new);
        }
    });
}

/// Lê, transforma e grava (com backup) um arquivo do Windows. `f` devolve `None` para não mexer.
fn edit_file(path: &Path, f: impl FnOnce(Option<&str>) -> Result<Option<String>, String>) -> Result<bool, String> {
    let old = store::read_existing(path)?;
    let Some(new) = f(old.as_deref())? else { return Ok(false) };
    if old.as_deref() == Some(new.as_str()) {
        return Ok(true);
    }
    if let Some(old) = &old {
        fs::write(path.with_extension(format!("{}.clawd-backup", path.extension().and_then(|e| e.to_str()).unwrap_or(""))), old)
            .map_err(|e| format!("não consegui guardar a cópia de segurança ({e}); deixei como estava"))?;
    }
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    fs::write(path, new).map_err(|e| e.to_string())?;
    Ok(true)
}

struct Agents<'a> {
    claude: &'a str,
    cursor: &'a str,
    codex: Vec<&'a str>,
}

fn line(lines: &mut Vec<String>, place: &str, agent: &str, r: Result<bool, String>, connecting: bool) {
    let what = match r {
        Ok(true) if connecting => "conectado ✔".to_string(),
        Ok(true) => "desconectado".to_string(),
        Ok(false) if agent == "Codex" && connecting => "você já tem um \"notify\" no config.toml; deixei como estava".to_string(),
        Ok(false) => "nada a fazer".to_string(),
        Err(e) => format!("erro: {e}"),
    };
    lines.push(format!("{agent} ({place}): {what}"));
}

/* ---------- Windows ---------- */

fn windows_side(connect: bool, lines: &mut Vec<String>) {
    let exe = if connect {
        match install_hook_exe() {
            Ok(e) => e,
            Err(e) => {
                lines.push(format!("Windows: {e}"));
                return;
            }
        }
    } else {
        String::new()
    };
    let claude = format!("\"{exe}\" hook claude");
    let cursor = format!("\"{exe}\" hook cursor");
    let agents = Agents { claude: &claude, cursor: &cursor, codex: vec![&exe, "hook", "codex"] };
    let home = home();
    let mut found = false;
    for (dir, name) in [(".claude", "Claude Code"), (".cursor", "Cursor"), (".codex", "Codex")] {
        if !home.join(dir).is_dir() {
            continue;
        }
        found = true;
        let r = match name {
            "Claude Code" => edit_file(&home.join(".claude").join("settings.json"), |old| apply_claude(old, &agents, connect)),
            "Cursor" => edit_file(&home.join(".cursor").join("hooks.json"), |old| apply_cursor(old, &agents, connect)),
            _ => edit_file(&home.join(".codex").join("config.toml"), |old| Ok(apply_codex(old, &agents, connect))),
        };
        line(lines, "Windows", name, r, connect);
    }
    if !found {
        lines.push("Windows: nenhum agente encontrado (~/.claude, ~/.cursor, ~/.codex)".into());
    }
}

fn apply_claude(old: Option<&str>, a: &Agents, connect: bool) -> Result<Option<String>, String> {
    if connect {
        setup::merge_claude_settings(old, a.claude).map(Some)
    } else {
        old.map(setup::remove_hooks).transpose()
    }
}

fn apply_cursor(old: Option<&str>, a: &Agents, connect: bool) -> Result<Option<String>, String> {
    if connect {
        setup::merge_cursor_hooks(old, a.cursor).map(Some)
    } else {
        old.map(setup::remove_hooks).transpose()
    }
}

fn apply_codex(old: Option<&str>, a: &Agents, connect: bool) -> Option<String> {
    if connect {
        setup::add_codex_notify(old, &a.codex)
    } else {
        old.map(setup::remove_codex_notify)
    }
}

/* ---------- WSL ---------- */

/// Roda `wsl.exe` sem abrir janela, com prazo. Devolve a saída padrão.
fn wsl(args: &[&str], input: Option<String>) -> Option<String> {
    let mut child = Command::new("wsl.exe")
        .args(args)
        .env("WSL_UTF8", "1")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    if let (Some(mut stdin), Some(text)) = (child.stdin.take(), input) {
        std::thread::spawn(move || {
            let _ = stdin.write_all(text.as_bytes());
        });
    }
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        buf
    });
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() < Duration::from_secs(90) => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                return None;
            }
        }
    }
    reader.join().ok().map(|b| decode(&b))
}

/// O `wsl.exe` às vezes fala em UTF-16; os programas do Linux, em UTF-8.
fn decode(bytes: &[u8]) -> String {
    let nuls = bytes.iter().filter(|&&b| b == 0).count();
    let text = if bytes.len() >= 2 && nuls * 3 >= bytes.len() {
        let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    };
    text.trim_start_matches('\u{feff}').replace(['\r', '\0'], "")
}

fn distros() -> Vec<String> {
    let Some(out) = wsl(&["-l", "-q"], None) else { return Vec::new() };
    out.lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && !l.to_lowercase().starts_with("docker-desktop"))
        .collect()
}

/// Roda um script `sh` dentro da distro (pela entrada padrão, sem dor de cabeça com aspas).
fn sh(distro: &str, script: String) -> Option<String> {
    wsl(&["-d", distro, "-e", "sh", "-s"], Some(script))
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn heredoc_write(path: &str, content: &str) -> String {
    let mut content = content.to_string();
    if !content.ends_with('\n') {
        content.push('\n');
    }
    let p = quote(path);
    format!("mkdir -p \"$(dirname {p})\" && {{ [ ! -f {p} ] || cp {p} {p}.clawd-backup; }} && {{ cat > {p} <<'{EOF_MARK}'\n{content}{EOF_MARK}\n}} && echo ok\n")
}

fn edit_wsl(distro: &str, path: &str, f: impl FnOnce(Option<&str>) -> Result<Option<String>, String>) -> Result<bool, String> {
    let p = quote(path);
    let out = sh(distro, format!("if [ -f {p} ]; then if [ -r {p} ]; then printf Y; cat {p}; else printf E; fi; else printf N; fi\n")).ok_or("o WSL não respondeu")?;
    let old = match out.chars().next() {
        Some('Y') => Some(&out[1..]),
        Some('N') => None,
        _ => return Err("não consegui ler o arquivo".into()),
    };
    // U+FFFD: não é UTF-8, e gravar de volta estragaria o texto
    if old.is_some_and(|o| o.contains(EOF_MARK) || o.contains('\u{fffd}')) {
        return Err("arquivo com conteúdo inesperado".into());
    }
    let Some(new) = f(old)? else { return Ok(false) };
    if old == Some(new.as_str()) {
        return Ok(true);
    }
    match sh(distro, heredoc_write(path, &new)) {
        Some(o) if o.trim_end().ends_with("ok") => Ok(true),
        _ => Err("não consegui gravar o arquivo".into()),
    }
}

fn wsl_side(distro: &str, inbox: &str, connect: bool, lines: &mut Vec<String>) {
    let place = format!("WSL {distro}");
    let probe = format!(
        "printf '%s\\n' \"$HOME\"; wslpath -u {} 2>/dev/null || echo; for d in .claude .cursor .codex; do [ -d \"$HOME/$d\" ] && echo \"$d\"; done; true\n",
        quote(inbox)
    );
    let Some(out) = sh(distro, probe) else {
        lines.push(format!("{place}: não respondeu"));
        return;
    };
    let mut it = out.lines();
    let home = it.next().unwrap_or("").trim().to_string();
    let unix_inbox = it.next().unwrap_or("").trim().to_string();
    let has: Vec<&str> = it.collect();
    if !home.starts_with('/') || unix_inbox.is_empty() {
        lines.push(format!("{place}: não consegui achar a pasta do Clawd por lá"));
        return;
    }
    if has.is_empty() {
        lines.push(format!("{place}: nenhum agente encontrado"));
        return;
    }
    let script = format!("{home}/.clawd/clawd-hook.sh");
    if connect {
        match sh(distro, format!("{}chmod +x {}\n", heredoc_write(&script, &setup::hook_script(&unix_inbox)), quote(&script))) {
            Some(o) if o.contains("ok") => {}
            _ => {
                lines.push(format!("{place}: não consegui instalar o script do gancho"));
                return;
            }
        }
    }
    let claude = format!("sh {script} claude");
    let cursor = format!("sh {script} cursor");
    let agents = Agents { claude: &claude, cursor: &cursor, codex: vec!["sh", &script, "codex"] };
    for dir in has {
        let (name, r) = match dir.trim() {
            ".claude" => ("Claude Code", edit_wsl(distro, &format!("{home}/.claude/settings.json"), |o| apply_claude(o, &agents, connect))),
            ".cursor" => ("Cursor", edit_wsl(distro, &format!("{home}/.cursor/hooks.json"), |o| apply_cursor(o, &agents, connect))),
            ".codex" => ("Codex", edit_wsl(distro, &format!("{home}/.codex/config.toml"), |o| Ok(apply_codex(o, &agents, connect)))),
            _ => continue,
        };
        line(lines, &place, name, r, connect);
    }
    if !connect {
        let _ = sh(distro, format!("rm -f {}\n", quote(&script)));
    }
}

/// Liga (ou desliga) tudo e devolve o resumo.
pub fn run(connect: bool) -> String {
    let mut lines = Vec::new();
    windows_side(connect, &mut lines);
    let inbox = crate::inbox_dir().to_string_lossy().into_owned();
    let list = distros();
    if list.is_empty() {
        lines.push("WSL: nenhuma distro encontrada".into());
    }
    for d in list {
        wsl_side(&d, &inbox, connect, &mut lines);
    }
    let mut text = lines.join("\n");
    if connect {
        text.push_str("\n\nAbra uma sessão nova do agente para ele começar a avisar o Clawd.");
    }
    let _ = fs::write(crate::app_dir().join("setup-log.txt"), &text);
    text
}
