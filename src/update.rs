//! Atualização pelo próprio app: lê a release mais nova do GitHub e decide se vale trocar.
//! O download e a troca do exe ficam em `win::updater`.

use serde_json::Value;

/// Versão deste exe. A CI grava o nome da release (ex.: "1.3") na hora de compilar;
/// compilado à mão fica "dev" e sempre aceita a release mais nova.
pub const VERSION: &str = match option_env!("CLAWD_VERSION") {
    Some(v) if !v.is_empty() => v,
    _ => "dev",
};

pub const LATEST_URL: &str = "https://api.github.com/repos/Psychovv/clawd-desktop/releases/latest";
pub const ASSET: &str = "clawd.exe";

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub tag: String,
    pub url: String,
    /// SHA-256 do exe, calculado pelo GitHub quando a CI o anexou.
    pub sha256: [u8; 32],
}

/// "sha256:<64 dígitos hexa>" → os 32 bytes.
fn parse_digest(s: &str) -> Option<[u8; 32]> {
    let hex = s.strip_prefix("sha256:")?;
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// Lê a resposta de `releases/latest`: o nome da release, o link e a soma do clawd.exe.
/// Sem a soma não serve: não daria para conferir o download.
pub fn parse_latest(body: &[u8]) -> Option<Release> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let tag = v.get("tag_name")?.as_str()?.trim().to_string();
    let asset = v
        .get("assets")?
        .as_array()?
        .iter()
        .find(|a| a.get("name").and_then(Value::as_str).is_some_and(|n| n.eq_ignore_ascii_case(ASSET)))?;
    let url = asset.get("browser_download_url")?.as_str()?.to_string();
    let sha256 = parse_digest(asset.get("digest")?.as_str()?)?;
    // só baixa do próprio GitHub
    if tag.is_empty() || !url.starts_with("https://github.com/") {
        return None;
    }
    Some(Release { tag, url, sha256 })
}

/// Números da versão: "v1.10.2" → [1, 10, 2]. Sem números: vazio.
fn numbers(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.parse().ok())
        .collect()
}

/// A release `tag` é mais nova que a versão `current`?
pub fn is_newer(tag: &str, current: &str) -> bool {
    let (new, cur) = (numbers(tag), numbers(current));
    if cur.is_empty() {
        // "dev" (compilado à mão): qualquer release serve
        return !new.is_empty() || tag.trim() != current.trim();
    }
    let len = new.len().max(cur.len());
    let pad = |v: &[u64]| (0..len).map(|i| v.get(i).copied().unwrap_or(0)).collect::<Vec<_>>();
    pad(&new) > pad(&cur)
}

/// O arquivo baixado parece mesmo um programa do Windows (e não uma página de erro)?
pub fn looks_like_exe(bytes: &[u8]) -> bool {
    bytes.len() > 100 * 1024 && bytes.starts_with(b"MZ")
}

/// "https://host/caminho?x" → ("host", "/caminho?x"). Só https.
pub fn split_url(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    let (host, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    (!host.is_empty()).then_some((host, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("1.3", "1.2"));
        assert!(is_newer("v1.10", "1.9"));
        assert!(is_newer("1.2.1", "1.2"));
        assert!(!is_newer("1.2", "1.2"));
        assert!(!is_newer("1.2", "1.2.0"));
        assert!(!is_newer("1.1", "1.2"));
        assert!(is_newer("1.0", "dev"));
    }

    #[test]
    fn reads_the_latest_release() {
        let body = r#"{"tag_name":"1.3","assets":[
            {"name":"outro.zip","browser_download_url":"https://github.com/x/y/releases/download/1.3/outro.zip"},
            {"name":"clawd.exe","digest":"sha256:DIGEST","browser_download_url":"https://github.com/Psychovv/clawd-desktop/releases/download/1.3/clawd.exe"}]}"#;
        let with = |digest: &str| parse_latest(body.replace("DIGEST", digest).as_bytes());
        let r = with(&"0f".repeat(32)).unwrap();
        assert_eq!(r.sha256, [15; 32]);
        // soma torta ou faltando: não atualiza
        assert_eq!(with("0f"), None);
        assert_eq!(with(&"zz".repeat(32)), None);
        assert_eq!(parse_latest(body.replace("\"digest\":\"sha256:DIGEST\",", "").as_bytes()), None);
        assert_eq!(r.tag, "1.3");
        assert!(r.url.ends_with("/1.3/clawd.exe"));
        // release ainda sem o exe (a CI não terminou), ou link fora do GitHub: nada
        assert_eq!(parse_latest(br#"{"tag_name":"1.4","assets":[]}"#), None);
        assert_eq!(parse_latest(br#"{"tag_name":"1.4","assets":[{"name":"clawd.exe","digest":"sha256:0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f","browser_download_url":"https://evil.example/clawd.exe"}]}"#), None);
        assert_eq!(parse_latest(b"{\"message\":\"Not Found\"}"), None);
    }

    #[test]
    fn checks_downloads_and_urls() {
        let mut exe = b"MZ".to_vec();
        exe.resize(200 * 1024, 0);
        assert!(looks_like_exe(&exe));
        assert!(!looks_like_exe(b"<html>erro</html>"));
        assert_eq!(split_url("https://api.github.com/repos/a/b"), Some(("api.github.com", "/repos/a/b")));
        assert_eq!(split_url("https://github.com"), Some(("github.com", "/")));
        assert_eq!(split_url("http://github.com/x"), None);
    }
}
