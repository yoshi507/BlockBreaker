# BlockBreaker 🧱

A fast, lightweight **Breakout** game for **Linux, macOS and Windows**.
Smash every brick, catch power-ups, build combos — and don't drop the ball.

Built in Rust with egui/glow. No Electron, no WebView, no account, no ads,
works fully offline, and runs happily on old hardware (designed for a
2010-era Intel laptop with OpenGL 2.1).

![BlockBreaker gameplay](assets/screenshot.png)

## Features

- **6 hand-made levels** with 1–3 HP bricks and unbreakable steel bricks
- **5 power-ups**: wide paddle, multi-ball, slow ball, extra life, paddle lasers
- **Combo scoring** — consecutive bricks without touching the paddle score more
- **Particles**, ball glow and a clean neon look
- **3 difficulties** (Easy / Normal / Hard) with different speed, lives and scoring
- **High score saved** between sessions
- Mouse **or** keyboard control, pause, restart, fullscreen
- Single small native binary per platform

## Controls

| Action | Input |
| --- | --- |
| Move paddle | Mouse, or ← → / A D |
| Launch ball | Space or click |
| Fire lasers (with LASER power-up) | Space or click |
| Pause | P or Esc |
| Fullscreen | F |
| Restart | R |

## Download

Grab the latest build from [Releases](https://github.com/yoshi507/BlockBreaker/releases):

- **Linux x86_64**: `.deb` (Debian/Ubuntu/Mint) or `.tar.gz` portable binary
- **Linux arm64** (Raspberry Pi 3/4/5, 64-bit Raspberry Pi OS): `arm64` `.deb` or `aarch64` `.tar.gz`
- **Windows**: `.zip` with `blockbreaker.exe` (unsigned — SmartScreen: *More info → Run anyway*)
- **macOS**: universal `.dmg` / `.zip` for Intel + Apple Silicon (unsigned — right-click → *Open* first time)

### Linux install (.deb)

```bash
cd ~/Downloads
curl -LO https://github.com/yoshi507/BlockBreaker/releases/download/v0.1.1/blockbreaker_0.1.1-1_amd64.deb
sudo apt install ./blockbreaker_0.1.1-1_amd64.deb
blockbreaker

# Raspberry Pi / Linux arm64:
curl -LO https://github.com/yoshi507/BlockBreaker/releases/download/v0.1.1/blockbreaker_0.1.1-1_arm64.deb
sudo apt install ./blockbreaker_0.1.1-1_arm64.deb
blockbreaker
```

## Build from source

```bash
cargo run --release
cargo test
```

Linux build dependencies: `libxkbcommon-dev libwayland-dev libgl1-mesa-dev
libx11-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev`

## Licence

MIT — see [LICENSE](LICENSE).
