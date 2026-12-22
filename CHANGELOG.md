# Changelog

## v0.1.0 — 2026-12-22

First release.

- Breakout gameplay: paddle (mouse + keyboard), ball physics with
  sub-stepped collision (no tunnelling at high speed), angle control
  from where the ball hits the paddle.
- 6 levels, 1–3 HP bricks, unbreakable steel bricks.
- Power-ups: wide paddle, multi-ball, slow ball, extra life, lasers.
- Combo scoring, particles, 3 difficulties, saved high score.
- Pause (P/Esc), fullscreen (F), restart (R), version badge.
- Linux (.deb + tar.gz, built on Ubuntu 22.04 so glibc ≤ 2.35),
  Windows (.zip), macOS universal Intel + Apple Silicon (.dmg + .zip).
- Rust + egui/glow — no Electron/WebView, runs on old OpenGL 2.1 hardware.
