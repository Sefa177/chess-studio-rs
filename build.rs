fn main() {
    let p = if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        "assets/stockfish.exe"
    } else {
        "assets/stockfish"
    };
    if !std::path::Path::new(p).exists() {
        assert!(std::env::var("CI").is_err(), "missing {p}");
        std::fs::create_dir_all("assets").unwrap();
        std::fs::write(p, []).unwrap();
    }
    println!("cargo:rerun-if-changed={p}");
}
