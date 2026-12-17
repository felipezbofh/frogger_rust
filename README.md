# Frogger — Native Rust Arcade Edition

A standalone native Rust implementation of Konami/Sega's **Frogger** (1981) featuring:

- **Zero external ROM dependency at build or runtime**: All decoded 8×8 character/sprite tiles (`TILES_8X8`) and the 32-color `pr-91.6l` PROM palette (`MASTER_PALETTE`) are compiled directly into `src/assets.rs`.
- **Defaults to Free Play** (`F3` toggles between `FREE PLAY` and `COIN-OP`).
- **Authentic Arcade Mechanics**:
  - 5-lane highway (`RaceCar1`, `Dozer`, `Sedan`, `RaceCar2`, `18-Wheeler Truck`)
  - 5-lane river (`Logs`, `Diving Turtles`, `Crocodiles` with snapping jaws from Round 2+, and `Lady Frog` escort bonus `+200` pts)
  - Median `Snake` hazard (Round 2+), Home Bay `Fly` (`+200` pts) and `Crocodile Head` hazards
  - Discrete 16px arcade hopping with 6-frame leap animation, 30-second countdown bar, Top 5 3-letter High Score entry, and 1P / 2P alternating play
- **Native 44,100 Hz Audio Synthesizer** (`src/audio.rs` + `src/audio_macos.rs`):
  - Stage intro jingle, bouncy looping Frogger melody (hurry-up when timer is low), hop chirp, home bay chime, stage clear fanfare, splash & squash SFX, low-time warning beep, extra life, and coin sound
- **Full Game Controller Support**: Auto-detect + selectable profiles for **PS5 DualSense**, **Xbox**, and **Generic** gamepads via macOS `GameController.framework` & `IOHIDManager`

## Controls

| Action | Keyboard | PS5 DualSense | Xbox | Generic Pad |
| --- | --- | --- | --- | --- |
| Hop Up/Down/Left/Right | Arrow Keys / WASD | Left Stick / D-Pad | Left Stick / D-Pad | Stick / D-Pad |
| Confirm (Initials) | Space / Z / Ctrl | Cross / Circle | A / B | S / E |
| Insert Coin (Coin-Op) | `5` / `C` | Create / L1 | View / LB | Select / L1 |
| 1P Start | `1` / `Enter` | Options | Menu | Start |
| 2P Start | `2` | R1 / Touchpad | RB / Share | R1 |
| Toggle Free Play / Coin-Op | `F3` | — | — | — |
| Cycle Pad Profile | `F5` | R3 | R3 | R3 |
| Status & Controller Panel | `Tab` / `E` | L3 / PS | L3 / Xbox | L3 / Home |
| CRT Scanlines | `V` | L2 | L2 | LT |
| Mute / Pause / Step / Reset | `M` / `P` / `.` / `R` | — | — | — |

## Build & Test

```bash
cargo test --offline
cargo build --release --offline
cargo run --release --offline
```
