//! BlockBreaker game logic: physics, bricks, levels, power-ups, scoring.
//! Pure logic with no rendering dependency, so it is unit-testable headless.

pub const WIDTH: f32 = 800.0;
pub const HEIGHT: f32 = 600.0;
pub const WALL: f32 = 16.0; // side/top wall thickness (playfield inset)
pub const HUD_H: f32 = 0.0; // HUD is drawn by the UI above the playfield
pub const PADDLE_Y: f32 = HEIGHT - 42.0;
pub const PADDLE_H: f32 = 14.0;
pub const PADDLE_W: f32 = 110.0;
pub const BALL_R: f32 = 8.0;
pub const BRICK_TOP: f32 = 84.0;
pub const BRICK_H: f32 = 24.0;
pub const BRICK_GAP: f32 = 4.0;
pub const COLS: usize = 12;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
}
impl Difficulty {
    pub fn ball_speed(self) -> f32 {
        match self {
            Difficulty::Easy => 330.0,
            Difficulty::Normal => 410.0,
            Difficulty::Hard => 500.0,
        }
    }
    pub fn lives(self) -> u32 {
        match self {
            Difficulty::Easy => 5,
            Difficulty::Normal => 3,
            Difficulty::Hard => 3,
        }
    }
    pub fn score_mult(self) -> u32 {
        match self {
            Difficulty::Easy => 1,
            Difficulty::Normal => 2,
            Difficulty::Hard => 3,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "Easy",
            Difficulty::Normal => "Normal",
            Difficulty::Hard => "Hard",
        }
    }
    pub fn from_label(s: &str) -> Difficulty {
        match s {
            "Easy" => Difficulty::Easy,
            "Hard" => Difficulty::Hard,
            _ => Difficulty::Normal,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Menu,
    Ready, // ball stuck to paddle, waiting for launch
    Playing,
    Paused,
    LevelClear,
    GameOver,
    Win,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PowerKind {
    Wide,
    Multi,
    Slow,
    Life,
    Laser,
}
impl PowerKind {
    pub fn label(self) -> &'static str {
        match self {
            PowerKind::Wide => "WIDE",
            PowerKind::Multi => "MULTI",
            PowerKind::Slow => "SLOW",
            PowerKind::Life => "+LIFE",
            PowerKind::Laser => "LASER",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
}
impl Ball {
    pub fn speed(&self) -> f32 {
        (self.vx * self.vx + self.vy * self.vy).sqrt()
    }
    pub fn set_speed(&mut self, s: f32) {
        let cur = self.speed();
        if cur > 0.01 {
            self.vx *= s / cur;
            self.vy *= s / cur;
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Brick {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub hp: i32, // -1 = unbreakable
    pub row: usize,
    pub alive: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Falling {
    pub x: f32,
    pub y: f32,
    pub kind: PowerKind,
}

#[derive(Clone, Copy, Debug)]
pub struct Bolt {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub row: usize,
}

/// Level layouts. 12 columns. '.' empty, '1'..'3' brick HP, 'X' unbreakable.
pub const LEVELS: &[&[&str]] = &[
    &[
        "111111111111",
        "111111111111",
        "222222222222",
        "111111111111",
        "111111111111",
    ],
    &[
        "1.1.1.1.1.1.",
        ".1.1.1.1.1.1",
        "222222222222",
        "1.1.1.1.1.1.",
        ".2.2.2.2.2.2",
        "111111111111",
    ],
    &[
        "....3333....",
        "..33....33..",
        ".3..XXXX..3.",
        ".3..X..X..3.",
        "..33....33..",
        "....3333....",
        "222222222222",
    ],
    &[
        "121212121212",
        "212121212121",
        "1212XXXX2121",
        "212121212121",
        "121212121212",
        "333333333333",
    ],
    &[
        "X..........X",
        ".3333333333.",
        ".3.2.2.2.2.3",
        ".3.222222.3.",
        ".3.2.XX.2.3.",
        ".3333333333.",
        "111111111111",
    ],
    &[
        "333333333333",
        "322222222223",
        "321111111123",
        "3211XXXX1123",
        "321111111123",
        "322222222223",
        "333333333333",
    ],
];

pub fn brick_width() -> f32 {
    (WIDTH - WALL * 2.0 - BRICK_GAP * (COLS as f32 + 1.0)) / COLS as f32
}

pub fn build_level(index: usize) -> Vec<Brick> {
    let layout = LEVELS[index % LEVELS.len()];
    let bw = brick_width();
    let mut bricks = Vec::new();
    for (row, line) in layout.iter().enumerate() {
        for (col, ch) in line.chars().enumerate() {
            let hp = match ch {
                '.' => continue,
                'X' => -1,
                '1' => 1,
                '2' => 2,
                '3' => 3,
                _ => continue,
            };
            bricks.push(Brick {
                x: WALL + BRICK_GAP + col as f32 * (bw + BRICK_GAP),
                y: BRICK_TOP + row as f32 * (BRICK_H + BRICK_GAP),
                w: bw,
                h: BRICK_H,
                hp,
                row,
                alive: true,
            });
        }
    }
    bricks
}

/// Small deterministic RNG (xorshift64) — no rand dependency needed.
pub struct Rng(pub u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.max(1))
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    pub fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.f32() * (hi - lo)
    }
}

#[derive(Clone, Copy, Default)]
pub struct Input {
    /// Target paddle centre x from mouse, if the mouse moved.
    pub mouse_x: Option<f32>,
    pub left: bool,
    pub right: bool,
}

pub struct Game {
    pub state: State,
    pub difficulty: Difficulty,
    pub level: usize, // 0-based
    pub score: u32,
    pub high_score: u32,
    pub lives: u32,
    pub combo: u32,
    pub best_combo: u32,
    pub paddle_x: f32, // centre
    pub paddle_w: f32,
    pub balls: Vec<Ball>,
    pub bricks: Vec<Brick>,
    pub falling: Vec<Falling>,
    pub bolts: Vec<Bolt>,
    pub particles: Vec<Particle>,
    pub wide_timer: f32,
    pub laser_timer: f32,
    pub slow_timer: f32,
    pub laser_cooldown: f32,
    pub message: String,
    pub message_timer: f32,
    rng: Rng,
}

impl Game {
    pub fn new(difficulty: Difficulty, high_score: u32, seed: u64) -> Game {
        let mut g = Game {
            state: State::Menu,
            difficulty,
            level: 0,
            score: 0,
            high_score,
            lives: difficulty.lives(),
            combo: 0,
            best_combo: 0,
            paddle_x: WIDTH / 2.0,
            paddle_w: PADDLE_W,
            balls: Vec::new(),
            bricks: build_level(0),
            falling: Vec::new(),
            bolts: Vec::new(),
            particles: Vec::new(),
            wide_timer: 0.0,
            laser_timer: 0.0,
            slow_timer: 0.0,
            laser_cooldown: 0.0,
            message: String::new(),
            message_timer: 0.0,
            rng: Rng::new(seed),
        };
        g.reset_ball_on_paddle();
        g
    }

    pub fn start(&mut self) {
        self.level = 0;
        self.score = 0;
        self.combo = 0;
        self.best_combo = 0;
        self.lives = self.difficulty.lives();
        self.load_level(0);
        self.state = State::Ready;
    }

    pub fn load_level(&mut self, index: usize) {
        self.level = index;
        self.bricks = build_level(index);
        self.falling.clear();
        self.bolts.clear();
        self.particles.clear();
        self.wide_timer = 0.0;
        self.laser_timer = 0.0;
        self.slow_timer = 0.0;
        self.paddle_w = PADDLE_W;
        self.combo = 0;
        self.reset_ball_on_paddle();
    }

    fn reset_ball_on_paddle(&mut self) {
        self.balls = vec![Ball {
            x: self.paddle_x,
            y: PADDLE_Y - BALL_R - 1.0,
            vx: 0.0,
            vy: 0.0,
        }];
    }

    pub fn base_speed(&self) -> f32 {
        let mut s = self.difficulty.ball_speed() + self.level as f32 * 22.0;
        if self.slow_timer > 0.0 {
            s *= 0.65;
        }
        s.min(720.0)
    }

    pub fn launch(&mut self) {
        if self.state != State::Ready {
            return;
        }
        let speed = self.base_speed();
        let angle = self.rng.range(-0.45, 0.45); // radians from vertical
        for b in &mut self.balls {
            b.vx = speed * angle.sin();
            b.vy = -speed * angle.cos();
        }
        self.state = State::Playing;
    }

    pub fn toggle_pause(&mut self) {
        match self.state {
            State::Playing | State::Ready => self.state = State::Paused,
            State::Paused => {
                self.state = if self.balls.iter().all(|b| b.vy == 0.0) {
                    State::Ready
                } else {
                    State::Playing
                }
            }
            _ => {}
        }
    }

    pub fn fire_laser(&mut self) {
        if self.state != State::Playing || self.laser_timer <= 0.0 || self.laser_cooldown > 0.0 {
            return;
        }
        self.laser_cooldown = 0.22;
        let half = self.paddle_w / 2.0 - 8.0;
        self.bolts.push(Bolt {
            x: self.paddle_x - half,
            y: PADDLE_Y - 6.0,
        });
        self.bolts.push(Bolt {
            x: self.paddle_x + half,
            y: PADDLE_Y - 6.0,
        });
    }

    fn say(&mut self, msg: &str) {
        self.message = msg.to_string();
        self.message_timer = 1.6;
    }

    fn breakable_left(&self) -> usize {
        self.bricks.iter().filter(|b| b.alive && b.hp > 0).count()
    }

    fn award(&mut self, base: u32) {
        self.combo += 1;
        self.best_combo = self.best_combo.max(self.combo);
        let combo_bonus = (self.combo.saturating_sub(1)).min(9) * 5;
        self.score += (base + combo_bonus) * self.difficulty.score_mult();
        if self.score > self.high_score {
            self.high_score = self.score;
        }
    }

    fn spawn_particles(&mut self, x: f32, y: f32, row: usize) {
        for _ in 0..14 {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let sp = self.rng.range(40.0, 230.0);
            self.particles.push(Particle {
                x,
                y,
                vx: a.cos() * sp,
                vy: a.sin() * sp - 40.0,
                life: 0.0,
                max_life: self.rng.range(0.35, 0.8),
                row,
            });
        }
        if self.particles.len() > 600 {
            self.particles.drain(0..self.particles.len() - 600);
        }
    }

    fn maybe_drop_powerup(&mut self, x: f32, y: f32) {
        if self.rng.f32() > 0.20 {
            return;
        }
        let kind = match self.rng.next_u64() % 5 {
            0 => PowerKind::Wide,
            1 => PowerKind::Multi,
            2 => PowerKind::Slow,
            3 => PowerKind::Life,
            _ => PowerKind::Laser,
        };
        self.falling.push(Falling { x, y, kind });
    }

    fn apply_powerup(&mut self, kind: PowerKind) {
        self.score += 25 * self.difficulty.score_mult();
        match kind {
            PowerKind::Wide => {
                self.wide_timer = 14.0;
                self.say("WIDE PADDLE!");
            }
            PowerKind::Slow => {
                self.slow_timer = 10.0;
                let s = self.base_speed();
                for b in &mut self.balls {
                    b.set_speed(s);
                }
                self.say("SLOW BALL!");
            }
            PowerKind::Life => {
                self.lives = (self.lives + 1).min(9);
                self.say("EXTRA LIFE!");
            }
            PowerKind::Laser => {
                self.laser_timer = 12.0;
                self.say("LASERS! Space / click to fire");
            }
            PowerKind::Multi => {
                let existing: Vec<Ball> = self.balls.clone();
                for b in existing {
                    if self.balls.len() >= 6 {
                        break;
                    }
                    let speed = b.speed().max(self.base_speed());
                    for sign in [-1.0f32, 1.0] {
                        if self.balls.len() >= 6 {
                            break;
                        }
                        let (sin, cos) = (0.5f32 * sign).sin_cos();
                        self.balls.push(Ball {
                            x: b.x,
                            y: b.y,
                            vx: b.vx * cos - b.vy * sin,
                            vy: b.vx * sin + b.vy * cos,
                        });
                        let n = self.balls.len() - 1;
                        self.balls[n].set_speed(speed);
                    }
                }
                self.say("MULTI-BALL!");
            }
        }
        if self.score > self.high_score {
            self.high_score = self.score;
        }
    }

    fn hit_brick(&mut self, idx: usize) {
        if self.bricks[idx].hp < 0 {
            return; // unbreakable
        }
        self.bricks[idx].hp -= 1;
        let (cx, cy, row) = (
            self.bricks[idx].x + self.bricks[idx].w / 2.0,
            self.bricks[idx].y + self.bricks[idx].h / 2.0,
            self.bricks[idx].row,
        );
        if self.bricks[idx].hp <= 0 {
            self.bricks[idx].alive = false;
            self.award(50);
            self.spawn_particles(cx, cy, row);
            self.maybe_drop_powerup(cx, cy);
        } else {
            self.award(10);
            self.spawn_particles(cx, cy, row);
        }
    }

    /// Advance the game. dt is clamped and sub-stepped so a fast ball
    /// cannot tunnel through bricks or the paddle.
    pub fn update(&mut self, dt: f32, input: Input) {
        let dt = dt.clamp(0.0, 0.05);
        if self.message_timer > 0.0 {
            self.message_timer -= dt;
        }
        // Particles always animate (menu backdrop included).
        for p in &mut self.particles {
            p.life += dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vy += 520.0 * dt;
        }
        self.particles.retain(|p| p.life < p.max_life);

        if !matches!(self.state, State::Playing | State::Ready) {
            return;
        }

        // Paddle movement: mouse wins, keys otherwise.
        if let Some(mx) = input.mouse_x {
            self.paddle_x = mx;
        }
        let key_speed = 620.0;
        if input.left {
            self.paddle_x -= key_speed * dt;
        }
        if input.right {
            self.paddle_x += key_speed * dt;
        }
        let half = self.paddle_w / 2.0;
        self.paddle_x = self
            .paddle_x
            .clamp(WALL + half, WIDTH - WALL - half);

        // Power-up timers.
        if self.wide_timer > 0.0 {
            self.wide_timer -= dt;
        }
        if self.laser_timer > 0.0 {
            self.laser_timer -= dt;
        }
        if self.laser_cooldown > 0.0 {
            self.laser_cooldown -= dt;
        }
        if self.slow_timer > 0.0 {
            self.slow_timer -= dt;
            if self.slow_timer <= 0.0 {
                let s = self.base_speed();
                for b in &mut self.balls {
                    if b.speed() > 0.0 {
                        b.set_speed(s);
                    }
                }
            }
        }
        self.paddle_w = if self.wide_timer > 0.0 {
            PADDLE_W * 1.6
        } else {
            PADDLE_W
        };

        if self.state == State::Ready {
            for b in &mut self.balls {
                b.x = self.paddle_x;
                b.y = PADDLE_Y - BALL_R - 1.0;
            }
            return;
        }

        // Falling power-ups.
        let mut caught: Vec<PowerKind> = Vec::new();
        self.falling.retain_mut(|f| {
            f.y += 190.0 * dt;
            if f.y > HEIGHT + 20.0 {
                return false;
            }
            if f.y >= PADDLE_Y - 8.0
                && f.y <= PADDLE_Y + PADDLE_H + 10.0
                && (f.x - self.paddle_x).abs() <= self.paddle_w / 2.0 + 14.0
            {
                caught.push(f.kind);
                return false;
            }
            true
        });
        for kind in caught {
            self.apply_powerup(kind);
        }

        // Laser bolts.
        let mut bolt_hits: Vec<usize> = Vec::new();
        self.bolts.retain_mut(|bolt| {
            bolt.y -= 560.0 * dt;
            if bolt.y < WALL {
                return false;
            }
            for (i, br) in self.bricks.iter().enumerate() {
                if br.alive
                    && bolt.x >= br.x
                    && bolt.x <= br.x + br.w
                    && bolt.y >= br.y
                    && bolt.y <= br.y + br.h
                {
                    if br.hp > 0 {
                        bolt_hits.push(i);
                    }
                    return false;
                }
            }
            true
        });
        for i in bolt_hits {
            if self.bricks[i].alive {
                self.hit_brick(i);
            }
        }
        if self.check_level_clear() {
            return;
        }

        // Balls, sub-stepped.
        let steps = ((dt / (1.0 / 480.0)).ceil() as usize).clamp(1, 24);
        let sdt = dt / steps as f32;
        for _ in 0..steps {
            if self.state != State::Playing {
                break;
            }
            self.step_balls(sdt);
        }
        self.balls.retain(|b| b.y - BALL_R <= HEIGHT);
        if self.state == State::Playing && self.balls.is_empty() {
            self.lose_life();
        }
    }

    fn check_level_clear(&mut self) -> bool {
        if self.state == State::Playing && self.breakable_left() == 0 {
            self.score += 500 * self.difficulty.score_mult();
            if self.score > self.high_score {
                self.high_score = self.score;
            }
            if self.level + 1 >= LEVELS.len() {
                self.state = State::Win;
            } else {
                self.state = State::LevelClear;
            }
            return true;
        }
        false
    }

    pub fn next_level(&mut self) {
        if self.state == State::LevelClear {
            let n = self.level + 1;
            self.load_level(n);
            self.state = State::Ready;
        }
    }

    fn lose_life(&mut self) {
        self.combo = 0;
        if self.lives > 1 {
            self.lives -= 1;
            self.wide_timer = 0.0;
            self.laser_timer = 0.0;
            self.slow_timer = 0.0;
            self.paddle_w = PADDLE_W;
            self.falling.clear();
            self.bolts.clear();
            self.reset_ball_on_paddle();
            self.state = State::Ready;
            self.say("Ball lost!");
        } else {
            self.lives = 0;
            self.state = State::GameOver;
        }
    }

    fn step_balls(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.balls.len() {
            let mut b = self.balls[i];
            b.x += b.vx * dt;
            b.y += b.vy * dt;

            // Walls.
            if b.x - BALL_R < WALL {
                b.x = WALL + BALL_R;
                b.vx = b.vx.abs();
            }
            if b.x + BALL_R > WIDTH - WALL {
                b.x = WIDTH - WALL - BALL_R;
                b.vx = -b.vx.abs();
            }
            if b.y - BALL_R < WALL {
                b.y = WALL + BALL_R;
                b.vy = b.vy.abs();
            }

            // Paddle.
            let half = self.paddle_w / 2.0;
            if b.vy > 0.0
                && b.y + BALL_R >= PADDLE_Y
                && b.y + BALL_R <= PADDLE_Y + PADDLE_H + 14.0
                && b.x >= self.paddle_x - half - BALL_R
                && b.x <= self.paddle_x + half + BALL_R
            {
                let offset = ((b.x - self.paddle_x) / half).clamp(-1.0, 1.0);
                let speed = self.base_speed().max(b.speed());
                let angle = offset * 1.05; // up to ~60 degrees from vertical
                b.vx = speed * angle.sin();
                b.vy = -speed * angle.cos();
                b.y = PADDLE_Y - BALL_R - 0.5;
                self.combo = 0;
            }

            self.balls[i] = b;

            // Bricks: circle vs rect, reflect on the shallower axis.
            let mut hit: Option<usize> = None;
            for (bi, br) in self.bricks.iter().enumerate() {
                if !br.alive {
                    continue;
                }
                let cx = b.x.clamp(br.x, br.x + br.w);
                let cy = b.y.clamp(br.y, br.y + br.h);
                let dx = b.x - cx;
                let dy = b.y - cy;
                if dx * dx + dy * dy <= BALL_R * BALL_R {
                    hit = Some(bi);
                    break;
                }
            }
            if let Some(bi) = hit {
                let br = self.bricks[bi];
                let overlap_x = (BALL_R + br.w / 2.0) - (b.x - (br.x + br.w / 2.0)).abs();
                let overlap_y = (BALL_R + br.h / 2.0) - (b.y - (br.y + br.h / 2.0)).abs();
                let mut nb = self.balls[i];
                if overlap_x < overlap_y {
                    nb.vx = if b.x < br.x + br.w / 2.0 {
                        -nb.vx.abs()
                    } else {
                        nb.vx.abs()
                    };
                    nb.x += if b.x < br.x + br.w / 2.0 {
                        -overlap_x
                    } else {
                        overlap_x
                    };
                } else {
                    nb.vy = if b.y < br.y + br.h / 2.0 {
                        -nb.vy.abs()
                    } else {
                        nb.vy.abs()
                    };
                    nb.y += if b.y < br.y + br.h / 2.0 {
                        -overlap_y
                    } else {
                        overlap_y
                    };
                }
                // Never let the ball go near-horizontal and stall the game.
                let speed = nb.speed();
                if speed > 0.0 && nb.vy.abs() < speed * 0.28 {
                    nb.vy = speed * 0.28 * if nb.vy < 0.0 { -1.0 } else { 1.0 };
                    let vx_mag = (speed * speed - nb.vy * nb.vy).max(0.0).sqrt();
                    nb.vx = vx_mag * if nb.vx < 0.0 { -1.0 } else { 1.0 };
                }
                self.balls[i] = nb;
                self.hit_brick(bi);
                if self.check_level_clear() {
                    return;
                }
            }
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing_game() -> Game {
        let mut g = Game::new(Difficulty::Normal, 0, 42);
        g.start();
        g.launch();
        g
    }

    #[test]
    fn levels_have_breakable_bricks_and_12_cols() {
        assert_eq!(LEVELS.len(), 6);
        for (i, layout) in LEVELS.iter().enumerate() {
            for line in layout.iter() {
                assert_eq!(line.chars().count(), COLS, "level {i} row width");
            }
            let bricks = build_level(i);
            assert!(bricks.iter().any(|b| b.hp > 0), "level {i} breakable");
            for b in &bricks {
                assert!(b.x >= WALL && b.x + b.w <= WIDTH - WALL + 0.5);
                assert!(b.y + b.h < PADDLE_Y - 80.0);
            }
        }
    }

    #[test]
    fn launch_moves_ball_up_at_base_speed() {
        let g = playing_game();
        assert_eq!(g.state, State::Playing);
        assert!(g.balls[0].vy < 0.0);
        assert!((g.balls[0].speed() - g.base_speed()).abs() < 1.0);
    }

    #[test]
    fn ball_bounces_off_side_wall() {
        let mut g = playing_game();
        g.balls = vec![Ball { x: WALL + BALL_R + 2.0, y: 300.0, vx: -400.0, vy: -100.0 }];
        for _ in 0..10 {
            g.update(1.0 / 60.0, Input::default());
        }
        assert!(g.balls[0].vx > 0.0);
        assert!(g.balls[0].x >= WALL + BALL_R - 0.5);
    }

    #[test]
    fn paddle_bounce_angles_by_offset() {
        let mut g = playing_game();
        g.paddle_x = 400.0;
        // Hit near the right edge: ball should leave up-right.
        g.balls = vec![Ball {
            x: 400.0 + PADDLE_W / 2.0 - 4.0,
            y: PADDLE_Y - BALL_R - 4.0,
            vx: 0.0,
            vy: 410.0,
        }];
        for _ in 0..10 {
            g.update(1.0 / 60.0, Input::default());
            if g.balls[0].vy < 0.0 {
                break;
            }
        }
        assert!(g.balls[0].vy < 0.0, "ball bounced up");
        assert!(g.balls[0].vx > 100.0, "edge hit angles out, vx={}", g.balls[0].vx);
    }

    #[test]
    fn brick_hit_damages_scores_and_eventually_breaks() {
        let mut g = playing_game();
        let idx = g.bricks.iter().position(|b| b.hp == 1).unwrap();
        let (bx, by) = (g.bricks[idx].x + g.bricks[idx].w / 2.0, g.bricks[idx].y);
        let score_before = g.score;
        g.balls = vec![Ball { x: bx, y: by - BALL_R - 3.0, vx: 0.0, vy: 410.0 }];
        for _ in 0..20 {
            g.update(1.0 / 60.0, Input::default());
            if !g.bricks[idx].alive {
                break;
            }
        }
        assert!(!g.bricks[idx].alive, "1HP brick broke");
        assert!(g.score > score_before, "score increased");
        assert!(g.balls[0].vy < 0.0, "ball reflected up");
    }

    #[test]
    fn unbreakable_brick_survives() {
        let mut g = Game::new(Difficulty::Normal, 0, 7);
        g.start();
        g.load_level(2);
        g.state = State::Playing;
        let idx = g.bricks.iter().position(|b| b.hp < 0).unwrap();
        let (bx, by) = (g.bricks[idx].x + g.bricks[idx].w / 2.0, g.bricks[idx].y);
        g.balls = vec![Ball { x: bx, y: by - BALL_R - 3.0, vx: 0.0, vy: 410.0 }];
        for _ in 0..20 {
            g.update(1.0 / 60.0, Input::default());
        }
        assert!(g.bricks[idx].alive && g.bricks[idx].hp < 0);
    }

    #[test]
    fn losing_last_ball_costs_life_then_game_over() {
        let mut g = playing_game();
        g.lives = 2;
        g.balls = vec![Ball { x: 100.0, y: HEIGHT + 10.0, vx: 0.0, vy: 400.0 }];
        g.update(1.0 / 60.0, Input::default());
        assert_eq!(g.lives, 1);
        assert_eq!(g.state, State::Ready);
        g.launch();
        g.balls = vec![Ball { x: 100.0, y: HEIGHT + 10.0, vx: 0.0, vy: 400.0 }];
        g.update(1.0 / 60.0, Input::default());
        assert_eq!(g.state, State::GameOver);
        assert_eq!(g.lives, 0);
    }

    #[test]
    fn clearing_bricks_advances_and_final_level_wins() {
        let mut g = playing_game();
        for b in &mut g.bricks {
            if b.hp > 0 {
                b.alive = false;
            }
        }
        g.balls = vec![Ball { x: 400.0, y: 300.0, vx: 0.0, vy: -410.0 }];
        // Trigger a brick-area check via laser path is complex; use update
        // after leaving one brick and breaking it with a bolt instead.
        g.bricks[0].alive = true;
        g.bricks[0].hp = 1;
        g.laser_timer = 5.0;
        g.paddle_x = g.bricks[0].x + g.bricks[0].w / 2.0 + (PADDLE_W / 2.0 - 8.0);
        g.fire_laser();
        for _ in 0..240 {
            g.update(1.0 / 60.0, Input::default());
            if g.state != State::Playing {
                break;
            }
        }
        assert_eq!(g.state, State::LevelClear);
        g.next_level();
        assert_eq!(g.level, 1);
        assert_eq!(g.state, State::Ready);

        // Final level clear = Win.
        g.load_level(LEVELS.len() - 1);
        g.state = State::Playing;
        for b in &mut g.bricks {
            if b.hp > 0 {
                b.alive = false;
            }
        }
        g.bricks[0].alive = true;
        g.bricks[0].hp = 1;
        g.laser_timer = 5.0;
        g.laser_cooldown = 0.0;
        g.paddle_x = g.bricks[0].x + g.bricks[0].w / 2.0 + (PADDLE_W / 2.0 - 8.0);
        g.balls = vec![Ball { x: 400.0, y: 400.0, vx: 0.0, vy: -410.0 }];
        g.fire_laser();
        for _ in 0..240 {
            g.update(1.0 / 60.0, Input::default());
            if g.state != State::Playing {
                break;
            }
        }
        assert_eq!(g.state, State::Win);
    }

    #[test]
    fn powerups_apply() {
        let mut g = playing_game();
        g.apply_powerup(PowerKind::Wide);
        g.update(1.0 / 60.0, Input::default());
        assert!(g.paddle_w > PADDLE_W);
        let lives = g.lives;
        g.apply_powerup(PowerKind::Life);
        assert_eq!(g.lives, lives + 1);
        g.apply_powerup(PowerKind::Multi);
        assert!(g.balls.len() >= 3);
        g.apply_powerup(PowerKind::Laser);
        g.laser_cooldown = 0.0;
        g.fire_laser();
        assert_eq!(g.bolts.len(), 2);
        g.apply_powerup(PowerKind::Slow);
        assert!(g.base_speed() < Difficulty::Normal.ball_speed());
    }

    #[test]
    fn fast_ball_does_not_tunnel_through_paddle() {
        let mut g = playing_game();
        g.paddle_x = 400.0;
        g.balls = vec![Ball { x: 400.0, y: PADDLE_Y - 60.0, vx: 0.0, vy: 720.0 }];
        for _ in 0..30 {
            g.update(1.0 / 30.0, Input::default()); // chunky frame time
            if g.balls.is_empty() || g.balls[0].vy < 0.0 {
                break;
            }
        }
        assert_eq!(g.state, State::Playing);
        assert!(g.balls[0].vy < 0.0, "paddle caught fast ball");
    }

    #[test]
    fn pause_and_resume() {
        let mut g = playing_game();
        g.toggle_pause();
        assert_eq!(g.state, State::Paused);
        let (x, y) = (g.balls[0].x, g.balls[0].y);
        g.update(1.0 / 60.0, Input::default());
        assert_eq!((g.balls[0].x, g.balls[0].y), (x, y));
        g.toggle_pause();
        assert_eq!(g.state, State::Playing);
    }

    #[test]
    fn combo_resets_on_paddle() {
        let mut g = playing_game();
        g.award(50);
        g.award(50);
        assert_eq!(g.combo, 2);
        g.paddle_x = 400.0;
        g.balls = vec![Ball { x: 400.0, y: PADDLE_Y - BALL_R - 3.0, vx: 0.0, vy: 410.0 }];
        for _ in 0..10 {
            g.update(1.0 / 60.0, Input::default());
            if g.combo == 0 {
                break;
            }
        }
        assert_eq!(g.combo, 0);
        assert_eq!(g.best_combo, 2);
    }
}
