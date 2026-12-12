fn main() {
    let p = "assets/stockfish.exe";
    if !std::path::Path::new(p).exists() {
        assert!(std::env::var("CI").is_err(), "missing {p}");
        std::fs::create_dir_all("assets").unwrap();
        std::fs::write(p, []).unwrap();
    }
    println!("cargo:rerun-if-changed={p}");
}
