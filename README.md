# Chess Studio (Rust)

A standalone, single-file Windows chess app: play Stockfish or review PGN games with move classification and accuracy.
Stockfish is **bundled inside** `ChessStudio.exe` - nothing to install.

## Download
Go to the **[Releases](../../releases)** tab and download `ChessStudio.exe`. Double-click to run.

## Features
- **Play Stockfish** with an ELO slider (1320-3190), as White or Black, click-to-move or drag-and-drop, promotion picker
- Live **evaluation bar** with mate detection, captured pieces and material advantage (`+3`)
- Hint arrow, flip board, last-move / check highlights
- **Copy FEN** / **Load FEN** dialog
- **PGN review**: background Stockfish analysis (MultiPV 2), move classification
  (Brilliant `!!`, Great `!`, Best, Inaccuracy `?!`, Mistake `?`, Blunder `??`), badges on squares,
  best-move arrow, White/Black **accuracy %**, clickable move list
- Brilliant moves require a real sacrifice (static exchange evaluation), so equal trades never count
- Synthesized sound effects (move, capture, check, castle, game end) with mute
- Optional **Select Custom Stockfish...** override

## Layout
Left: eval bar. Centre: board with captured pieces above/below and a status line. Right: engine, ELO slider,
side/new game/flip, PGN/FEN buttons, sound/hint toggles, review stats and the scrollable move list.

## Keyboard
| Key | Action |
|---|---|
| `F` | Flip board |
| `H` | Hint arrow (play) / arrow mode (review) |
| `M` | Mute / unmute |
| `Esc` | Cancel selection / promotion |
| `Left` / `Right` | Previous / next move (review) |
| `Home` / `End` | First / last position (review) |

## Build
`assets/stockfish.exe` is embedded with `include_bytes!`; CI downloads it. Locally an empty placeholder is created
(then use *Select Custom Stockfish...*). `cargo build --release` -> `target/release/ChessStudio.exe`.
Releases: push a tag like `v1.0.0`.

Stockfish is GPLv3 (https://stockfishchess.org).
