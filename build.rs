//! Coloca o ícone do Clawd no .exe (só quando compila para Windows).
fn main() {
    println!("cargo:rerun-if-changed=assets/clawd.rc");
    println!("cargo:rerun-if-changed=assets/clawd.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("assets/clawd.rc", embed_resource::NONE).manifest_optional().unwrap();
    }
}
