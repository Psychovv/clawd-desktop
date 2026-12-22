//! Ler e gravar arquivos sem perder o que já existe.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde_json::Value;

fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Grava num arquivo ao lado e só então troca: se o PC cair no meio, o antigo continua inteiro.
pub fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = beside(path, ".tmp");
    let written = fs::File::create(&tmp)
        .and_then(|mut f| {
            f.write_all(bytes)?;
            f.sync_all()
        })
        .and_then(|_| fs::rename(&tmp, path));
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

/// Conteúdo do arquivo. `None` só quando ele não existe mesmo: sem permissão, em uso ou com texto
/// que não é UTF-8 é erro, para ninguém gravar por cima achando que está vazio.
pub fn read_existing(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("não consegui ler o arquivo ({e}); deixei como estava")),
    }
}

/// Lê um JSON (`null` se não existe). Estragado, guarda uma cópia `.estragado` antes de começar do zero.
pub fn load_json(path: &Path) -> Value {
    let Ok(bytes) = fs::read(path) else { return Value::Null };
    serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        let _ = fs::copy(path, beside(path, ".estragado"));
        Value::Null
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("clawd-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn replaces_the_whole_file_and_leaves_nothing_behind() {
        let dir = temp("replace");
        let path = dir.join("config.json");
        replace(&path, b"{\"a\":1}").unwrap();
        replace(&path, b"{}").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"{}");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failed_write_keeps_the_old_file() {
        let dir = temp("fail");
        let path = dir.join("config.json");
        fs::write(&path, "antigo").unwrap();
        // o lugar do temporário está ocupado por uma pasta: não dá para gravar
        fs::create_dir(dir.join("config.json.tmp")).unwrap();
        assert!(replace(&path, b"novo").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "antigo");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_a_missing_file_counts_as_missing() {
        let dir = temp("read");
        let path = dir.join("settings.json");
        assert_eq!(read_existing(&path), Ok(None));
        fs::write(&path, b"{\"nome\":\"Jo\xe3o\"}").unwrap();
        assert!(read_existing(&path).is_err());
        fs::write(&path, "{}").unwrap();
        assert_eq!(read_existing(&path), Ok(Some("{}".into())));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn broken_json_is_kept_aside() {
        let dir = temp("json");
        let path = dir.join("config.json");
        assert_eq!(load_json(&path), Value::Null);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::write(&path, "{\"wins\":3").unwrap();
        assert_eq!(load_json(&path), Value::Null);
        assert_eq!(fs::read_to_string(dir.join("config.json.estragado")).unwrap(), "{\"wins\":3");
        fs::write(&path, "{\"wins\":3}").unwrap();
        assert_eq!(load_json(&path)["wins"], 3);
        fs::remove_dir_all(dir).unwrap();
    }
}
