//! BlockBreaker — Breakout for Linux, macOS and Windows.
//! Rust + egui/glow: no Electron, no WebView, runs on old hardware
//! (tested target floor: Intel ILK OpenGL 2.1, glibc 2.39).

use blockbreaker::*;
use eframe::egui;
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const LOGICAL_W: f32 = WIDTH;
const LOGICAL_H: f32 = HEIGHT + 44.0; // HUD strip above the playfield
const HUD_OFFSET: f32 = 44.0;

fn config_dir() -> PathBuf {
    if cfg!(target_os = "windows") {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("BlockBreaker");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    if cfg!(target_os = "macos") {
        PathBuf::from(home).join("Library/Application Support/BlockBreaker")
    } else {
        let base = std::env::var("XDG_CONFIG_HOME")
            .unwrap_or_else(|_| format!("{home}/.config"));
        PathBuf::from(base).join("blockbreaker")
    }
}

#[derive(Clone, Copy)]
struct Saved {
    high_score: u32,
    difficulty: Difficulty,
}

fn load_saved() -> Saved {
    let mut saved = Saved {
        high_score: 0,
        difficulty: Difficulty::Normal,
    };
    if let Ok(text) = std::fs::read_to_string(config_dir().join("save.txt")) {
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("high_score=") {
                saved.high_score = v.trim().parse().unwrap_or(0);
            }
            if let Some(v) = line.strip_prefix("difficulty=") {
                saved.difficulty = Difficulty::from_label(v.trim());
            }
        }
    }
    saved
}

fn store_saved(saved: Saved) {
    let dir = config_dir();
    if std::fs::create_dir_all(&dir).is_ok() {
        let _ = std::fs::write(
            dir.join("save.txt"),
            format!(
                "high_score={}\ndifficulty={}\n",
                saved.high_score,
                saved.difficulty.label()
            ),
        );
    }
}

fn row_color(row: usize) -> egui::Color32 {
    const PALETTE: [(u8, u8, u8); 7] = [
        (239, 71, 111),  // pink-red
        (255, 140, 66),  // orange
        (255, 209, 102), // yellow
        (6, 214, 160),   // green
        (17, 174, 219),  // cyan
        (72, 110, 255),  // blue
        (155, 93, 229),  // purple
    ];
    let (r, g, b) = PALETTE[row % PALETTE.len()];
    egui::Color32::from_rgb(r, g, b)
}

fn power_color(kind: PowerKind) -> egui::Color32 {
    match kind {
        PowerKind::Wide => egui::Color32::from_rgb(17, 174, 219),
        PowerKind::Multi => egui::Color32::from_rgb(255, 209, 102),
        PowerKind::Slow => egui::Color32::from_rgb(6, 214, 160),
        PowerKind::Life => egui::Color32::from_rgb(239, 71, 111),
        PowerKind::Laser => egui::Color32::from_rgb(255, 90, 90),
    }
}

struct App {
    game: Game,
    saved: Saved,
    fullscreen: bool,
    last_mouse_x: Option<f32>,
    autostart: bool,
    _lock: Option<std::fs::File>,
}

impl App {
    fn new(lock: Option<std::fs::File>) -> App {
        let saved = load_saved();
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e3779b97f4a7c15);
        let mut game = Game::new(saved.difficulty, saved.high_score, seed);
        // Screenshot/CI hook: jump straight into gameplay. Not a demo mode —
        // it is the real game, launched, with the paddle tracking the ball so
        // a headless screenshot shows actual play.
        let autostart = std::env::var("BLOCKBREAKER_AUTOSTART").is_ok();
        if autostart {
            game.start();
            if let Ok(l) = std::env::var("BLOCKBREAKER_LEVEL") {
                if let Ok(n) = l.parse::<usize>() {
                    game.load_level(n.min(LEVELS.len() - 1));
                }
            }
            game.launch();
        }
        App {
            game,
            saved,
            fullscreen: false,
            last_mouse_x: None,
            autostart,
            _lock: lock,
        }
    }

    fn persist(&mut self) {
        let now = Saved {
            high_score: self.game.high_score,
            difficulty: self.game.difficulty,
        };
        if now.high_score != self.saved.high_score || now.difficulty != self.saved.difficulty {
            self.saved = now;
            store_saved(now);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx_owned = root_ui.ctx().clone();
        let ctx = &ctx_owned;
        // Keep repainting while playing; idle in menus (near-zero CPU).
        match self.game.state {
            State::Playing | State::Ready => {
                ctx.request_repaint_after(Duration::from_millis(8))
            }
            _ => ctx.request_repaint_after(Duration::from_millis(250)),
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(egui::Color32::from_rgb(10, 12, 24)))
            .show(root_ui, |ui| {
                let avail = ui.available_rect_before_wrap();
                let scale = (avail.width() / LOGICAL_W).min(avail.height() / LOGICAL_H);
                let origin = egui::pos2(
                    avail.center().x - LOGICAL_W * scale / 2.0,
                    avail.center().y - LOGICAL_H * scale / 2.0,
                );
                let p = |x: f32, y: f32| egui::pos2(origin.x + x * scale, origin.y + y * scale);
                let play = |x: f32, y: f32| p(x, y + HUD_OFFSET);
                let rect = |x: f32, y: f32, w: f32, h: f32| {
                    egui::Rect::from_min_size(p(x, y), egui::vec2(w * scale, h * scale))
                };
                let play_rect = |x: f32, y: f32, w: f32, h: f32| {
                    egui::Rect::from_min_size(play(x, y), egui::vec2(w * scale, h * scale))
                };
                let painter = ui.painter().clone();
                let font = |size: f32| egui::FontId::proportional(size * scale);
                let mono = |size: f32| egui::FontId::monospace(size * scale);
                let white = egui::Color32::from_rgb(240, 244, 255);
                let dim = egui::Color32::from_rgb(150, 160, 190);

                // ---- input ----
                let (pointer_pos, clicked, keys) = ctx.input(|i| {
                    (
                        i.pointer.hover_pos(),
                        i.pointer.primary_clicked(),
                        (
                            i.key_down(egui::Key::ArrowLeft) || i.key_down(egui::Key::A),
                            i.key_down(egui::Key::ArrowRight) || i.key_down(egui::Key::D),
                            i.key_pressed(egui::Key::Space),
                            i.key_pressed(egui::Key::Enter),
                            i.key_pressed(egui::Key::P) || i.key_pressed(egui::Key::Escape),
                            i.key_pressed(egui::Key::F),
                            i.key_pressed(egui::Key::R),
                        ),
                    )
                });
                let (left, right, space, enter, pause_key, f_key, r_key) = keys;
                if f_key {
                    self.fullscreen = !self.fullscreen;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
                }

                let mouse_logical = pointer_pos.map(|pos| (pos.x - origin.x) / scale);
                let mouse_moved = match (mouse_logical, self.last_mouse_x) {
                    (Some(m), Some(last)) => (m - last).abs() > 0.5,
                    (Some(_), None) => true,
                    _ => false,
                };
                if mouse_logical.is_some() {
                    self.last_mouse_x = mouse_logical;
                }

                // Buttons are drawn manually; collect (rect, action) then act.
                #[derive(Clone, Copy, PartialEq)]
                enum Act {
                    Start,
                    Resume,
                    Restart,
                    NextLevel,
                    Menu,
                    Diff(Difficulty),
                    Fullscreen,
                }
                let mut buttons: Vec<(egui::Rect, String, Act, bool)> = Vec::new();
                let mut add_button = |x: f32, y: f32, w: f32, label: &str, act: Act, primary: bool| {
                    buttons.push((rect(x, y, w, 44.0), label.to_string(), act, primary));
                };

                match self.game.state {
                    State::Menu => {
                        add_button(300.0, 356.0, 200.0, "PLAY", Act::Start, true);
                        for (i, d) in [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard]
                            .iter()
                            .enumerate()
                        {
                            add_button(
                                250.0 + i as f32 * 104.0,
                                420.0,
                                96.0,
                                d.label(),
                                Act::Diff(*d),
                                self.game.difficulty == *d,
                            );
                        }
                        add_button(300.0, 478.0, 200.0, "Fullscreen (F)", Act::Fullscreen, false);
                    }
                    State::Paused => {
                        add_button(300.0, 330.0, 200.0, "Resume", Act::Resume, true);
                        add_button(300.0, 388.0, 200.0, "Restart", Act::Restart, false);
                        add_button(300.0, 446.0, 200.0, "Menu", Act::Menu, false);
                    }
                    State::LevelClear => {
                        add_button(290.0, 360.0, 220.0, "Next level", Act::NextLevel, true);
                    }
                    State::GameOver | State::Win => {
                        add_button(300.0, 400.0, 200.0, "Play again", Act::Restart, true);
                        add_button(300.0, 458.0, 200.0, "Menu", Act::Menu, false);
                    }
                    _ => {}
                }

                let mut action: Option<Act> = None;
                if clicked {
                    if let Some(pos) = pointer_pos {
                        for (r, _, act, _) in &buttons {
                            if r.contains(pos) {
                                action = Some(*act);
                            }
                        }
                    }
                }
                if enter || space {
                    match self.game.state {
                        State::Menu => action = Some(Act::Start),
                        State::LevelClear => action = Some(Act::NextLevel),
                        State::GameOver | State::Win => action = Some(Act::Restart),
                        State::Paused => action = Some(Act::Resume),
                        _ => {}
                    }
                }
                if pause_key {
                    self.game.toggle_pause();
                }
                if r_key && matches!(self.game.state, State::Playing | State::Paused | State::Ready) {
                    action = Some(Act::Restart);
                }
                match action {
                    Some(Act::Start) | Some(Act::Restart) => self.game.start(),
                    Some(Act::Resume) => self.game.toggle_pause(),
                    Some(Act::NextLevel) => self.game.next_level(),
                    Some(Act::Menu) => {
                        self.game = Game::new(
                            self.game.difficulty,
                            self.game.high_score,
                            0x12345678,
                        );
                    }
                    Some(Act::Diff(d)) => {
                        self.game.difficulty = d;
                        self.game.lives = d.lives();
                    }
                    Some(Act::Fullscreen) => {
                        self.fullscreen = !self.fullscreen;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
                    }
                    None => {}
                }

                // Launch / fire.
                if (space || clicked) && self.game.state == State::Ready && action.is_none() {
                    self.game.launch();
                } else if (space || clicked) && self.game.state == State::Playing {
                    self.game.fire_laser();
                }

                // ---- simulate ----
                let dt = ctx.input(|i| i.stable_dt).min(0.05);
                let mut input = Input {
                    mouse_x: if mouse_moved { mouse_logical } else { None },
                    left,
                    right,
                };
                if self.autostart {
                    if let Some(b) = self.game.balls.first() {
                        input.mouse_x = Some(b.x);
                    }
                }
                self.game.update(dt, input);
                self.persist();

                // ---- draw playfield ----
                painter.rect_filled(
                    rect(0.0, 0.0, LOGICAL_W, LOGICAL_H),
                    0.0,
                    egui::Color32::from_rgb(13, 16, 32),
                );
                // Subtle starfield dots (fixed pattern, cheap).
                for i in 0..70 {
                    let sx = ((i * 137) % 760) as f32 + 20.0;
                    let sy = ((i * 89) % 540) as f32 + HUD_OFFSET + 30.0;
                    painter.circle_filled(
                        p(sx, sy),
                        1.3 * scale,
                        egui::Color32::from_rgba_unmultiplied(160, 175, 220, 70),
                    );
                }
                // Walls.
                let wall_c = egui::Color32::from_rgb(52, 60, 96);
                painter.rect_filled(play_rect(0.0, 0.0, WALL, HEIGHT), 0.0, wall_c);
                painter.rect_filled(play_rect(WIDTH - WALL, 0.0, WALL, HEIGHT), 0.0, wall_c);
                painter.rect_filled(play_rect(0.0, 0.0, WIDTH, WALL), 0.0, wall_c);

                // Bricks.
                for br in &self.game.bricks {
                    if !br.alive {
                        continue;
                    }
                    let r = play_rect(br.x, br.y, br.w, br.h);
                    if br.hp < 0 {
                        painter.rect_filled(r, 4.0 * scale, egui::Color32::from_rgb(90, 96, 120));
                        painter.rect_stroke(
                            r,
                            4.0 * scale,
                            egui::Stroke::new(1.5 * scale, egui::Color32::from_rgb(140, 148, 175)),
                            egui::StrokeKind::Inside,
                        );
                    } else {
                        let mut c = row_color(br.row);
                        if br.hp == 3 {
                            c = c.gamma_multiply(0.75);
                        } else if br.hp == 2 {
                            c = c.gamma_multiply(0.9);
                        }
                        painter.rect_filled(r, 4.0 * scale, c);
                        // Top highlight + HP pips.
                        let hi = egui::Rect::from_min_size(
                            r.min + egui::vec2(3.0 * scale, 2.5 * scale),
                            egui::vec2(r.width() - 6.0 * scale, 4.0 * scale),
                        );
                        painter.rect_filled(
                            hi,
                            2.0 * scale,
                            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 90),
                        );
                        for pip in 0..br.hp {
                            painter.circle_filled(
                                egui::pos2(
                                    r.center().x + (pip as f32 - (br.hp as f32 - 1.0) / 2.0) * 9.0 * scale,
                                    r.center().y + 4.0 * scale,
                                ),
                                2.2 * scale,
                                egui::Color32::from_rgba_unmultiplied(0, 0, 0, 110),
                            );
                        }
                    }
                }

                // Particles.
                for part in &self.game.particles {
                    let t = 1.0 - part.life / part.max_life;
                    let c = row_color(part.row);
                    painter.circle_filled(
                        play(part.x, part.y),
                        (3.0 * t + 0.5) * scale,
                        egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (t * 230.0) as u8),
                    );
                }

                // Falling power-ups: labelled capsules.
                for f in &self.game.falling {
                    let r = play_rect(f.x - 30.0, f.y - 11.0, 60.0, 22.0);
                    painter.rect_filled(r, 11.0 * scale, power_color(f.kind));
                    painter.text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        f.kind.label(),
                        mono(11.0),
                        egui::Color32::from_rgb(12, 14, 26),
                    );
                }

                // Laser bolts.
                for bolt in &self.game.bolts {
                    painter.rect_filled(
                        play_rect(bolt.x - 2.0, bolt.y - 9.0, 4.0, 14.0),
                        2.0 * scale,
                        egui::Color32::from_rgb(255, 110, 110),
                    );
                }

                // Paddle.
                let pw = self.game.paddle_w;
                let pr = play_rect(self.game.paddle_x - pw / 2.0, PADDLE_Y, pw, PADDLE_H);
                painter.rect_filled(pr, 7.0 * scale, egui::Color32::from_rgb(235, 240, 255));
                painter.rect_filled(
                    egui::Rect::from_min_size(
                        pr.min + egui::vec2(4.0 * scale, 2.0 * scale),
                        egui::vec2(pr.width() - 8.0 * scale, 4.0 * scale),
                    ),
                    2.0 * scale,
                    egui::Color32::from_rgb(17, 174, 219),
                );
                if self.game.laser_timer > 0.0 {
                    for side in [-1.0f32, 1.0] {
                        painter.rect_filled(
                            play_rect(
                                self.game.paddle_x + side * (pw / 2.0 - 8.0) - 4.0,
                                PADDLE_Y - 8.0,
                                8.0,
                                8.0,
                            ),
                            2.0 * scale,
                            egui::Color32::from_rgb(255, 90, 90),
                        );
                    }
                }

                // Balls with a soft glow.
                for b in &self.game.balls {
                    painter.circle_filled(
                        play(b.x, b.y),
                        BALL_R * 1.9 * scale,
                        egui::Color32::from_rgba_unmultiplied(255, 220, 120, 45),
                    );
                    painter.circle_filled(
                        play(b.x, b.y),
                        BALL_R * scale,
                        egui::Color32::from_rgb(255, 238, 170),
                    );
                    painter.circle_filled(
                        play(b.x - 2.5, b.y - 2.5),
                        BALL_R * 0.38 * scale,
                        egui::Color32::WHITE,
                    );
                }

                // ---- HUD ----
                painter.text(
                    p(WALL + 4.0, 22.0),
                    egui::Align2::LEFT_CENTER,
                    format!("SCORE {:06}", self.game.score),
                    mono(19.0),
                    white,
                );
                painter.text(
                    p(WIDTH / 2.0, 22.0),
                    egui::Align2::CENTER_CENTER,
                    format!("LEVEL {} / {}", self.game.level + 1, LEVELS.len()),
                    mono(17.0),
                    dim,
                );
                let hearts = format!("LIVES {}", self.game.lives);
                painter.text(
                    p(WIDTH - WALL - 4.0, 22.0),
                    egui::Align2::RIGHT_CENTER,
                    format!("{hearts}  BEST {:06}", self.game.high_score),
                    mono(17.0),
                    egui::Color32::from_rgb(255, 140, 165),
                );
                if self.game.combo >= 3 && self.game.state == State::Playing {
                    painter.text(
                        play(WIDTH / 2.0, 52.0),
                        egui::Align2::CENTER_CENTER,
                        format!("COMBO ×{}", self.game.combo),
                        font(21.0),
                        egui::Color32::from_rgb(255, 209, 102),
                    );
                }
                if self.game.message_timer > 0.0 && !self.game.message.is_empty() {
                    painter.text(
                        play(WIDTH / 2.0, HEIGHT - 110.0),
                        egui::Align2::CENTER_CENTER,
                        &self.game.message,
                        font(24.0),
                        egui::Color32::from_rgb(255, 209, 102),
                    );
                }
                // Active power-up timers.
                let mut timers: Vec<String> = Vec::new();
                if self.game.wide_timer > 0.0 {
                    timers.push(format!("WIDE {:.0}s", self.game.wide_timer));
                }
                if self.game.laser_timer > 0.0 {
                    timers.push(format!("LASER {:.0}s", self.game.laser_timer));
                }
                if self.game.slow_timer > 0.0 {
                    timers.push(format!("SLOW {:.0}s", self.game.slow_timer));
                }
                if !timers.is_empty() {
                    painter.text(
                        p(WIDTH / 2.0, LOGICAL_H - 14.0),
                        egui::Align2::CENTER_CENTER,
                        timers.join("   "),
                        mono(13.0),
                        egui::Color32::from_rgb(120, 220, 200),
                    );
                }
                // Version badge.
                painter.text(
                    p(LOGICAL_W - 8.0, LOGICAL_H - 12.0),
                    egui::Align2::RIGHT_CENTER,
                    format!("v{VERSION}"),
                    mono(11.0),
                    dim,
                );

                // ---- overlays ----
                let overlay = |painter: &egui::Painter| {
                    painter.rect_filled(
                        rect(0.0, 0.0, LOGICAL_W, LOGICAL_H),
                        0.0,
                        egui::Color32::from_rgba_unmultiplied(8, 10, 22, 205),
                    );
                };
                match self.game.state {
                    State::Menu => {
                        overlay(&painter);
                        // Title bricks.
                        for i in 0..6 {
                            let r = rect(250.0 + i as f32 * 52.0, 120.0, 46.0, 20.0);
                            painter.rect_filled(r, 4.0 * scale, row_color(i));
                        }
                        painter.text(
                            p(400.0, 196.0),
                            egui::Align2::CENTER_CENTER,
                            "BLOCKBREAKER",
                            font(56.0),
                            white,
                        );
                        painter.text(
                            p(400.0, 238.0),
                            egui::Align2::CENTER_CENTER,
                            "Smash every brick. Don't drop the ball.",
                            font(19.0),
                            dim,
                        );
                        painter.text(
                            p(400.0, 282.0),
                            egui::Align2::CENTER_CENTER,
                            format!(
                                "6 levels  •  power-ups  •  combos  •  best {:06}",
                                self.game.high_score
                            ),
                            mono(15.0),
                            egui::Color32::from_rgb(120, 220, 200),
                        );
                        painter.text(
                            p(400.0, 560.0),
                            egui::Align2::CENTER_CENTER,
                            "Mouse or Arrow keys / A D to move  •  Space/click launch + fire lasers",
                            font(15.0),
                            dim,
                        );
                        painter.text(
                            p(400.0, 586.0),
                            egui::Align2::CENTER_CENTER,
                            "P pause  •  F fullscreen  •  R restart",
                            font(15.0),
                            dim,
                        );
                    }
                    State::Ready => {
                        painter.text(
                            play(WIDTH / 2.0, HEIGHT - 150.0),
                            egui::Align2::CENTER_CENTER,
                            "Space or click to launch",
                            font(22.0),
                            white,
                        );
                    }
                    State::Paused => {
                        overlay(&painter);
                        painter.text(p(400.0, 250.0), egui::Align2::CENTER_CENTER, "PAUSED", font(46.0), white);
                    }
                    State::LevelClear => {
                        overlay(&painter);
                        painter.text(
                            p(400.0, 250.0),
                            egui::Align2::CENTER_CENTER,
                            format!("LEVEL {} CLEAR!", self.game.level + 1),
                            font(44.0),
                            egui::Color32::from_rgb(6, 214, 160),
                        );
                        painter.text(
                            p(400.0, 302.0),
                            egui::Align2::CENTER_CENTER,
                            format!("Score {:06}   Best combo ×{}", self.game.score, self.game.best_combo),
                            mono(18.0),
                            white,
                        );
                    }
                    State::GameOver => {
                        overlay(&painter);
                        painter.text(
                            p(400.0, 240.0),
                            egui::Align2::CENTER_CENTER,
                            "GAME OVER",
                            font(50.0),
                            egui::Color32::from_rgb(239, 71, 111),
                        );
                        painter.text(
                            p(400.0, 300.0),
                            egui::Align2::CENTER_CENTER,
                            format!(
                                "Score {:06}   Best {:06}   Level {}",
                                self.game.score,
                                self.game.high_score,
                                self.game.level + 1
                            ),
                            mono(18.0),
                            white,
                        );
                    }
                    State::Win => {
                        overlay(&painter);
                        painter.text(
                            p(400.0, 240.0),
                            egui::Align2::CENTER_CENTER,
                            "YOU WIN!",
                            font(50.0),
                            egui::Color32::from_rgb(255, 209, 102),
                        );
                        painter.text(
                            p(400.0, 300.0),
                            egui::Align2::CENTER_CENTER,
                            format!(
                                "All {} levels cleared!  Score {:06}   Best combo ×{}",
                                LEVELS.len(),
                                self.game.score,
                                self.game.best_combo
                            ),
                            mono(17.0),
                            white,
                        );
                    }
                    State::Playing => {}
                }

                // Buttons on top.
                for (r, label, _, primary) in &buttons {
                    let hovered = pointer_pos.map(|pos| r.contains(pos)).unwrap_or(false);
                    let bg = if *primary {
                        if hovered {
                            egui::Color32::from_rgb(30, 200, 170)
                        } else {
                            egui::Color32::from_rgb(6, 180, 150)
                        }
                    } else if hovered {
                        egui::Color32::from_rgb(62, 72, 115)
                    } else {
                        egui::Color32::from_rgb(38, 44, 74)
                    };
                    painter.rect_filled(*r, 10.0 * scale, bg);
                    painter.text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        font(18.0),
                        if *primary {
                            egui::Color32::from_rgb(8, 20, 18)
                        } else {
                            white
                        },
                    );
                }
            });
    }
}

fn make_icon() -> egui::IconData {
    // 64x64: dark background, rows of coloured bricks, paddle + ball.
    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];
    let palette: [(u8, u8, u8); 4] = [
        (239, 71, 111),
        (255, 209, 102),
        (6, 214, 160),
        (17, 174, 219),
    ];
    for y in 0..size {
        for x in 0..size {
            let i = (y * size + x) * 4;
            let (mut r, mut g, mut b) = (13u8, 16u8, 32u8);
            if (8..36).contains(&y) && (6..58).contains(&x) {
                let row = (y - 8) / 7;
                let col = (x - 6) / 13;
                if (y - 8) % 7 < 5 && (x - 6) % 13 < 11 && col < 4 {
                    let c = palette[(row + col) % 4];
                    r = c.0;
                    g = c.1;
                    b = c.2;
                }
            }
            if (52..57).contains(&y) && (18..46).contains(&x) {
                r = 235;
                g = 240;
                b = 255;
            }
            let dx = x as i32 - 32;
            let dy = y as i32 - 44;
            if dx * dx + dy * dy <= 16 {
                r = 255;
                g = 238;
                b = 170;
            }
            rgba[i] = r;
            rgba[i + 1] = g;
            rgba[i + 2] = b;
            rgba[i + 3] = 255;
        }
    }
    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

fn main() -> eframe::Result<()> {
    // Single instance: hold an exclusive lock file for our lifetime.
    let lock_path = std::env::temp_dir().join("blockbreaker.lock");
    let lock_file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&lock_path)
        .ok();
    if let Some(f) = &lock_file {
        use fs2::FileExt;
        if f.try_lock_exclusive().is_err() {
            eprintln!("BlockBreaker is already running.");
            return Ok(());
        }
        let _ = writeln!(&mut f.try_clone().unwrap(), "{}", std::process::id());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("BlockBreaker")
            .with_inner_size([880.0, 708.0])
            .with_min_inner_size([480.0, 386.0])
            .with_icon(make_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "BlockBreaker",
        options,
        Box::new(|_cc| Ok(Box::new(App::new(lock_file)))),
    )
}
