//! O que ele percebe do que você está fazendo: digitação (só conta as teclas, nunca quais),
//! som tocando (e a batida da música), vídeo aberto e reunião. O app mede; aqui fica a conta,
//! que dá para testar.

use std::collections::VecDeque;

/// O que ele percebe agora (o app preenche a cada passo).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Senses {
    /// Teclas por segundo (média dos últimos segundos).
    pub typing: f32,
    /// Som tocando no PC (0..1, suavizado) e quando foi a última batida.
    pub sound: f32,
    pub beat_at: u64,
    /// Vídeo tocando na janela da frente (YouTube, Netflix…).
    pub video: bool,
    /// Em reunião (agenda do Teams ou janela de chamada).
    pub meeting: bool,
    /// Janela da frente (a que você está usando): o modo troll nunca mexe nela.
    pub focus: u64,
    /// Modo foco (pomodoro): quietinho trabalhando junto, sem falar.
    pub quiet: bool,
}

/// Acima disso é música (ou vídeo) tocando de verdade.
pub const MUSIC: f32 = 0.04;
/// Digitando rápido: teclas por segundo.
pub const FAST_TYPING: f32 = 2.5;

impl Senses {
    pub fn music(&self) -> bool {
        self.sound >= MUSIC && !self.meeting
    }

    pub fn typing_fast(&self) -> bool {
        self.typing >= FAST_TYPING
    }
}

/// Conta teclas apertadas (sem saber quais) e dá a média por segundo.
#[derive(Default)]
pub struct Keys {
    presses: VecDeque<u64>,
}

const KEYS_WINDOW_MS: u64 = 4000;

impl Keys {
    pub fn press(&mut self, n: u32, now: u64) {
        for _ in 0..n {
            self.presses.push_back(now);
        }
        while self.presses.len() > 200 {
            self.presses.pop_front();
        }
    }

    pub fn rate(&mut self, now: u64) -> f32 {
        while self.presses.front().is_some_and(|&t| now.saturating_sub(t) > KEYS_WINDOW_MS) {
            self.presses.pop_front();
        }
        self.presses.len() as f32 * 1000.0 / KEYS_WINDOW_MS as f32
    }
}

/// Ouve o volume (pico de 0 a 1, várias vezes por segundo) e acha a batida: um pico bem acima
/// da média recente.
#[derive(Default)]
pub struct Ears {
    avg: f32,
    level: f32,
    last_beat: u64,
}

impl Ears {
    /// Devolve o nível suavizado; `Some(now)` em `beat` quando bateu.
    pub fn hear(&mut self, peak: f32, now: u64) -> (f32, bool) {
        let peak = if peak.is_finite() { peak.clamp(0.0, 1.0) } else { 0.0 };
        // sobe rápido, desce devagar (uns 2 s)
        self.level = if peak > self.level { self.level * 0.6 + peak * 0.4 } else { self.level * 0.97 + peak * 0.03 };
        let beat = peak > MUSIC && peak > self.avg * 1.35 + 0.02 && now.saturating_sub(self.last_beat) >= 280;
        if beat {
            self.last_beat = now;
        }
        self.avg = self.avg * 0.9 + peak * 0.1;
        (self.level, beat)
    }
}

/// Título de janela de vídeo (YouTube, streaming, player).
pub fn is_video(title: &str) -> bool {
    let t = title.to_lowercase();
    const SITES: [&str; 14] = [
        "youtube", "netflix", "prime video", "disney+", "twitch", "globoplay", "max |", "hbo max", "crunchyroll", "vlc media player", "mpc-hc", "star+",
        "apple tv", "paramount+",
    ];
    SITES.iter().any(|s| t.contains(s))
}

/// Título de janela de reunião (Teams, Zoom, Meet).
pub fn is_meeting(title: &str) -> bool {
    let t = title.to_lowercase();
    let teams = t.contains("microsoft teams") && (t.contains("reunião") || t.contains("meeting") || t.contains("chamada") || t.contains("call"));
    teams || t.starts_with("zoom meeting") || t.contains("reunião zoom") || (t.starts_with("meet - ") && t.contains("google")) || t.contains("google meet")
}

/// O que ele fala de um arquivo que você arrastou até ele.
pub fn file_remark(name: &str, pick: f32) -> String {
    let lower = name.to_lowercase();
    let (stem, ext) = match lower.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && e.len() <= 5 => (s.to_string(), e.to_string()),
        _ => (lower.clone(), String::new()),
    };
    let short: String = name.chars().take(32).collect();
    let short = if name.chars().count() > 32 { format!("{short}…") } else { short };
    let versions = ["v2", "v3", "v4", "v5", "final", "definitivo", "agora_vai", "revisado"];
    let n = versions.iter().filter(|v| stem.contains(*v)).count();
    if n >= 2 || stem.contains("final_final") || stem.contains("agora vai") {
        return format!("{short}? sei… 🤨");
    }
    if stem.contains("final") {
        return format!("{short}… final mesmo? 👀");
    }
    if stem.contains("backup") || stem.contains("copia") || stem.contains("cópia") || stem.contains("copy") {
        return format!("{short}: backup do backup? 😅");
    }
    if stem.contains("teste") || stem.contains("test") {
        return format!("{short}: passou nos testes? 🧪");
    }
    let lines: &[&str] = match ext.as_str() {
        "rs" => &["Rust! meu favorito 🦀", "compila de primeira?"],
        "py" => &["Python! cuidado com a indentação 🐍"],
        "js" | "ts" | "tsx" | "jsx" => &["JavaScript… undefined is not a function 😬", "mais um framework?"],
        "pdf" => &["um PDF! vou ler… depois 📄", "PDF de quantas páginas?"],
        "xlsx" | "xls" | "csv" => &["planilha! cadê o PROCV? 📊"],
        "docx" | "doc" => &["documento do Word… tá formatado? 📝"],
        "pptx" | "ppt" => &["slides! quantos são? 🎞️"],
        "png" | "jpg" | "jpeg" | "gif" | "webp" => &["que foto bonita! 📸", "olha que imagem!"],
        "mp4" | "mov" | "mkv" | "avi" => &["um vídeo! tem pipoca? 🍿"],
        "mp3" | "wav" | "flac" => &["música! bora dançar 🎵"],
        "zip" | "rar" | "7z" => &["o que tem nesse zip? 🎁"],
        "exe" | "msi" => &["um .exe?! não me instala nada, hein 😰"],
        "txt" | "md" => &["anotações! posso ler? 👀"],
        "json" | "yaml" | "yml" | "toml" => &["configuração… mexe com cuidado ⚙️"],
        "" => &["uma pasta? o que tem aí dentro? 📁"],
        _ => &["hmm, que arquivo é esse? 🔍"],
    };
    let line = lines[((pick * lines.len() as f32) as usize).min(lines.len() - 1)];
    format!("{short}: {line}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_keys_per_second_over_the_last_seconds() {
        let mut k = Keys::default();
        for i in 0..20 {
            k.press(1, i * 200);
        }
        assert!((k.rate(4000) - 5.0).abs() < 0.3, "{}", k.rate(4000));
        assert_eq!(k.rate(20_000), 0.0);
    }

    #[test]
    fn finds_the_beat_in_a_loud_pulse() {
        let mut ears = Ears::default();
        let mut beats = Vec::new();
        let mut level = 0.0;
        for i in 0..200u64 {
            let t = i * 25;
            // batida a cada 500 ms, fundo baixinho
            let peak = if t % 500 < 25 { 0.8 } else { 0.1 };
            let (l, beat) = ears.hear(peak, t);
            level = l;
            if beat {
                beats.push(t);
            }
        }
        assert!(level > MUSIC);
        assert!(beats.len() >= 8, "{beats:?}");
        assert!(beats.windows(2).all(|w| w[1] - w[0] >= 450), "{beats:?}");
        // silêncio: o nível cai e não bate
        let mut quiet = Ears::default();
        assert!((0..100).all(|i| !quiet.hear(0.0, i * 25).1));
    }

    #[test]
    fn knows_video_and_meeting_windows() {
        assert!(is_video("Lofi hip hop radio - YouTube — Mozilla Firefox"));
        assert!(is_video("Netflix"));
        assert!(!is_video("main.rs - clawd-desktop - Visual Studio Code"));
        assert!(is_meeting("Reunião em \"Geral\" | Microsoft Teams"));
        assert!(is_meeting("Zoom Meeting"));
        assert!(!is_meeting("Chat | Microsoft Teams"));
        let s = Senses { sound: 0.3, meeting: true, ..Default::default() };
        assert!(!s.music(), "em reunião o som não é música");
    }

    #[test]
    fn comments_on_dropped_files() {
        assert!(file_remark("relatorio_final_v3.docx", 0.0).contains("sei…"));
        assert!(file_remark("main.rs", 0.0).contains("Rust"));
        assert!(file_remark("setup.exe", 0.0).contains(".exe"));
        assert!(file_remark("Fotos", 0.0).contains("pasta"));
        let long = file_remark(&"a".repeat(80), 0.5);
        assert!(long.chars().count() < 80);
    }
}
