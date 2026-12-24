//! Registro de erro: o que fica guardado quando o Clawd fecha sozinho. Um texto pequeno, só neste PC,
//! que a aba Sistema mostra, copia e apaga. Quem percebe a queda é `win::crash_win`.
//!
//! O registro não leva conteúdo de ninguém. A mensagem de um panic pode trazer um pedaço do texto que o
//! programa estava lendo (um nome de janela, um recado), então só passa o que é fixo no código e as
//! mensagens do Rust que têm apenas números (veja `safe_message`).

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// O arquivo nunca passa disso: sem espaço para mais uma queda, ele recomeça só com ela.
const MAX_FILE: u64 = 8 * 1024;
/// O maior texto que cabe em cada campo, em letras.
const MAX_FIELD: usize = 200;
const HIDDEN: &str = "(mensagem omitida: podia ter conteúdo seu)";

pub fn path() -> PathBuf {
    crate::app_dir().join("erro.txt")
}

/// Uma queda: quando, em que versão, onde e o que houve.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Crash {
    /// "24/12/2026 14:32:07", na hora do PC.
    pub when: String,
    pub version: String,
    /// "principal" ou "auxiliar".
    pub thread: String,
    /// `src/sim.rs:120`, ou `clawd.exe+0x1a2b` quando não foi um panic.
    pub place: String,
    pub what: String,
}

/// Dia, mês, ano, hora, minuto e segundo no formato do registro.
pub fn date([day, month, year, hour, minute, second]: [u16; 6]) -> String {
    format!("{day:02}/{month:02}/{year:04} {hour:02}:{minute:02}:{second:02}")
}

/// Uma linha só e do tamanho certo.
fn tidy(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).take(MAX_FIELD).collect::<String>().trim().to_string()
}

impl Crash {
    /// Como vai para o arquivo.
    pub fn entry(&self) -> String {
        let [when, version, thread, place, what] = [&self.when, &self.version, &self.thread, &self.place, &self.what].map(|s| tidy(s));
        format!("[{when}] Clawd {version}\r\nThread: {thread}\r\nOnde: {place}\r\nErro: {what}\r\n\r\n")
    }

    /// A última queda do texto. O arquivo pode ter sido cortado ou mexido: o que faltar fica vazio.
    fn last(text: &str) -> Option<Crash> {
        let mut found: Option<Crash> = None;
        for line in text.lines() {
            if let Some((when, version)) = line.strip_prefix('[').and_then(|l| l.split_once("] Clawd ")) {
                found = Some(Crash { when: tidy(when), version: tidy(version), ..Crash::default() });
            } else if let (Some(c), Some((key, value))) = (found.as_mut(), line.split_once(": ")) {
                match key {
                    "Thread" => c.thread = tidy(value),
                    "Onde" => c.place = tidy(value),
                    "Erro" => c.what = tidy(value),
                    _ => {}
                }
            }
        }
        found
    }
}

/// Começos das mensagens do Rust que só têm números, ou nem isso: vão inteiras.
const NUMBERS: [&str; 7] = ["index out of bounds: ", "range start index ", "range end index ", "slice index starts at ", "mid > len", "copy_from_slice: ", "RefCell already "];
/// Começos das que trazem um pedaço do texto ou do valor: vai só o começo.
const CONTENT: [&str; 6] = [
    "called `Result::unwrap()` on an `Err` value",
    "called `Result::unwrap_err()` on an `Ok` value",
    "called `Option::unwrap()` on a `None` value",
    "assertion `left == right` failed",
    "assertion `left != right` failed",
    "begin <= end",
];
/// Fatiar um texto no lugar errado: o índice é número, mas depois dele vem o próprio texto.
const TEXT_INDEX: [&str; 4] = ["byte index ", "start byte index ", "end byte index ", "byte range starts at "];

/// A mensagem do panic sem conteúdo de ninguém. `fixed`: é um texto escrito no código, sem nada
/// montado na hora. Uma mensagem que não está nas listas não passa: o arquivo e a linha já dizem
/// qual foi.
pub fn safe_message(msg: &str, fixed: bool) -> String {
    let starts = |list: &[&'static str]| list.iter().copied().find(|p| msg.starts_with(p));
    let numbers = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || " :().,<>=".contains(c));
    if fixed || (starts(&NUMBERS).is_some() && numbers(msg)) {
        tidy(msg)
    } else if let Some(p) = starts(&CONTENT) {
        p.to_string()
    } else if let Some(p) = starts(&TEXT_INDEX) {
        let digits: String = msg.chars().skip(p.chars().count()).take_while(char::is_ascii_digit).collect();
        format!("{p}{digits} (num texto)")
    } else {
        HIDDEN.to_string()
    }
}

/// O caminho do código sem a pasta de quem compilou: `src/sim.rs`, `serde_json-1.0.1/src/de.rs`.
pub fn short_path(file: &str) -> String {
    let file = file.replace('\\', "/");
    if let Some((_, rest)) = file.split_once("/registry/src/") {
        return rest.split_once('/').map_or(rest, |(_, r)| r).to_string();
    }
    if let Some((_, rest)) = file.split_once("/library/") {
        return format!("library/{rest}");
    }
    if file.starts_with('/') || file.contains(':') {
        return file.rsplit('/').next().unwrap_or_default().to_string();
    }
    file
}

/// O nome de um código de exceção do Windows (as falhas que não são panic).
pub fn code_name(code: u32) -> &'static str {
    match code {
        0xC000_0005 => "violação de acesso à memória",
        0xC000_0006 => "falha ao ler uma página do disco",
        0xC000_001D => "instrução inválida",
        0xC000_0094 => "divisão por zero",
        0xC000_00FD => "a pilha acabou",
        0xC000_0374 => "memória corrompida",
        0xC000_041D => "falha dentro de uma mensagem do Windows",
        _ => "falha do Windows",
    }
}

/// Guarda mais uma queda. Roda com o app caindo: não pode entrar em pânico, e se der errado paciência.
pub fn append(path: &Path, entry: &str) -> bool {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let used = fs::metadata(path).map_or(0, |m| m.len());
    let mut open = OpenOptions::new();
    if used + entry.len() as u64 > MAX_FILE {
        open.write(true).create(true).truncate(true);
    } else {
        open.append(true).create(true);
    }
    open.open(path).and_then(|mut f| f.write_all(entry.as_bytes())).is_ok()
}

/// O que estava guardado quando o Clawd abriu.
#[derive(Clone, Debug, PartialEq)]
pub struct Log {
    text: String,
    last: Crash,
}

impl Log {
    /// `None` sem registro nenhum.
    pub fn read(path: &Path) -> Option<Log> {
        let mut bytes = Vec::new();
        File::open(path).ok()?.take(MAX_FILE).read_to_end(&mut bytes).ok()?;
        let text = String::from_utf8_lossy(&bytes).trim().to_string();
        (!text.is_empty()).then(|| Log { last: Crash::last(&text).unwrap_or_default(), text })
    }

    /// Diz se é a mesma queda de antes (para avisar uma vez só).
    pub fn id(&self) -> &str {
        &self.last.when
    }

    /// A linha da aba Sistema: "24/12 às 14:32 · src/sim.rs:120".
    pub fn line(&self) -> String {
        let when = match (self.last.when.get(..5), self.last.when.get(11..16)) {
            (Some(day), Some(hour)) => format!("{day} às {hour}"),
            _ => return "Ficou um registro de erro guardado.".into(),
        };
        if self.last.place.is_empty() {
            when
        } else {
            format!("{when} · {}", self.last.place)
        }
    }

    /// Texto para mandar para alguém (botão "Copiar").
    pub fn report(&self) -> String {
        format!("Clawd {} — registro de erro\r\n\r\n{}\r\n", crate::update::VERSION, self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("clawd-crash-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn crash(second: u16) -> Crash {
        Crash {
            when: date([24, 12, 2026, 14, 32, second]),
            version: "1.9".into(),
            thread: "principal".into(),
            place: "src/sim.rs:120".into(),
            what: "index out of bounds: the len is 3 but the index is 5".into(),
        }
    }

    /// O que o Rust desta versão põe no panic: a mensagem e se ela é fixa no código.
    fn panics(f: impl FnOnce() + std::panic::UnwindSafe) -> String {
        let p = std::panic::catch_unwind(f).unwrap_err();
        match (p.downcast_ref::<&'static str>(), p.downcast_ref::<String>()) {
            (Some(s), _) => safe_message(s, true),
            (_, Some(s)) => safe_message(s, false),
            _ => panic!("nem texto é"),
        }
    }

    #[test]
    fn what_was_written_comes_back() {
        let dir = temp("volta");
        let path = dir.join("Clawd").join("erro.txt");
        assert_eq!(Log::read(&path), None);
        assert!(append(&path, &crash(7).entry()), "cria a pasta se precisar");
        assert!(append(&path, &crash(9).entry()));
        let log = Log::read(&path).unwrap();
        assert_eq!(log.last, crash(9), "a mais nova");
        assert_eq!(log.id(), "24/12/2026 14:32:09");
        assert_eq!(log.line(), "24/12 às 14:32 · src/sim.rs:120");
        let report = log.report();
        assert!(report.starts_with("Clawd dev — registro de erro\r\n") || crate::update::VERSION != "dev");
        assert!(report.contains("14:32:07") && report.contains("14:32:09") && report.contains("the index is 5"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_file_never_grows_past_the_limit() {
        let dir = temp("limite");
        let path = dir.join("erro.txt");
        for i in 0..200 {
            assert!(append(&path, &crash(i % 60).entry()));
            assert!(fs::metadata(&path).unwrap().len() <= MAX_FILE);
            assert_eq!(Log::read(&path).unwrap().last, crash(i % 60), "a última sempre está lá");
        }
        // nem com campos enormes
        let big = "é\r\n".repeat(50_000);
        let huge = Crash { when: big.clone(), version: big.clone(), thread: big.clone(), place: big.clone(), what: big };
        assert!(huge.entry().len() < MAX_FILE as usize / 2);
        assert_eq!(huge.entry().lines().count(), 5, "e cada campo numa linha só");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_strange_file_does_not_break_anything() {
        let dir = temp("estranho");
        let path = dir.join("erro.txt");
        assert!(append(&path, "  \r\n"));
        assert_eq!(Log::read(&path), None, "vazio é como não ter");
        for odd in [&b"\xff\xfe\x00lixo"[..], b"[", b"[] Clawd ", "[é] Clawd é\r\nOnde".as_bytes(), "[24/1é/2026 1ééé] Clawd 1\nOnde: x".as_bytes()] {
            fs::write(&path, odd).unwrap();
            let log = Log::read(&path).unwrap();
            assert!(!log.line().is_empty() && !log.report().is_empty());
        }
        // maior do que devia (alguém mexeu): lê só o começo
        fs::write(&path, "x".repeat(1 << 20)).unwrap();
        assert!(Log::read(&path).unwrap().text.len() as u64 <= MAX_FILE);
        assert!(!append(&dir, "não dá para gravar numa pasta"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_message_never_carries_what_the_program_was_reading() {
        // o texto secreto vem de fora, como um nome de janela
        let secret = std::hint::black_box(String::from("sãlário da Ana"));
        let err = || Err::<u8, String>(secret.clone());
        let got = [
            panics(|| drop(secret[2..].to_string())),
            panics(|| drop(secret[..2].to_string())),
            panics(|| drop(secret[99..].to_string())),
            panics(|| drop(secret[..99].to_string())),
            panics(|| drop(secret[std::hint::black_box(5)..std::hint::black_box(4)].to_string())),
            panics(|| _ = err().unwrap()),
            panics(|| _ = err().expect("abriu")),
            panics(|| assert_eq!(secret, "outro")),
            panics(|| panic!("não achei {secret}")),
        ];
        for m in &got {
            assert!(!m.contains("rio") && !m.contains("Ana") && !m.contains('ã'), "vazou: {m}");
        }
        assert_eq!(got[5], "called `Result::unwrap()` on an `Err` value");
        assert_eq!(got[6], HIDDEN);
        assert_eq!(got[8], HIDDEN);
        // as que parecem de número mas vêm com outra coisa também não passam
        assert_eq!(safe_message("index out of bounds: `sãlário`", false), HIDDEN);
    }

    #[test]
    fn the_messages_that_help_are_kept() {
        let v = std::hint::black_box(vec![1u8, 2, 3]);
        let n = std::hint::black_box(5usize);
        let cell = std::cell::RefCell::new(0);
        assert_eq!(panics(|| _ = std::hint::black_box(v[n])), "index out of bounds: the len is 3 but the index is 5");
        let range = panics(|| drop(v[..n].to_vec()));
        assert!(range.contains('5') && range.contains('3'), "{range}");
        assert_eq!(panics(|| panic!("toda aba tem o seu grupo")), "toda aba tem o seu grupo");
        assert!(panics(|| _ = std::hint::black_box(None::<u8>).unwrap()).contains("`None`"));
        assert!(panics(std::panic::AssertUnwindSafe(|| {
            let _a = cell.borrow_mut();
            drop(cell.borrow_mut());
        })).contains("borrowed"));
    }

    #[test]
    fn paths_do_not_say_who_compiled() {
        for (from, to) in [
            (r"src\win\app.rs", "src/win/app.rs"),
            ("src/sim.rs", "src/sim.rs"),
            (r"C:\Users\Vini\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\serde_json-1.0.1\src\de.rs", "serde_json-1.0.1/src/de.rs"),
            ("/rustc/2d8144b78/library/core/src/str/mod.rs", "library/core/src/str/mod.rs"),
            (r"C:\Users\Vini\clawd\src\sim.rs", "sim.rs"),
            ("/home/vini/clawd/src/sim.rs", "sim.rs"),
        ] {
            assert_eq!(short_path(from), to);
        }
    }

    #[test]
    fn the_known_codes_have_a_name() {
        assert_eq!(code_name(0xC000_0005), "violação de acesso à memória");
        assert_eq!(code_name(1), "falha do Windows");
        assert_eq!(date([1, 2, 2027, 3, 4, 5]), "01/02/2027 03:04:05");
    }
}
