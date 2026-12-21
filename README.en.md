# Chess Studio (Rust) v3.10.5

[Türkçe](README.md) | **English**

A chess app for Windows, Linux and macOS where you can play against Stockfish or review PGN games.
The Stockfish engine is **embedded** in the released app, so there is nothing else to install.

## Download and install
Download the file for your operating system from the latest release on the **[Releases](../../releases)** tab. There is no installer; Stockfish is inside the file.

| OS | File |
|---|---|
| Windows | `ChessStudio.exe` |
| Linux x86-64 | `ChessStudio` |
| macOS Apple Silicon (M1 and later) | `ChessStudio-macos-arm64` |
| macOS Intel | `ChessStudio-macos-x64` |

### Windows
1. Download `ChessStudio.exe` and double-click it.
2. If SmartScreen shows "Windows protected your PC", click **More info → Run anyway**. The app is unsigned, so this warning is normal.

### Linux
1. Download `ChessStudio`.
2. In a terminal, in the folder that holds the file, make it executable and start it:
   ```
   chmod +x ChessStudio
   ./ChessStudio
   ```
3. To open it by double-clicking in your file manager, enable **Allow executing** in the file's properties.
4. Sound needs `libasound2`. Most distributions already have it; otherwise run `sudo apt install libasound2` (Debian / Ubuntu / Mint).

### macOS
1. Download the file that matches your Mac's chip (Apple menu → **About This Mac**): `ChessStudio-macos-arm64` for Apple Silicon, `ChessStudio-macos-x64` for Intel.
2. In Terminal, in the folder that holds the file, run (use `ChessStudio-macos-x64` as the file name on an Intel Mac):
   ```
   chmod +x ChessStudio-macos-arm64
   ./ChessStudio-macos-arm64
   ```
3. The app is unsigned, so if Gatekeeper blocks it, Control-click the file in Finder and choose **Open**.

## How to use
Buttons in the right-hand panel:

**Playing against Stockfish**
1. Set the engine strength with the **ELO** slider (1320-3190).
2. Pick your side with **Play White** or **Play Black** (this starts a new game). Press **New Game** to start over.
3. Click a piece, then click the target square, or drag and drop. On promotion, pick the piece in the window that opens.
4. Press `H` (**Hint**) for a hint arrow, **Undo** to take back your move, **Flip Board (F)** to turn the board, **Resign** to resign.
5. When the game ends, use **Review Game** to analyze it and **Download PGN** to save it.

**Analyzing a game**
1. Open a `.pgn` file with **Load PGN & Analyze…**, or paste text with **Paste FEN / PGN…** and press **Load**.
2. Choose the speed with **Review depth**: **Quick** (400k nodes per position) or **Deep** (2M nodes). The analysis runs in the background; when it finishes, the badges and accuracy percentages appear.
3. Step through moves with the `Left` / `Right` arrow keys or the move list. Each move shows its badge (`!!`, `!`, `★`, `?!`, `?`, `??`...), the engine's best move (arrow) and the accuracy % for White and Black.
4. **Retry Mistakes** lets you solve your mistakes again; **Play From Here** continues against Stockfish from that position.

**Other**
- **Copy FEN**: copies the position's FEN to the clipboard.
- **SF vs SF Duel**: plays two Stockfish engines with separate ELOs against each other.
- **Select Custom Stockfish…**: use your own Stockfish binary instead of the embedded one.
- **Sound: On/Off (M)**: toggles sound.

## Features
- **Play against Stockfish**: ELO setting (1320-3190), as White or Black, click-to-move or drag and drop, promotion choice
- Live **evaluation bar** (with mate detection), captured pieces and material difference (`+3`)
- Hint arrow, board flip, last move and check highlight
- **Copy FEN**, **paste FEN / PGN** window
- **Undo**, **play from here** in review and **retry mistakes**
- Draws by threefold repetition and the 50-move rule
- **PGN review**: Stockfish MultiPV 2 (fixed node budget: quick 400k, deep 2M) and chess.com-style move classification
- Move badges on squares, best-move arrow, **accuracy %** for White and Black, clickable move list
- CC0 opening book: position / transposition lookup, deepest ECO and opening name in the game
- Generated sound effects (move, capture, check, castling, game end) and a mute mode
- Optional **Select Custom Stockfish…** button

## Layout
Evaluation bar on the left, board in the middle (captured pieces above and below, status line on top).
Right panel: engine name, ELO slider, side selection / new game / flip, PGN and FEN buttons, sound and hint buttons,
review statistics and a scrollable move list.

## Keyboard shortcuts
| Key | Action |
|---|---|
| `F` | Flip the board |
| `H` | Hint arrow (game) / arrow mode (review) |
| `M` | Sound on / off |
| `Esc` | Cancel selection / promotion |
| `Left` / `Right` | Previous / next move (review) |
| `Home` / `End` | First / last position (review) |

## How it works

### 1. Talking to Stockfish (UCI)
Stockfish is started as a separate program and driven with text commands (the UCI protocol):
- `position fen ...` sets the position, `go movetime ...` asks it to think, and the answer is the `bestmove` line.
- `UCI_LimitStrength` and `UCI_Elo` weaken it (1320-3190).
- Review uses `MultiPV 2` to get the top two lines; every position is searched with a fixed node budget (quick 400k, deep 2M), so the result does not depend on CPU speed. The second line measures the gap used for "Great" moves.
- The engine runs on its own thread, so the UI never freezes. Every new game / PGN gets a "generation" number and stale answers are discarded by checking it.
- On Windows the engine is started with `CREATE_NO_WINDOW`, so no black console window appears.

### 2. How Stockfish is embedded
- GitHub Actions (`.github/workflows/release.yml`) builds the Windows, Linux and macOS releases when a `v*` tag is pushed.
- Official Stockfish (`sf_19`) is downloaded for the platform and saved as `assets/stockfish.exe` (Windows) or `assets/stockfish` (Linux, macOS).
- `include_bytes!` places the engine inside the app file at build time, which is why the file is about 100 MB.
- On start the app extracts the engine to a temporary folder and runs it from there. On Linux and macOS the extracted engine is marked executable.

### 3. Win probability and accuracy
The evaluation (centipawns) is first converted to the moving player's point of view; centipawns are clamped to ±1000 (97.5%) and mate scores map straight to 100% / 0%:

`win_pct(cp) = 100 / (1 + e^(-0.00368208 * cp))`

Move loss is the difference between the player's win percentage before and after the move (at least 0). Per-move accuracy uses the published legacy Chess.com CAPS curve; the current CAPS2 formula is not public:

`move_accuracy = (103.1668 * e^(-0.04354 * win_loss) - 3.1669).clamp(0, 100)`

Each player's game accuracy (the Lichess formula) is the equal-weight mean of the harmonic mean of the move accuracies and a mean weighted by the standard deviation of a sliding window over the whole game's win% series (weight 0.5-12). The window is
`max(2, min(8, moveCount / 10))`. Book moves count as 100%.

### 4. Opening book
`data/openings/a.tsv`-`e.tsv` are CC0 data from [lichess-org/chess-openings](https://github.com/lichess-org/chess-openings).
At build time `build.rs` turns the SAN lines into a compact table sorted by the first four FEN fields (piece placement,
side to move, castling rights and en passant square). The half-move and full-move counters are not part of the key; no internet is needed at runtime.
Intermediate positions in the book are recognized too; the `Book` label ends at the first position outside the book.

### 5. Move classification
Move labels use engine win-probability loss and tactical context as a practical approximation; Chess.com does not publish the exact CAPS2 classification thresholds.
Thresholds live in the validated `REVIEW_CONFIG` struct in `src/review.rs`; the loss unit is win% points.
| Class | Condition |
|---|---|
| Best `★` | engine's first choice or loss ≤ 0.1 |
| Excellent `👍` | loss ≤ 2 |
| Good `✓` | loss ≤ 5 |
| Inaccuracy `?!` | loss ≤ 10 |
| Mistake `?` | loss ≤ 20 |
| Blunder `??` | loss > 20 |
| Tricky `!?` | a "Good" or "Inaccuracy" move that sets up a piece sacrifice, fork or mate threat the engine's best move does not; retreats, promotions and recaptures do not count |
| Miss `✗` | the opponent's previous move was a mistake / blunder and this move gives the winning chance back |
| Great `!` | best move and the second choice is at least 10 win% points behind, or it rescues a lost position; recaptures and forced checks excluded |
| Brilliant `!!` | best or excellent move (loss ≤ 2) with a real **piece** sacrifice (SEE: newly offered ≥ 2 net points; pawn grabs, recaptures, escaping check, promotions and king moves do not count), the alternative move below 90% (not already won), and at least 40% afterwards |
| Book `📖` | the position after the move is in the opening table |

Error labels are softened in positions with win probability <3% or >97%. The Brilliant check uses only legal
captures and the static material balance (SEE); no tactics scan beyond the engine is done.

### 6. Code structure
- **Shared review logic**: `src/review.rs` is identical in the two apps; win%, classification, accuracy, SEE and book lookup
- **Chess maths**: the `shakmaty` library handles rules and move generation
- **Sound**: `synth()` generates sounds in memory from sine waves and noise, `rodio` plays them
- **Engine thread**: UCI conversation and analysis
- **UI**: board, panels and input handling with `eframe` / `egui`
- **PGN**: read with `pgn-reader`; only the main line is used (variations are skipped)

## Known limitations
- Piece symbols depend on the system font (Segoe UI Symbol on Windows).

## Build
The Windows build embeds `assets/stockfish.exe`; the Linux and macOS builds embed `assets/stockfish`.
If the platform file is missing locally, an empty placeholder is created (then point to your own engine with **Select Custom Stockfish…**).
`cargo build --release` produces `target/release/ChessStudio.exe` on Windows and `target/release/ChessStudio` on Linux. macOS builds are produced as separate Mach-O binaries for Apple Silicon (`aarch64`) and Intel (`x86_64`).
For a new release, push a tag such as `v3.10.5` (update the version in `Cargo.toml` first):

```
git tag v3.10.5 && git push origin v3.10.5
```

Stockfish is licensed under the GPLv3 (https://stockfishchess.org).
