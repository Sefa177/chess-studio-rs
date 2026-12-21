#![cfg_attr(windows, windows_subsystem = "windows")]
use eframe::egui::*;
use pgn_reader::{BufferedReader, RawHeader, Skip, Visitor};
use shakmaty::{
    fen::Fen, san::SanPlus, uci::UciMove as Uci, Board, CastlingMode, Chess, Color, EnPassantMode,
    Move, Piece, Position, Role, Square,
};
mod review;
use review::{
    classify_move, game_accuracy, material_value, opening_for_game, win_pct,
    MoveScore, CLASS_COUNT, REVIEW_CONFIG,
};
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    str::FromStr,
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc::{channel, Receiver, Sender},
        Arc,
    },
};

#[cfg(windows)]
const SF: &[u8] = include_bytes!("../assets/stockfish.exe");
#[cfg(unix)]
const SF: &[u8] = include_bytes!("../assets/stockfish");
const CLS: [(&str, Color32, &str); CLASS_COUNT] = [
    ("!!", Color32::from_rgb(27, 172, 166), "Brilliant"),
    ("!", Color32::from_rgb(92, 139, 176), "Great"),
    ("★", Color32::from_rgb(150, 188, 75), "Best"),
    ("👍", Color32::from_rgb(150, 188, 75), "Excellent"),
    ("✓", Color32::from_rgb(165, 183, 135), "Good"),
    ("📖", Color32::from_rgb(168, 136, 101), "Book"),
    ("?!", Color32::from_rgb(247, 198, 49), "Inaccuracy"),
    ("✗", Color32::from_rgb(238, 107, 85), "Miss"),
    ("?", Color32::from_rgb(229, 143, 42), "Mistake"),
    ("??", Color32::from_rgb(202, 52, 49), "Blunder"),
    ("!?", Color32::from_rgb(150, 100, 200), "Tricky"),
];
const LIGHT: Color32 = Color32::from_rgb(238, 238, 210);
const DARK: Color32 = Color32::from_rgb(118, 150, 86);

// ---------- chess maths ----------
fn game_rating(accuracy: f64) -> i32 {
    let score = accuracy.clamp(0.0, 100.0) / 100.0;
    let rating = if score == 0.0 {
        100.0
    } else if score == 1.0 {
        3000.0
    } else {
        1000.0 + 400.0 * (score / (1.0 - score)).log10()
    };
    rating
        .round()
        .clamp(100.0, 3000.0) as i32
}
fn mat(b: &Board, c: Color) -> i32 {
    Role::ALL
        .iter()
        .map(|&r| {
            if r == Role::King {
                0
            } else {
                material_value(r) * (b.by_color(c) & b.by_role(r)).count() as i32
            }
        })
        .sum()
}
fn caps(b: &Board, c: Color) -> Vec<Role> {
    let mut v = vec![];
    for (r, n) in [
        (Role::Queen, 1),
        (Role::Rook, 2),
        (Role::Bishop, 2),
        (Role::Knight, 2),
        (Role::Pawn, 8),
    ] {
        for _ in (b.by_color(c) & b.by_role(r)).count()..n {
            v.push(r)
        }
    }
    v
}
fn ft(m: &Move) -> (Square, Square, Option<Role>) {
    match m.to_uci(CastlingMode::Standard) {
        Uci::Normal {
            from,
            to,
            promotion,
        } => (from, to, promotion),
        _ => unreachable!(),
    }
}
fn us(m: &Move) -> String {
    m.to_uci(CastlingMode::Standard).to_string()
}
/// Repetition key: board, turn, castling, en passant.
fn key(p: &Chess) -> String {
    fen(p)
        .rsplitn(3, ' ')
        .last()
        .map(String::from)
        .unwrap_or_default()
}
fn fen(p: &Chess) -> String {
    Fen::from_position(p.clone(), EnPassantMode::Legal).to_string()
}
fn etext(cp: i32, m: Option<i32>) -> String {
    match m {
        Some(0) => "#".into(),
        Some(m) => format!("{}M{}", if m < 0 { "-" } else { "" }, m.abs()),
        None => format!("{:+.1}", cp as f32 / 100.),
    }
}
fn kind(a: &Chess, m: &Move, b: &Chess) -> usize {
    let _ = a;
    if b.is_game_over() {
        4
    } else if b.is_check() {
        2
    } else if m.is_castle() {
        3
    } else if m.is_capture() {
        1
    } else {
        0
    }
}

// ---------- sound ----------
fn synth(k: usize) -> Vec<f32> {
    let sr = 44100.;
    let p: &[(f32, f32, f32, f32)] = match k {
        // start, freq (0 = noise), duration, gain
        0 => &[(0., 180., 0.09, 1.), (0., 0., 0.03, 0.8)],
        1 => &[(0., 140., 0.14, 1.), (0., 0., 0.08, 1.2)],
        2 => &[
            (0., 180., 0.09, 0.9),
            (0., 0., 0.03, 0.7),
            (0.06, 880., 0.14, 0.6),
            (0.15, 1318., 0.2, 0.5),
        ],
        3 => &[
            (0., 180., 0.09, 1.),
            (0., 0., 0.03, 0.8),
            (0.12, 180., 0.09, 1.),
            (0.12, 0., 0.03, 0.8),
        ],
        _ => &[
            (0., 523., 0.55, 0.8),
            (0.12, 659., 0.55, 0.8),
            (0.24, 784., 0.55, 0.8),
            (0.36, 1047., 0.7, 0.9),
        ],
    };
    let mut b = vec![
        0f32;
        p.iter()
            .map(|x| ((x.0 + x.2) * sr) as usize + 1)
            .max()
            .unwrap()
    ];
    let mut s = 1u32;
    for &(t0, f, d, g) in p {
        let (m, o) = ((d * sr) as usize, (t0 * sr) as usize);
        for i in 0..m {
            let t = i as f32 / sr;
            let v = if f > 0. {
                (std::f32::consts::TAU * f * t).sin()
                    + 0.35 * (2.0 * std::f32::consts::TAU * f * t).sin()
            } else {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                (s >> 16) as f32 / 32768. - 1.
            };
            b[o + i] += v * g * 0.3 * (-7. * i as f32 / m as f32).exp();
        }
    }
    b
}

// ---------- UCI engine thread ----------
#[derive(Clone, Default)]
struct An {
    cp: i32,
    mate: Option<i32>,
    best: Option<String>,
    cp2: Option<i32>,
}
enum Job {
    Start(Option<PathBuf>),
    Eval(u64, String),
    Play(u64, String, i32),
    Review(u64, Vec<String>, u64),
    Quit,
}
enum Ev {
    Ready(String),
    Eval(u64, An),
    Move(u64, String),
    An(u64, usize, An),
    Err(String),
}

struct Eng {
    c: Child,
    i: ChildStdin,
    o: BufReader<ChildStdout>,
}
impl Eng {
    fn new(p: &PathBuf) -> std::io::Result<Self> {
        let mut cmd = Command::new(p);
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut c = cmd.spawn()?;
        let (i, o) = (
            c.stdin.take().unwrap(),
            BufReader::new(c.stdout.take().unwrap()),
        );
        Ok(Self { c, i, o })
    }
    fn tx(&mut self, s: &str) {
        let _ = writeln!(self.i, "{s}");
        let _ = self.i.flush();
    }
    fn wait(&mut self, pre: &str, mut f: impl FnMut(&str)) -> bool {
        let mut l = String::new();
        loop {
            l.clear();
            if self.o.read_line(&mut l).unwrap_or(0) == 0 {
                return false;
            }
            f(l.trim());
            if l.trim().starts_with(pre) {
                return true;
            }
        }
    }
    fn analyse(&mut self, fen: &str, mpv: u32, limit: &str) -> Option<An> {
        let pos: Chess = Fen::from_ascii(fen.as_bytes())
            .ok()?
            .into_position(CastlingMode::Standard)
            .ok()?;
        if pos.is_game_over() {
            let m = pos.is_checkmate();
            return Some(An {
                cp: if m {
                    if pos.turn() == Color::White {
                        -10000
                    } else {
                        10000
                    }
                } else {
                    0
                },
                mate: m.then_some(0),
                ..Default::default()
            });
        }
        let sg = if pos.turn() == Color::White { 1 } else { -1 };
        for c in [
            "setoption name UCI_LimitStrength value false".to_string(),
            format!("setoption name MultiPV value {mpv}"),
            format!("position fen {fen}"),
            format!("go {limit}"),
        ] {
            self.tx(&c)
        }
        let (mut r, mut pv) = ([None::<(i32, Option<i32>)>; 3], None::<String>);
        self.wait("bestmove", |t| {
            let w: Vec<&str> = t.split_whitespace().collect();
            let g = |k: &str| w.iter().position(|x| *x == k);
            // bound lines (aborted aspiration window) are not exact scores
            if w.contains(&"lowerbound") || w.contains(&"upperbound") {
                return;
            }
            if let (Some(&"info"), Some(s)) = (w.first(), g("score")) {
                let k = g("multipv")
                    .map_or(1, |i| w[i + 1].parse().unwrap_or(1usize))
                    .clamp(1, 3)
                    - 1;
                let v: i32 = w[s + 2].parse().unwrap_or(0);
                r[k] = Some(if w[s + 1] == "mate" {
                    (
                        sg * if v > 0 { 10000 - v } else { -10000 - v },
                        Some(sg * v),
                    )
                } else {
                    (sg * v, None)
                });
                if k == 0 {
                    pv = g("pv").and_then(|i| w.get(i + 1)).map(|s| s.to_string())
                }
            }
        });
        let a = r[0]?;
        Some(An {
            cp: a.0,
            mate: a.1,
            best: pv,
            cp2: r[1].map(|x| x.0),
        })
    }
}
impl Drop for Eng {
    fn drop(&mut self) {
        self.tx("quit");
        let _ = self.c.kill();
        let _ = self.c.wait();
    }
}

fn bundled_engine() -> std::io::Result<PathBuf> {
    let f = std::env::temp_dir().join(if cfg!(windows) {
        "chess_studio_sf.exe"
    } else {
        "chess_studio_sf"
    });
    if std::fs::metadata(&f).map_or(true, |m| m.len() != SF.len() as u64) {
        std::fs::write(&f, SF)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(&f)?.permissions();
        permissions.set_mode(0o700);
        std::fs::set_permissions(&f, permissions)?;
    }
    Ok(f)
}

fn engine_thread(rx: Receiver<Job>, tx: Sender<Ev>, g: Arc<AtomicU64>, ctx: Context) {
    let mut e: Option<Eng> = None;
    let send = |ev| {
        let _ = tx.send(ev);
        ctx.request_repaint();
    };
    while let Ok(j) = rx.recv() {
        match j {
            Job::Quit => break,
            Job::Start(p) => match p.map_or_else(bundled_engine, Ok).and_then(|p| Eng::new(&p)) {
                Ok(mut n) => {
                    let mut name = String::from("Stockfish");
                    n.tx("uci");
                    n.wait("uciok", |t| {
                        if let Some(x) = t.strip_prefix("id name ") {
                            name = x.into()
                        }
                    });
                    n.tx(&format!(
                        "setoption name Threads value {}",
                        std::thread::available_parallelism().map_or(1, |n| n.get().min(4))
                    ));
                    n.tx("setoption name Hash value 128");
                    n.tx("isready");
                    n.wait("readyok", |_| ());
                    e = Some(n);
                    send(Ev::Ready(name));
                }
                Err(x) => send(Ev::Err(format!("Engine: {x}"))),
            },
            j => {
                let Some(n) = e.as_mut() else { continue };
                match j {
                    Job::Eval(gn, f) if gn == g.load(Relaxed) => match n.analyse(&f, 1, "depth 18 movetime 1000") {
                        Some(a) => send(Ev::Eval(gn, a)),
                        None => send(Ev::Err("Engine stopped".into())),
                    },
                    Job::Play(gn, f, elo) if gn == g.load(Relaxed) => {
                        for c in [
                            "setoption name UCI_LimitStrength value true".to_string(),
                            format!("setoption name UCI_Elo value {elo}"),
                            "setoption name MultiPV value 1".into(),
                            format!("position fen {f}"),
                            "go movetime 1000".into(),
                        ] {
                            n.tx(&c)
                        }
                        let mut m = None;
                        n.wait("bestmove", |t| {
                            if t.starts_with("bestmove") {
                                m = t.split(' ').nth(1).map(String::from)
                            }
                        });
                        match m {
                            Some(m) => send(Ev::Move(gn, m)),
                            None => send(Ev::Err("Engine stopped".into())),
                        }
                    }
                    Job::Review(gn, fens, nodes) => {
                        for (i, f) in fens.iter().enumerate() {
                            if gn != g.load(Relaxed) {
                                break;
                            }
                            match n.analyse(f, REVIEW_CONFIG.multipv, &format!("nodes {nodes}"))
                            {
                                Some(a) => send(Ev::An(gn, i, a)),
                                None => {
                                    send(Ev::Err("Engine stopped".into()));
                                    break;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

// ---------- games ----------
const IMMORTAL_PGN: &[u8] = include_bytes!("immortal.pgn");
// Pre-computed Stockfish 19 analysis, one line per position: "cp mate best cp2" (White's view, "-" = none).
const IMMORTAL_EVAL: &str = include_str!("immortal.eval");

fn immortal_eval() -> Vec<An> {
    IMMORTAL_EVAL
        .lines()
        .map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            An {
                cp: w[0].parse().unwrap(),
                mate: w[1].parse().ok(),
                best: (w[2] != "-").then(|| w[2].into()),
                cp2: w[3].parse().ok(),
            }
        })
        .collect()
}

/// Main line of the first game; empty move list if nothing is playable.
fn read_pgn(d: &[u8]) -> (Vec<Chess>, Vec<Move>) {
    struct V(Vec<Chess>, Vec<Move>, bool); // positions, moves, bad FEN
    impl Visitor for V {
        type Result = ();
        fn header(&mut self, key: &[u8], value: RawHeader<'_>) {
            if key != b"FEN" {
                return;
            }
            match Fen::from_ascii(&value.decode())
                .ok()
                .and_then(|f| f.into_position(CastlingMode::Standard).ok())
            {
                Some(p) => self.0[0] = p,
                None => self.2 = true,
            }
        }
        fn begin_variation(&mut self) -> Skip {
            Skip(true)
        }
        fn san(&mut self, s: SanPlus) {
            if let Ok(m) = s.san.to_move(self.0.last().unwrap()) {
                if let Ok(n) = self.0.last().unwrap().clone().play(&m) {
                    self.0.push(n);
                    self.1.push(m);
                }
            }
        }
        fn end_game(&mut self) {}
    }
    let mut v = V(vec![Chess::default()], vec![], false);
    let _ = BufferedReader::new_cursor(d).read_game(&mut v);
    if v.2 {
        v.1.clear()
    } // never replay a custom game from the normal setup
    (v.0, v.1)
}

/// Today (UTC) as PGN "YYYY.MM.DD".
fn today() -> String {
    // days since 1970 -> civil date (Howard Hinnant's algorithm)
    let z = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86400)
        + 719468;
    let doe = z % 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!(
        "{}.{:02}.{:02}",
        yoe + z / 146097 * 400 + u64::from(m <= 2),
        m,
        doy - (153 * mp + 2) / 5 + 1
    )
}

/// `elo`: White's and Black's engine strength; `None` = human.
fn to_pgn(
    start: &Chess,
    sans: &[String],
    result: &str,
    elo: [Option<i32>; 2],
    date: &str,
) -> String {
    let [w, b] = elo.map(|e| if e.is_some() { "Stockfish" } else { "Player" });
    let ev = if elo.iter().all(Option::is_some) {
        "Stockfish Duel"
    } else {
        "Play vs Stockfish"
    };
    let mut s = format!("[Event \"{ev}\"]\n[Site \"Chess Studio\"]\n[Date \"{date}\"]\n[Round \"-\"]\n[White \"{w}\"]\n[Black \"{b}\"]\n[Result \"{result}\"]\n");
    for (tag, e) in [("WhiteElo", elo[0]), ("BlackElo", elo[1])] {
        if let Some(e) = e {
            s += &format!("[{tag} \"{e}\"]\n");
        }
    }
    if *start != Chess::default() {
        s += &format!("[SetUp \"1\"]\n[FEN \"{}\"]\n", fen(start));
    }
    s += "\n";
    let (mut n, mut white) = (start.fullmoves().get(), start.turn() == Color::White);
    for (i, san) in sans.iter().enumerate() {
        if white {
            s += &format!("{n}. ");
        } else if i == 0 {
            s += &format!("{n}... ");
        }
        s += san;
        s += " ";
        if !white {
            n += 1
        }
        white = !white;
    }
    s + result + "\n"
}

/// Plies to keep so that it is `me` to move again; `None` if `me` has not moved yet.
fn takeback(boards: &[Chess], me: Color) -> Option<usize> {
    boards[..boards.len() - 1]
        .iter()
        .rposition(|p| p.turn() == me)
}

/// First Miss/Mistake/Blunder at or after `from`, wrapping around.
fn next_mistake(cls: &[Option<usize>], from: usize) -> Option<usize> {
    (from..cls.len())
        .chain(0..from.min(cls.len()))
        .find(|&i| cls[i].is_some_and(|c| (7..=9).contains(&c)))
}

// ---------- UI ----------
fn glyph(r: Role) -> char {
    match r {
        Role::King => '♚',
        Role::Queen => '♛',
        Role::Rook => '♜',
        Role::Bishop => '♝',
        Role::Knight => '♞',
        Role::Pawn => '♟',
    }
}
fn pf(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("pc".into()))
}
fn piece(p: &Painter, c: Pos2, s: f32, pc: Piece) {
    let (fi, ed) = if pc.color == Color::White {
        (Color32::WHITE, Color32::BLACK)
    } else {
        (Color32::from_gray(40), Color32::from_gray(225))
    };
    for (x, y) in [
        (-1.5, 0.),
        (1.5, 0.),
        (0., -1.5),
        (0., 1.5),
        (-1., -1.),
        (1., 1.),
        (-1., 1.),
        (1., -1.),
    ] {
        p.text(
            c + vec2(x, y),
            Align2::CENTER_CENTER,
            glyph(pc.role),
            pf(s),
            ed,
        );
    }
    p.text(c, Align2::CENTER_CENTER, glyph(pc.role), pf(s), fi);
}
fn cfgp() -> PathBuf {
    PathBuf::from(
        std::env::var("APPDATA")
            .or_else(|_| std::env::var("HOME"))
            .unwrap_or(".".into()),
    )
    .join("chess_studio.cfg")
}

struct App {
    tx: Sender<Job>,
    rx: Receiver<Ev>,
    g: Arc<AtomicU64>,
    th: Option<std::thread::JoinHandle<()>>,
    gen: u64,
    ready: bool,
    loading: bool,
    thinking: bool,
    ename: String,
    err: String,
    note: String,
    elo: i32,
    elo_b: i32,
    duel: bool,
    draw: bool,
    white: bool,
    mute: bool,
    hint: bool,
    flip: bool,
    sc: bool,
    boards: Vec<Chess>,
    mv: Vec<Move>,
    sans: Vec<String>,
    eval: Option<(i32, Option<i32>)>,
    ebest: Option<String>,
    sel: Option<Square>,
    drag: bool,
    promo: Option<(Square, Square)>,
    bar: f32,
    fen_dlg: Option<String>,
    rev: bool,
    an: Vec<Option<An>>,
    cls: Vec<Option<usize>>,
    acc: Vec<Option<f64>>,
    ply: usize,
    arrow2: bool,
    prog: usize,
    resigned: bool,
    game_pgn: String,
    light: bool,
    quiz: bool,
    deep: bool,
    review_cancelled: bool,
    snd: Option<(rodio::OutputStream, rodio::OutputStreamHandle)>,
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        let mut fo = FontDefinitions::default();
        let mut v = fo.families[&FontFamily::Proportional].clone();
        for p in [
            "C:\\Windows\\Fonts\\seguisym.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
        ] {
            if let Ok(d) = std::fs::read(p) {
                fo.font_data.insert("sym".into(), FontData::from_owned(d));
                v.insert(0, "sym".into());
                break;
            }
        }
        fo.families.insert(FontFamily::Name("pc".into()), v);
        cc.egui_ctx.set_fonts(fo);
        let (tx, jrx) = channel();
        let (etx, rx) = channel();
        let g = Arc::new(AtomicU64::new(0));
        let (g2, ctx) = (g.clone(), cc.egui_ctx.clone());
        let th = std::thread::spawn(move || engine_thread(jrx, etx, g2, ctx));
        let s = std::fs::read_to_string(cfgp()).unwrap_or_default();
        let v: Vec<&str> = s.split(',').collect();
        let light = v.get(3) == Some(&"l");
        // always set it: otherwise the OS theme (e.g. light Windows) wins
        cc.egui_ctx
            .set_theme(if light { Theme::Light } else { Theme::Dark });
        let mut a = Self {
            light,
            tx,
            rx,
            g,
            th: Some(th),
            gen: 0,
            ready: false,
            loading: false,
            thinking: false,
            ename: String::new(),
            err: String::new(),
            note: String::new(),
            elo: v
                .first()
                .and_then(|x| x.parse().ok())
                .unwrap_or(1500)
                .clamp(1320, 3190),
            elo_b: 3100,
            duel: false,
            draw: false,
            white: v.get(1) != Some(&"b"),
            mute: v.get(2) == Some(&"m"),
            hint: false,
            flip: false,
            sc: false,
            boards: vec![],
            mv: vec![],
            sans: vec![],
            eval: None,
            ebest: None,
            sel: None,
            drag: false,
            promo: None,
            bar: 50.,
            fen_dlg: None,
            rev: false,
            an: vec![],
            cls: vec![],
            acc: vec![],
            ply: 0,
            arrow2: false,
            prog: 0,
            resigned: false,
            game_pgn: String::new(),
            quiz: false,
            deep: v.get(4) == Some(&"deep"),
            review_cancelled: false,
            snd: rodio::OutputStream::try_default().ok(),
        };
        a.new_game(Chess::default());
        a.start(None);
        a
    }
    fn my(&self) -> Color {
        if self.white {
            Color::White
        } else {
            Color::Black
        }
    }
    fn elo_now(&self) -> i32 {
        if self.duel && self.cur().turn() == Color::Black {
            self.elo_b
        } else {
            self.elo
        }
    }
    fn over(&self) -> bool {
        self.boards.last().unwrap().is_game_over() || self.draw
    }
    fn cur(&self) -> &Chess {
        if self.rev {
            &self.boards[self.ply]
        } else {
            self.boards.last().unwrap()
        }
    }
    fn bump(&mut self) {
        self.gen += 1;
        self.g.store(self.gen, Relaxed);
        self.thinking = false
    }
    fn start(&mut self, p: Option<PathBuf>) {
        if p.is_none() && SF.is_empty() {
            self.err = "No bundled engine in this build - select a Stockfish executable".into();
            return;
        }
        self.bump();
        self.ready = false;
        self.loading = true;
        self.err.clear();
        let _ = self.tx.send(Job::Start(p));
    }
    fn play(&self, k: usize) {
        if let (false, Some((_, h))) = (self.mute, &self.snd) {
            let _ = h.play_raw(rodio::buffer::SamplesBuffer::new(1, 44100, synth(k)));
        }
    }
    fn kick(&mut self) {
        if !self.ready || self.rev || self.resigned {
            return;
        }
        let f = fen(self.cur());
        if self.duel {
            let _ = self.tx.send(Job::Eval(self.gen, f.clone()));
        } // duel: eval first, so the bar matches the position
        if !self.thinking && (self.duel || self.cur().turn() != self.my()) && !self.over() {
            self.thinking = true;
            let _ = self.tx.send(Job::Play(self.gen, f.clone(), self.elo_now()));
        }
        if !self.duel {
            let _ = self.tx.send(Job::Eval(self.gen, f));
        }
    }
    fn new_game(&mut self, p: Chess) {
        self.bump();
        (self.rev, self.quiz) = (false, false);
        (self.boards, self.mv, self.sans, self.an, self.cls, self.acc) =
            (vec![p], vec![], vec![], vec![], vec![], vec![]);
        (
            self.sel, self.promo, self.drag, self.eval, self.ebest, self.flip,
        ) = (None, None, false, None, None, !self.white);
        (self.resigned, self.draw, self.err, self.note) =
            (false, false, String::new(), String::new());
        self.game_pgn.clear();
        self.kick();
    }
    fn ended(&self) -> bool {
        !self.rev && (self.resigned || self.over())
    }
    fn resign(&mut self) {
        if self.rev || self.ended() {
            return;
        }
        self.bump();
        (self.resigned, self.sel, self.promo, self.drag, self.ebest) =
            (true, None, None, false, None);
        self.play(4);
        self.finish();
    }
    /// Keeps the PGN of the game just played, so it survives switching to review.
    fn finish(&mut self) {
        if self.mv.is_empty() || !self.ended() {
            return;
        }
        let p = self.boards.last().unwrap();
        let winner = if self.resigned {
            Some(!self.my())
        } else if p.is_checkmate() {
            Some(!p.turn())
        } else {
            None
        };
        let result = match winner {
            Some(Color::White) => "1-0",
            Some(Color::Black) => "0-1",
            None => "1/2-1/2",
        };
        let elo = if self.duel {
            [Some(self.elo), Some(self.elo_b)]
        } else if self.white {
            [None, Some(self.elo)]
        } else {
            [Some(self.elo), None]
        };
        self.game_pgn = to_pgn(&self.boards[0], &self.sans, result, elo, &today());
    }
    fn review_game(&mut self) {
        if self.mv.is_empty() {
            self.err = "No moves to review".into();
            return;
        }
        self.bump();
        (self.rev, self.ply, self.sel, self.promo, self.drag, self.sc) =
            (true, 0, None, None, false, true);
        (self.quiz, self.review_cancelled) = (false, false);
        (self.an, self.cls, self.acc, self.prog) = (
            vec![None; self.boards.len()],
            vec![None; self.mv.len()],
            vec![None; self.mv.len()],
            0,
        );
        self.err.clear();
        self.note.clear();
        self.review();
    }
    fn load_fen(&mut self, s: &str) {
        match Fen::from_ascii(s.trim().as_bytes())
            .ok()
            .and_then(|f| f.into_position::<Chess>(CastlingMode::Standard).ok())
        {
            Some(p) => {
                self.white = p.turn() == Color::White;
                self.new_game(p);
                self.note = "FEN loaded".into();
            }
            None => self.err = "Invalid or illegal FEN".into(),
        }
    }
    fn undo(&mut self) {
        let Some(n) = takeback(&self.boards, self.my()) else {
            return;
        };
        self.bump();
        self.boards.truncate(n + 1);
        self.mv.truncate(n);
        self.sans.truncate(n);
        (
            self.sel,
            self.promo,
            self.drag,
            self.ebest,
            self.resigned,
            self.draw,
            self.sc,
        ) = (None, None, false, None, false, false, true);
        self.game_pgn.clear();
        self.kick();
    }
    fn play_from_here(&mut self) {
        let p = self.cur().clone();
        (self.duel, self.white) = (false, p.turn() == Color::White);
        self.new_game(p);
    }
    fn retry_mistake(&mut self) {
        // while a puzzle is open, the button skips to the next one
        let Some(i) = next_mistake(&self.cls, self.ply + usize::from(self.quiz)) else {
            return;
        };
        (
            self.ply, self.quiz, self.sel, self.promo, self.drag, self.sc,
        ) = (i, true, None, None, false, true);
        self.flip = self.boards[i].turn() == Color::Black;
        self.note = format!("You played {}. Find the best move.", self.sans[i]);
    }
    fn guess(&mut self, m: Move) {
        self.sel = None;
        if self.an[self.ply].as_ref().and_then(|a| a.best.as_deref()) == Some(us(&m).as_str()) {
            self.quiz = false;
            self.note = "Correct!".into();
        } else {
            self.note = "Not the best move, try again.".into();
        }
    }
    fn load_text(&mut self, s: &str) {
        if Fen::from_ascii(s.trim().as_bytes()).is_ok() {
            return self.load_fen(s);
        }
        if self.open_pgn(s.trim().as_bytes()) {
            self.review()
        }
    }
    fn push_move(&mut self, m: Move) {
        if self.rev {
            return self.guess(m);
        }
        let p = self.cur().clone();
        let Ok(n) = p.clone().play(&m) else { return };
        self.sans
            .push(SanPlus::from_move(p.clone(), &m).to_string());
        self.play(kind(&p, &m, &n));
        self.boards.push(n);
        self.mv.push(m);
        let l = self.boards.last().unwrap();
        let k = key(l);
        self.draw = l.halfmoves() >= 100 || self.boards.iter().filter(|x| key(x) == k).count() >= 3;
        (self.sel, self.thinking, self.ebest, self.sc) = (None, false, None, true);
        self.finish();
        self.kick();
    }
    fn try_move(&mut self, f: Square, t: Square) {
        let ms: Vec<Move> = self
            .cur()
            .legal_moves()
            .iter()
            .filter(|m| {
                let x = ft(m);
                x.0 == f && x.1 == t
            })
            .cloned()
            .collect();
        match ms.len() {
            0 => {}
            1 => self.push_move(ms[0].clone()),
            _ => self.promo = Some((f, t)),
        }
    }
    fn tg(&self, s: Square) -> Vec<Square> {
        self.cur()
            .legal_moves()
            .iter()
            .map(ft)
            .filter(|x| x.0 == s)
            .map(|x| x.1)
            .collect()
    }
    fn own(&self, s: Square) -> bool {
        self.cur().board().color_at(s) == Some(self.cur().turn())
    }
    fn toggle_arrow(&mut self) {
        if self.rev {
            self.arrow2 = !self.arrow2
        } else {
            self.hint = !self.hint
        }
    }

    fn load_pgn(&mut self, path: PathBuf) {
        let Ok(d) = std::fs::read(&path) else {
            self.err = "Cannot read file".into();
            return;
        };
        if self.open_pgn(&d) {
            self.review()
        }
    }
    /// Puts the game on the board in review mode, without analysis.
    fn open_pgn(&mut self, d: &[u8]) -> bool {
        let (boards, mv) = read_pgn(d);
        if mv.is_empty() {
            self.err = "No playable game found in PGN".into();
            return false;
        }
        self.bump();
        self.sans = (0..mv.len())
            .map(|i| SanPlus::from_move(boards[i].clone(), &mv[i]).to_string())
            .collect();
        (
            self.boards,
            self.mv,
            self.rev,
            self.ply,
            self.flip,
            self.sel,
            self.promo,
            self.sc,
        ) = (boards, mv, true, 0, false, None, None, true);
        (self.an, self.cls, self.acc, self.prog) = (
            vec![None; self.boards.len()],
            vec![None; self.mv.len()],
            vec![None; self.mv.len()],
            0,
        );
        self.err.clear();
        self.note.clear();
        self.game_pgn.clear();
        self.quiz = false;
        self.review_cancelled = false;
        true
    }
    fn load_immortal(&mut self) {
        if !self.open_pgn(IMMORTAL_PGN) {
            return;
        }
        self.an = immortal_eval().into_iter().map(Some).collect();
        for i in 0..self.mv.len() {
            self.classify(i)
        }
        self.prog = self.boards.len();
        self.note = "SefaBurnaz1082 vs Azami - 1-0".into();
    }
    fn review(&mut self) {
        if !self.ready {
            self.err = "Analysis starts once Stockfish is loaded".into();
            return;
        }
        self.prog = 0;
        self.review_cancelled = false;
        let nodes = if self.deep {
            REVIEW_CONFIG.deep_nodes
        } else {
            REVIEW_CONFIG.quick_nodes
        };
        let _ = self.tx.send(Job::Review(
            self.gen,
            self.boards.iter().map(fen).collect(),
            nodes,
        ));
    }
    fn cancel_review(&mut self) {
        self.bump();
        self.review_cancelled = true;
        self.note = "Analysis cancelled".into();
    }
    fn classify(&mut self, i: usize) {
        let (Some(a), Some(b)) = (
            self.an.get(i).and_then(Option::as_ref),
            self.an.get(i + 1).and_then(Option::as_ref),
        ) else {
            return;
        };
        let classified = classify_move(
            &self.boards[i],
            &self.mv[i],
            &self.boards[i + 1],
            i.checked_sub(1).map(|j| &self.mv[j]),
            MoveScore {
                before_cp: a.cp,
                after_cp: b.cp,
                second_best_cp: a.cp2,
                best_uci: a.best.as_deref(),
                previous_class: i.checked_sub(1).and_then(|j| self.cls[j]),
            },
        );
        (self.acc[i], self.cls[i]) = (Some(classified.accuracy), Some(classified.class));
    }
    /// Win-chance graph; click or drag to jump to a move.
    fn graph(&mut self, ui: &mut Ui) {
        let (r, resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), 70.), Sense::click_and_drag());
        let n = (self.boards.len() - 1).max(1);
        let x = |k: usize| r.min.x + r.width() * k as f32 / n as f32;
        let p = ui.painter_at(r);
        p.rect_filled(r, 3., Color32::from_rgb(64, 61, 57));
        let pts: Vec<(f32, f32)> = self
            .an
            .iter()
            .enumerate()
            .filter_map(|(k, a)| {
                a.as_ref().map(|a| {
                    (
                        x(k),
                        r.max.y - r.height() * win_pct(a.cp as f64) as f32 / 100.,
                    )
                })
            })
            .collect();
        for w in pts.windows(2) {
            p.add(Shape::convex_polygon(
                vec![
                    pos2(w[0].0, r.max.y),
                    pos2(w[0].0, w[0].1),
                    pos2(w[1].0, w[1].1),
                    pos2(w[1].0, r.max.y),
                ],
                Color32::from_gray(240),
                Stroke::NONE,
            ));
        }
        for (i, class) in self.cls.iter().enumerate() {
            if let Some(c) = *class {
                if (6..=9).contains(&c) {
                    if let Some(a) = self.an.get(i + 1).and_then(Option::as_ref) {
                        p.circle_filled(
                            pos2(
                                x(i + 1),
                                r.max.y - r.height() * win_pct(a.cp as f64) as f32 / 100.,
                            ),
                            4.,
                            CLS[c].1,
                        );
                    }
                }
            }
        }
        p.hline(
            r.x_range(),
            r.center().y,
            Stroke::new(1.0_f32, Color32::from_gray(120)),
        );
        p.vline(
            x(self.ply),
            r.y_range(),
            Stroke::new(2.0_f32, Color32::from_rgb(246, 200, 50)),
        );
        if resp.clicked() || resp.dragged() {
            if let Some(q) = resp.interact_pointer_pos() {
                self.set_ply(
                    (((q.x - r.min.x) / r.width()).clamp(0., 1.) * n as f32).round() as usize,
                )
            }
        }
    }
    fn accu(&self, c: Color) -> Option<f64> {
        let wins: Vec<f64> = self
            .an
            .iter()
            .map_while(|a| a.as_ref().map(|a| win_pct(f64::from(a.cp))))
            .collect();
        game_accuracy(
            &wins,
            &self.acc,
            self.boards[0].turn() == Color::White,
            c == Color::White,
        )
    }
    fn set_ply(&mut self, n: usize) {
        let n = n.min(self.mv.len());
        if n != self.ply {
            if self.quiz || self.note == "Correct!" {
                self.note.clear()
            }
            (
                self.ply, self.sc, self.quiz, self.sel, self.promo, self.drag,
            ) = (n, true, false, None, None, false);
            if n > 0 {
                self.play(kind(&self.boards[n - 1], &self.mv[n - 1], &self.boards[n]))
            }
        }
    }
    fn best_san(&self, i: usize) -> String {
        self.an[i]
            .as_ref()
            .and_then(|a| a.best.as_ref())
            .and_then(|u| Uci::from_str(u).ok())
            .and_then(|u| u.to_move(&self.boards[i]).ok())
            .map_or(String::new(), |m| {
                SanPlus::from_move(self.boards[i].clone(), &m).to_string()
            })
    }
    fn poll(&mut self) {
        while let Ok(e) = self.rx.try_recv() {
            match e {
                Ev::Ready(n) => {
                    (self.ready, self.loading, self.ename) = (true, false, n);
                    if self.rev && self.prog < self.boards.len() && !self.review_cancelled {
                        self.review()
                    } else {
                        self.kick()
                    }
                }
                Ev::Err(s) => {
                    (self.err, self.loading, self.thinking, self.ready) = (s, false, false, false)
                }
                Ev::Eval(g, a) if g == self.gen && !self.rev => {
                    (self.eval, self.ebest) = (Some((a.cp, a.mate)), a.best)
                }
                Ev::Move(g, m) if g == self.gen && !self.rev => {
                    self.thinking = false;
                    if let Some(m) = Uci::from_str(&m)
                        .ok()
                        .and_then(|u| u.to_move(self.cur()).ok())
                    {
                        self.push_move(m)
                    }
                }
                Ev::An(g, i, a) if g == self.gen && self.rev => {
                    self.an[i] = Some(a);
                    self.prog = i + 1;
                    if i > 0 {
                        self.classify(i - 1)
                    }
                }
                _ => {}
            }
        }
    }
    fn ev(&self) -> Option<(i32, Option<i32>)> {
        if self.rev {
            self.an[self.ply].as_ref().map(|a| (a.cp, a.mate))
        } else {
            self.eval
        }
    }
    fn status(&self) -> String {
        let p = self.cur();
        let s = if self.rev {
            format!("Review - move {}/{}", self.ply, self.mv.len())
        } else if self.resigned {
            format!(
                "You resigned - {} wins",
                if self.white { "Black" } else { "White" }
            )
        } else if p.is_checkmate() {
            format!(
                "Checkmate - {} wins",
                if p.turn() == Color::White {
                    "Black"
                } else {
                    "White"
                }
            )
        } else if self.over() {
            "Draw".into()
        } else if !self.ready {
            if self.loading {
                "Loading Stockfish...".into()
            } else {
                "Select the Stockfish executable to play".into()
            }
        } else if self.thinking {
            if self.duel {
                format!(
                    "{} ({}) is thinking...",
                    if p.turn() == Color::White {
                        "White"
                    } else {
                        "Black"
                    },
                    self.elo_now()
                )
            } else {
                "Stockfish is thinking...".into()
            }
        } else if p.turn() == self.my() {
            "Your move".into()
        } else {
            "Waiting for Stockfish...".into()
        };
        match self.ev() {
            Some((c, m)) => format!("{s}   [{}]", etext(c, m)),
            None => s,
        }
    }
    fn caps_row(&self, ui: &mut Ui, c: Color) {
        let (b, o) = (self.cur().board(), !c);
        ui.horizontal(|ui| {
            ui.add_space(34.);
            let t: String = caps(b, o).into_iter().map(glyph).collect();
            ui.label(RichText::new(t).font(pf(20.)).color(Color32::from_gray(
                match (o == Color::White, ui.visuals().dark_mode) {
                    (true, true) => 235,
                    (true, false) => 150,
                    (false, true) => 120,
                    (false, false) => 40,
                },
            )));
            let d = mat(b, c) - mat(b, o);
            if d > 0 {
                ui.label(format!("+{d}"));
            }
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll();
        if !ctx.wants_keyboard_input() {
            let k = ctx.input(|i| {
                [
                    Key::F,
                    Key::M,
                    Key::H,
                    Key::Escape,
                    Key::ArrowLeft,
                    Key::ArrowRight,
                    Key::Home,
                    Key::End,
                ]
                .map(|k| i.key_pressed(k))
            });
            if k[0] {
                self.flip = !self.flip
            }
            if k[1] {
                self.mute = !self.mute
            }
            if k[2] {
                self.toggle_arrow()
            }
            if k[3] {
                (self.sel, self.promo, self.drag) = (None, None, false)
            }
            if self.rev {
                if k[4] && self.ply > 0 {
                    self.set_ply(self.ply - 1)
                }
                if k[5] {
                    self.set_ply(self.ply + 1)
                }
                if k[6] {
                    self.set_ply(0)
                }
                if k[7] {
                    self.set_ply(self.mv.len())
                }
            }
        }
        TopBottomPanel::bottom("b").show(ctx, |ui| {
            if !self.err.is_empty() {
                ui.colored_label(Color32::from_rgb(230, 100, 90), &self.err);
            } else {
                ui.colored_label(Color32::from_rgb(150, 210, 120), &self.note);
            }
        });
        SidePanel::right("p")
            .resizable(true)
            .default_width(330.)
            .width_range(290.0..=560.0).show(ctx, |ui| {
            ui.heading("Chess Studio");
            if ui.button("Select Custom Stockfish…").clicked() {
                if let Some(p) = rfd::FileDialog::new().pick_file() {
                    self.start(Some(p))
                }
            }
            ui.label(
                RichText::new(if self.ready {
                    self.ename.as_str()
                } else if self.loading {
                    "Loading engine…"
                } else {
                    "No engine"
                })
                .weak(),
            );
            if self.duel {
                ui.add(Slider::new(&mut self.elo, 1320..=3190).text("White ELO"));
                ui.add(Slider::new(&mut self.elo_b, 1320..=3190).text("Black ELO"));
            } else {
                ui.add(Slider::new(&mut self.elo, 1320..=3190).text("ELO"));
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!self.duel, SelectableLabel::new(self.white, "Play White"))
                    .clicked()
                {
                    self.white = true;
                    self.new_game(Chess::default())
                }
                if ui
                    .add_enabled(!self.duel, SelectableLabel::new(!self.white, "Play Black"))
                    .clicked()
                {
                    self.white = false;
                    self.new_game(Chess::default())
                }
            });
            if ui.selectable_label(self.duel, "SF vs SF Duel").clicked() {
                self.duel = !self.duel;
                self.new_game(Chess::default())
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("Review depth");
                if ui.selectable_label(!self.deep, "Quick").clicked() {
                    self.deep = false
                }
                if ui.selectable_label(self.deep, "Deep").clicked() {
                    self.deep = true
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("New Game").clicked() {
                    self.new_game(Chess::default())
                }
                if ui.button("Flip Board (F)").clicked() {
                    self.flip = !self.flip
                }
                if ui
                    .button(if self.light {
                        "Dark Theme"
                    } else {
                        "Light Theme"
                    })
                    .clicked()
                {
                    self.light = !self.light;
                    ui.ctx().set_theme(if self.light {
                        Theme::Light
                    } else {
                        Theme::Dark
                    });
                }
            });
            if ui.button("Load PGN & Analyze…").clicked() {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("PGN", &["pgn"])
                    .pick_file()
                {
                    self.load_pgn(p)
                }
            }
            if ui
                .add(
                    Button::new(RichText::new("★ Sefanın ölümsüz maçını incele").color(
                        if self.light {
                            Color32::from_rgb(150, 110, 0)
                        } else {
                            Color32::from_rgb(240, 205, 70)
                        },
                    ))
                    .wrap(),
                )
                .clicked()
            {
                self.load_immortal()
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copy FEN").clicked() {
                    let f = fen(self.cur());
                    ui.ctx().copy_text(f);
                    self.note = "FEN copied to clipboard".into();
                }
                if ui.button("Paste FEN / PGN…").clicked() {
                    self.fen_dlg = Some(String::new())
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(
                        !self.mute,
                        if self.mute {
                            "Sound: Off (M)"
                        } else {
                            "Sound: On (M)"
                        },
                    )
                    .clicked()
                {
                    self.mute = !self.mute
                }
                let l = if self.rev {
                    if self.arrow2 {
                        "Suggested move: played-position"
                    } else {
                        "Suggested move: current-position"
                    }
                } else if self.hint {
                    "Hint: On (H)"
                } else {
                    "Hint: Off (H)"
                };
                if ui.selectable_label(self.hint && !self.rev, l).clicked() {
                    self.toggle_arrow()
                }
            });
            ui.separator();
            if self.rev {
                let n = self.boards.len();
                if self.prog < n && !self.review_cancelled {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            ProgressBar::new(self.prog as f32 / n as f32)
                                .text(format!("Analyzing {}/{}", self.prog, n)),
                        );
                        if ui.small_button("Cancel").clicked() {
                            self.cancel_review()
                        }
                    });
                } else if self.review_cancelled {
                    ui.label("Analysis cancelled");
                } else {
                    ui.label("Analysis complete");
                }
                if self.ply > 0 {
                    let i = self.ply - 1;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{}{} {}",
                                self.boards[i].fullmoves(),
                                if self.boards[i].turn() == Color::White {
                                    "."
                                } else {
                                    "..."
                                },
                                self.sans[i]
                            ))
                            .size(15.),
                        );
                        if let Some(&Some(c)) = self.cls.get(i) {
                            ui.label(
                                RichText::new(format!("{}  {}", CLS[c].0, CLS[c].2))
                                    .font(pf(15.))
                                    .color(CLS[c].1),
                            );
                        }
                    });
                    if let Some(&Some(c)) = self.cls.get(i) {
                        if c >= 6
                            && self.an[i].as_ref().and_then(|a| a.best.as_deref())
                                != Some(us(&self.mv[i]).as_str())
                        {
                            ui.colored_label(
                                Color32::from_rgb(150, 210, 120),
                                format!("Best was: {}", self.best_san(i)),
                            );
                        }
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    if next_mistake(&self.cls, 0).is_some() && ui.button("Retry Mistakes").clicked()
                    {
                        self.retry_mistake()
                    }
                    if !self.cur().is_game_over() && ui.button("Play From Here").clicked() {
                        self.play_from_here()
                    }
                });
                let f = |c| self.accu(c).map_or("-".to_string(), |a| format!("{a:.1}%"));
                ui.horizontal_wrapped(|ui| {
                    for (c, l) in [(Color::White, "White"), (Color::Black, "Black")] {
                        ui.vertical(|ui| {
                            ui.label(l);
                            ui.label(RichText::new(f(c)).size(24.).strong());
                            if let Some(a) = self.accu(c) {
                                ui.weak(format!("Rating estimate ~{}", game_rating(a)));
                            }
                        });
                        ui.add_space(24.);
                    }
                });
                ui.weak(opening_for_game(&self.boards).map_or_else(
                    || "Opening: —".into(),
                    |opening| format!("Opening: {} ({})", opening.name, opening.eco),
                ));
                self.graph(ui);
                Grid::new("cls")
                    .num_columns(3)
                    .spacing([18., 2.])
                    .show(ui, |ui| {
                        ui.label("");
                        ui.label("White");
                        ui.label("Black");
                        ui.end_row();
                        for (k, c) in CLS.iter().enumerate() {
                            ui.label(
                                RichText::new(format!("{} {}", c.0, c.2))
                                    .font(pf(13.))
                                    .color(c.1),
                            );
                            for w in [Color::White, Color::Black] {
                                ui.label(
                                    (0..self.cls.len())
                                        .filter(|&i| {
                                            self.cls[i] == Some(k) && self.boards[i].turn() == w
                                        })
                                        .count()
                                        .to_string(),
                                );
                            }
                            ui.end_row();
                        }
                    });
            } else if self.duel {
                ui.label(format!(
                    "Stockfish {} vs Stockfish {}",
                    self.elo, self.elo_b
                ));
                if self.ended() && !self.mv.is_empty() && ui.button("Review Game").clicked() {
                    self.review_game()
                }
            } else {
                ui.label(format!(
                    "You play {}",
                    if self.white { "White" } else { "Black" }
                ));
                ui.weak("Drag or click a piece");
                if takeback(&self.boards, self.my()).is_some() && ui.button("Undo").clicked() {
                    self.undo()
                }
                if self.ended() {
                    if !self.mv.is_empty() && ui.button("Review Game").clicked() {
                        self.review_game()
                    }
                } else if ui.button("Resign").clicked() {
                    self.resign()
                }
            }
            if !self.game_pgn.is_empty() && ui.button("Download PGN").clicked() {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("PGN", &["pgn"])
                    .set_file_name("chess-studio.pgn")
                    .save_file()
                {
                    match std::fs::write(p, &self.game_pgn) {
                        Ok(()) => self.note = "PGN saved".into(),
                        Err(e) => self.err = format!("Cannot save PGN: {e}"),
                    }
                }
            }
            ui.separator();
            let (n, off) = (
                self.mv.len(),
                if self.boards[0].turn() == Color::White {
                    0
                } else {
                    1
                },
            );
            let cur = if self.rev {
                self.ply as isize - 1
            } else {
                n as isize - 1
            };
            let start = self.boards[0].fullmoves().get() as usize;
            let mut goto = None;
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for r in 0..(n + off).div_ceil(2) {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("{}.", start + r));
                            for c in 0..2 {
                                let k = (r * 2 + c) as isize - off as isize;
                                if k < 0 {
                                    ui.add_space(60.);
                                    continue;
                                }
                                if k >= n as isize {
                                    continue;
                                }
                                let k = k as usize;
                                let rs = ui.selectable_label(k as isize == cur, &self.sans[k]);
                                if let Some(&Some(ci)) = self.cls.get(k) {
                                    ui.label(
                                        RichText::new(CLS[ci].0).font(pf(13.)).color(CLS[ci].1),
                                    );
                                }
                                if self.rev {
                                    if let Some(a) = self.an.get(k + 1).and_then(Option::as_ref) {
                                        ui.weak(etext(a.cp, a.mate));
                                    }
                                }
                                if self.rev && rs.clicked() {
                                    goto = Some(k + 1)
                                }
                                if self.sc && k as isize == cur {
                                    rs.scroll_to_me(None)
                                }
                            }
                        });
                    }
                });
            self.sc = false;
            if let Some(p) = goto {
                self.set_ply(p)
            }
        });
        CentralPanel::default().show(ctx, |ui| {
            let a = ui.available_size();
            let sq = ((a.x - 50.).min(a.y - 100.) / 8.).floor().max(20.);
            ui.label(RichText::new(self.status()).size(16.));
            self.caps_row(
                ui,
                if self.flip {
                    Color::White
                } else {
                    Color::Black
                },
            );
            ui.horizontal(|ui| {
                let (bar, _) = ui.allocate_exact_size(vec2(26., 8. * sq), Sense::hover());
                let (r, resp) =
                    ui.allocate_exact_size(vec2(8. * sq, 8. * sq), Sense::click_and_drag());
                let tgt = self.ev().map_or(50., |(c, _)| win_pct(c as f64) as f32);
                self.bar += (tgt - self.bar) * 0.15;
                if (tgt - self.bar).abs() > 0.1 {
                    ctx.request_repaint()
                }
                let p = ui.painter();
                p.rect_filled(bar, 0., Color32::from_rgb(64, 61, 57));
                let wh = bar.height() * self.bar / 100.;
                p.rect_filled(
                    if self.flip {
                        Rect::from_min_size(bar.min, vec2(26., wh))
                    } else {
                        Rect::from_min_size(pos2(bar.min.x, bar.max.y - wh), vec2(26., wh))
                    },
                    0.,
                    Color32::from_gray(235),
                );
                if let Some((c, m)) = self.ev() {
                    let bot = (c >= 0) != self.flip;
                    p.text(
                        pos2(
                            bar.center().x,
                            if bot { bar.max.y - 2. } else { bar.min.y + 2. },
                        ),
                        if bot {
                            Align2::CENTER_BOTTOM
                        } else {
                            Align2::CENTER_TOP
                        },
                        etext(c, m).trim_start_matches(['+', '-']),
                        FontId::proportional(10.),
                        Color32::from_gray(if c >= 0 { 40 } else { 235 }),
                    );
                }
                // geometry
                let flip = self.flip;
                let cell = move |s: Square| {
                    let (f, k) = (u32::from(s) % 8, u32::from(s) / 8);
                    if flip {
                        (7 - f, k)
                    } else {
                        (f, 7 - k)
                    }
                };
                let xy = move |s: Square| {
                    let (c, w) = cell(s);
                    r.min + vec2(c as f32 * sq, w as f32 * sq)
                };
                let cen = move |s: Square| xy(s) + vec2(sq / 2., sq / 2.);
                let sqat = move |q: Pos2| -> Option<Square> {
                    if !r.contains(q) {
                        return None;
                    }
                    let (c, w) = (
                        (((q.x - r.min.x) / sq) as u32).min(7),
                        (((q.y - r.min.y) / sq) as u32).min(7),
                    );
                    let (f, k) = if flip { (7 - c, w) } else { (c, 7 - w) };
                    Some(Square::new(k * 8 + f))
                };
                // input
                let can = (self.quiz
                    || (!self.duel
                        && !self.rev
                        && !self.resigned
                        && self.cur().turn() == self.my()
                        && !self.thinking))
                    && !self.cur().is_game_over()
                    && self.promo.is_none();
                let q = resp.interact_pointer_pos().and_then(sqat);
                if can {
                    if resp.drag_started() {
                        if let Some(q) = q {
                            if self.own(q) {
                                self.sel = Some(q);
                                self.drag = true
                            }
                        }
                    }
                    if resp.drag_stopped() {
                        if let (true, Some(s), Some(q)) = (self.drag, self.sel, q) {
                            if q != s {
                                self.try_move(s, q);
                                self.sel = None
                            }
                        }
                        self.drag = false;
                    }
                    if resp.clicked() {
                        if let Some(q) = q {
                            match self.sel {
                                Some(s) if self.tg(s).contains(&q) => self.try_move(s, q),
                                _ => self.sel = if self.own(q) { Some(q) } else { None },
                            }
                        }
                    }
                }
                // draw board
                let pos = self.cur().clone();
                let last = {
                    let n = if self.rev { self.ply } else { self.mv.len() };
                    n.checked_sub(1).map(|i| {
                        let x = ft(&self.mv[i]);
                        (x.0, x.1)
                    })
                };
                let chk = if pos.is_check() {
                    pos.board().king_of(pos.turn())
                } else {
                    None
                };
                let hide = if self.drag { self.sel } else { None };
                let p = ui.painter_at(r);
                if self.rev && self.ply > 0 {
                    let (from, to, _) = ft(&self.mv[self.ply - 1]);
                    p.arrow(
                        cen(from),
                        cen(to) - cen(from),
                        Stroke::new(sq / 9., Color32::from_rgba_unmultiplied(235, 170, 45, 180)),
                    );
                }
                for i in 0..64u32 {
                    let s = Square::new(i);
                    let (f, k) = (i % 8, i / 8);
                    let rc = Rect::from_min_size(xy(s), vec2(sq, sq));
                    p.rect_filled(rc, 0., if (f + k) % 2 == 1 { LIGHT } else { DARK });
                    if last.is_some_and(|(a, b)| s == a || s == b) {
                        p.rect_filled(rc, 0., Color32::from_rgba_unmultiplied(255, 255, 51, 110));
                    }
                    if Some(s) == self.sel && (!self.rev || self.quiz) {
                        p.rect_filled(rc, 0., Color32::from_rgba_unmultiplied(255, 255, 51, 130));
                    }
                    if Some(s) == chk {
                        p.rect_filled(rc, 0., Color32::from_rgba_unmultiplied(255, 30, 30, 140));
                    }
                    let (c, w) = cell(s);
                    let lc = if (f + k) % 2 == 1 { DARK } else { LIGHT };
                    if w == 7 {
                        p.text(
                            rc.right_bottom() - vec2(3., 2.),
                            Align2::RIGHT_BOTTOM,
                            (b'a' + f as u8) as char,
                            FontId::proportional(12.),
                            lc,
                        );
                    }
                    if c == 0 {
                        p.text(
                            rc.left_top() + vec2(3., 2.),
                            Align2::LEFT_TOP,
                            k + 1,
                            FontId::proportional(12.),
                            lc,
                        );
                    }
                    if let Some(pc) = pos.board().piece_at(s) {
                        if Some(s) != hide {
                            piece(&p, rc.center() + vec2(0., 2.), sq * 0.78, pc)
                        }
                    }
                }
                if let (true, Some(s)) = (!self.rev || self.quiz, self.sel) {
                    for t in self.tg(s) {
                        if pos.board().piece_at(t).is_some() {
                            p.circle_stroke(
                                cen(t),
                                sq / 2. - 3.,
                                Stroke::new(6f32, Color32::from_black_alpha(70)),
                            );
                        } else {
                            p.circle_filled(cen(t), sq / 6., Color32::from_black_alpha(70));
                        }
                    }
                }
                let arrow = if self.quiz {
                    None
                } else if self.rev {
                    (if self.arrow2 {
                        self.ply.checked_sub(1).and_then(|i| self.an[i].as_ref())
                    } else {
                        self.an[self.ply].as_ref()
                    })
                    .and_then(|a| a.best.clone())
                } else if self.hint && pos.turn() == self.my() && self.promo.is_none() {
                    self.ebest.clone()
                } else {
                    None
                };
                if let Some(u) = arrow.filter(|u| u.len() >= 4) {
                    if let (Ok(a), Ok(b)) = (
                        Square::from_ascii(&u.as_bytes()[0..2]),
                        Square::from_ascii(&u.as_bytes()[2..4]),
                    ) {
                        p.arrow(
                            cen(a),
                            cen(b) - cen(a),
                            Stroke::new(
                                sq / 7.,
                                Color32::from_rgba_unmultiplied(110, 190, 80, 190),
                            ),
                        );
                    }
                }
                if self.rev && self.ply > 0 {
                    if let Some(Some(c)) = self.cls.get(self.ply - 1) {
                        let ctr = xy(ft(&self.mv[self.ply - 1]).1) + vec2(sq - 13., 13.);
                        p.circle_filled(ctr, 12., Color32::WHITE);
                        p.circle_filled(ctr, 10., CLS[*c].1);
                        p.text(
                            ctr,
                            Align2::CENTER_CENTER,
                            CLS[*c].0,
                            pf(14.),
                            Color32::WHITE,
                        );
                    }
                }
                if let (true, Some(s), Some(q)) = (self.drag, self.sel, ctx.pointer_latest_pos()) {
                    if let Some(pc) = pos.board().piece_at(s) {
                        piece(
                            &ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("drag"))),
                            q,
                            sq * 0.78,
                            pc,
                        )
                    }
                }
            });
            self.caps_row(
                ui,
                if self.flip {
                    Color::Black
                } else {
                    Color::White
                },
            );
        });
        if let Some((f, t)) = self.promo {
            let mut pick = None;
            Window::new("Promote to")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, [0., 0.])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        for r in [Role::Queen, Role::Rook, Role::Bishop, Role::Knight] {
                            if ui
                                .button(RichText::new(glyph(r).to_string()).font(pf(40.)))
                                .clicked()
                            {
                                pick = Some(r)
                            }
                        }
                    });
                });
            if let Some(r) = pick {
                self.promo = None;
                if let Some(m) = self
                    .cur()
                    .legal_moves()
                    .iter()
                    .find(|m| ft(m) == (f, t, Some(r)))
                    .cloned()
                {
                    self.push_move(m)
                }
            }
        }
        if let Some(mut s) = self.fen_dlg.take() {
            let (mut open, mut go) = (true, false);
            Window::new("Paste FEN or PGN")
                .open(&mut open)
                .collapsible(false)
                .show(ctx, |ui| {
                    ScrollArea::vertical().max_height(200.).show(ui, |ui| {
                        ui.add(
                            TextEdit::multiline(&mut s)
                                .desired_width(420.)
                                .desired_rows(6),
                        )
                    });
                    go = ui.button("Load").clicked();
                });
            if go {
                self.load_text(&s)
            } else if open {
                self.fen_dlg = Some(s)
            }
        }
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.bump();
        let _ = self.tx.send(Job::Quit);
        if let Some(t) = self.th.take() {
            let _ = t.join();
        }
        let _ = std::fs::write(
            cfgp(),
            format!(
                "{},{},{},{},{}",
                self.elo,
                if self.white { "w" } else { "b" },
                if self.mute { "m" } else { "u" },
                if self.light { "l" } else { "d" },
                if self.deep { "deep" } else { "quick" }
            ),
        );
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        "Chess Studio - Stockfish",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default().with_inner_size([1000., 740.]),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use review::is_material_sacrifice;
    #[test]
    fn win_percentage_and_classification_thresholds() {
        assert_eq!(win_pct(0.0), 50.0);
        assert_eq!(win_pct(10_000.0), 100.0);
        assert_eq!(win_pct(-10_000.0), 0.0);
        assert!(win_pct(100.0) > win_pct(0.0));
        assert!(win_pct(-100.0) < win_pct(0.0));
    }
    #[test]
    fn opening_name_is_taken_from_the_deepest_matching_position() {
        let (boards, _) = read_pgn(b"1. e4 e5 2. Nf3 Nc6 3. Bb5 *");
        let opening = opening_for_game(&boards).unwrap();
        assert_eq!(opening.eco, "C60");
        assert!(opening.name.contains("Ruy Lopez"));
        assert!(game_rating(100.0) > game_rating(50.0));
    }
    #[test]
    fn rating_estimate_uses_elo_expected_score_curve() {
        assert_eq!(game_rating(50.0), 1000);
        assert_eq!(game_rating(90.0), 1382);
        assert_eq!(game_rating(0.0), 100);
        assert_eq!(game_rating(100.0), 3000);
        assert!(game_rating(80.0) > game_rating(70.0));
    }
    #[test]
    fn pinned_defender_is_not_a_sacrifice() {
        let (boards, mv) = read_pgn(IMMORTAL_PGN);
        let is_sac = |i: usize| is_material_sacrifice(&boards[i], &mv[i], Some(&mv[i - 1]));
        assert!(!is_sac(64)); // 33.Be6: the g5 knight is pinned to the king
        assert!(is_sac(40) && is_sac(46) && is_sac(58)); // 21.Rxh5, 24.Ndf5+, 30.Nxf7
    }
    #[test]
    fn exported_pgn_loads_back() {
        let (boards, mv) = read_pgn(IMMORTAL_PGN);
        let sans: Vec<String> = (0..mv.len())
            .map(|i| SanPlus::from_move(boards[i].clone(), &mv[i]).to_string())
            .collect();
        let pgn = to_pgn(&boards[0], &sans, "1-0", [None, Some(2600)], &today());
        assert!(pgn.contains("[BlackElo \"2600\"]") && pgn.ends_with("46. Qeh5# 1-0\n"));
        assert_eq!(read_pgn(pgn.as_bytes()).1, mv);
        assert!(
            to_pgn(&boards[1], &sans[1..3], "*", [None, Some(1500)], "?")
                .ends_with("1... c5 2. Nc3 *\n")
        );
    }
    #[test]
    fn takeback_and_mistakes() {
        let (boards, _) = read_pgn(b"1. e4 e5 2. Nf3 *");
        assert_eq!(takeback(&boards, Color::White), Some(2));
        assert_eq!(takeback(&boards, Color::Black), Some(1));
        assert_eq!(takeback(&boards[..2], Color::Black), None);
        let cls = [Some(2), Some(9), None, Some(7)];
        assert_eq!(
            (
                next_mistake(&cls, 0),
                next_mistake(&cls, 2),
                next_mistake(&cls, 4)
            ),
            (Some(1), Some(3), Some(1))
        );
        assert_eq!(next_mistake(&[Some(6)], 0), None);
    }
    #[test]
    fn duel_pgn_and_repetition_key() {
        let p = Chess::default();
        let pgn = to_pgn(&p, &[], "1/2-1/2", [Some(3200), Some(3100)], "?");
        assert!(
            pgn.contains("[Event \"Stockfish Duel\"]")
                && pgn.contains("[WhiteElo \"3200\"]")
                && pgn.contains("[BlackElo \"3100\"]")
        );
        let moved: Chess =
            Fen::from_ascii(b"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 5 9")
                .unwrap()
                .into_position(CastlingMode::Standard)
                .unwrap();
        assert_eq!(key(&p), key(&moved)); // move counters are not part of the position
    }
    #[test]
    fn pgn_with_fen_starts_from_that_position() {
        let start = "4k3/8/8/8/8/8/4P3/4K3 b - - 0 7";
        let p: Chess = Fen::from_ascii(start.as_bytes())
            .unwrap()
            .into_position(CastlingMode::Standard)
            .unwrap();
        let pgn = to_pgn(
            &p,
            &["Kd7".into(), "e4".into()],
            "*",
            [None, Some(1500)],
            "?",
        );
        let (boards, mv) = read_pgn(pgn.as_bytes());
        assert_eq!((fen(&boards[0]), mv.len()), (start.to_string(), 2));
        assert!(read_pgn(b"[FEN \"bozuk\"]\n\n1. e4 *").1.is_empty());
    }
    #[test]
    fn immortal_game_matches_its_analysis() {
        let (boards, mv) = read_pgn(IMMORTAL_PGN);
        let an = immortal_eval();
        assert_eq!((mv.len(), boards.len(), an.len()), (91, 92, 92));
        assert!(boards[91].is_checkmate());
        for (p, a) in boards.iter().zip(&an) {
            if let Some(b) = &a.best {
                assert!(Uci::from_str(b).unwrap().to_move(p).is_ok())
            }
        }
    }
}
