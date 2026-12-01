use crate::renderer::{Canvas, Color};

pub struct Frame {
    pub pixels: Vec<u8>,
    pub delay_ms: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProceduralKind {
    Cat,
    Crt,
    Duck,
}

impl ProceduralKind {
    pub const ALL: [Self; 3] = [Self::Cat, Self::Crt, Self::Duck];

    pub fn id(self) -> &'static str {
        match self {
            Self::Cat => "__builtin__",
            Self::Crt => "__builtin_crt__",
            Self::Duck => "__builtin_duck__",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Cat => "Рыжик (встроенный)",
            Self::Crt => "Мониторчик (встроенный)",
            Self::Duck => "Утя (встроенный)",
        }
    }
}

pub enum PetKind {
    Sprite {
        frames: Vec<Frame>,
        idle: Vec<usize>,
        jump: Vec<usize>,
        run_right: Vec<usize>,
        run_left: Vec<usize>,
        wave: Vec<usize>,
        review: Vec<usize>,
        gaze: Option<Vec<usize>>,
        v2: bool,
    },
    Gif {
        frames: Vec<Frame>,
        total_ms: u32,
    },
    Static {
        frame: Frame,
    },
    Procedural(ProceduralKind),
}

pub struct Pet {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub idle_top: i32,
    pub idle_bottom: i32,
    pub kind: PetKind,
}

impl Pet {
    pub fn procedural(kind: ProceduralKind) -> Self {
        Self {
            name: kind.name().to_string(),
            width: 192,
            height: 208,
            idle_top: 0,
            idle_bottom: 0,
            kind: PetKind::Procedural(kind),
        }
    }

    pub fn original_height(&self) -> i32 {
        match &self.kind {
            PetKind::Sprite { .. } => 208,
            _ => self.height as i32,
        }
    }

    pub fn supports_gaze(&self) -> bool {
        matches!(
            &self.kind,
            PetKind::Sprite { v2: true, .. }
                | PetKind::Procedural(ProceduralKind::Crt)
                | PetKind::Procedural(ProceduralKind::Duck)
        )
    }

    pub fn jump_duration_ms(&self) -> u64 {
        match &self.kind {
            PetKind::Sprite { jump, .. } => (jump.len() as u64 * SPRITE_ACTIVE_MS).max(250),
            _ => NON_SPRITE_JUMP_MS as u64,
        }
    }

    pub fn supports_wave(&self) -> bool {
        matches!(&self.kind, PetKind::Sprite { wave, .. } if !wave.is_empty())
    }

    pub fn supports_review(&self) -> bool {
        matches!(&self.kind, PetKind::Sprite { review, .. } if !review.is_empty())
    }

    pub fn wave_duration_ms(&self) -> u64 {
        match &self.kind {
            PetKind::Sprite { wave, .. } if !wave.is_empty() => {
                (wave.len() as u64 * SPRITE_WAVE_MS).max(300)
            }
            _ => 0,
        }
    }

    pub fn review_duration_ms(&self) -> u64 {
        match &self.kind {
            PetKind::Sprite { review, .. } if !review.is_empty() => {
                (review.len() as u64 * SPRITE_REVIEW_MS).max(400)
            }
            _ => 0,
        }
    }
}

pub fn gif_frame_at(frames: &[Frame], total_ms: u32, elapsed_ms: u64) -> usize {
    if frames.len() <= 1 || total_ms == 0 {
        return 0;
    }
    let mut t = (elapsed_ms % total_ms as u64) as u32;
    for (i, frame) in frames.iter().enumerate() {
        if t < frame.delay_ms {
            return i;
        }
        t -= frame.delay_ms;
    }
    frames.len() - 1
}

pub struct DrawCtx {
    pub now: u64,
    pub speed: f32,
    pub jumping: bool,
    pub jump_start: u64,
    pub waving: bool,
    pub wave_start: u64,
    pub reviewing: bool,
    pub review_start: u64,
    pub carry: i32,
    pub gaze: Option<usize>,
    pub disp_w: i32,
    pub disp_h: i32,
    pub pad: i32,
}

const NON_SPRITE_JUMP_MS: f32 = 620.0;
const SPRITE_IDLE_MS: u64 = 180;
const SPRITE_ACTIVE_MS: u64 = 110;
const SPRITE_RUN_MS: u64 = 90;
const SPRITE_WAVE_MS: u64 = 110;
const SPRITE_REVIEW_MS: u64 = 120;
const OUTLINE: Color = Color(138, 82, 50, 255);
const BODY: Color = Color(244, 166, 94, 255);
const BELLY: Color = Color(255, 230, 200, 255);
const EAR_PINK: Color = Color(246, 179, 190, 255);
const EYE: Color = Color(51, 42, 42, 255);
const WHITE: Color = Color(255, 255, 255, 255);
const BLUSH: Color = Color(244, 138, 150, 100);
const NOSE: Color = Color(217, 122, 106, 255);
const WHISKER: Color = Color(110, 72, 54, 110);

pub fn draw(pet: &Pet, canvas: &mut Canvas, ctx: &DrawCtx) {
    match &pet.kind {
        PetKind::Sprite {
            frames,
            idle,
            jump,
            run_right,
            run_left,
            wave,
            review,
            gaze,
            ..
        } => {
            let run = if ctx.carry > 0 { run_right } else { run_left };
            let idx = if ctx.jumping && !jump.is_empty() {
                let elapsed = scaled_elapsed(ctx, ctx.now.saturating_sub(ctx.jump_start));
                let i = (elapsed / SPRITE_ACTIVE_MS) as usize;
                jump[i.min(jump.len() - 1)]
            } else if ctx.waving && !wave.is_empty() {
                let elapsed = scaled_elapsed(ctx, ctx.now.saturating_sub(ctx.wave_start));
                wave[(elapsed / SPRITE_WAVE_MS) as usize % wave.len()]
            } else if ctx.reviewing && !review.is_empty() {
                let elapsed = scaled_elapsed(ctx, ctx.now.saturating_sub(ctx.review_start));
                review[(elapsed / SPRITE_REVIEW_MS) as usize % review.len()]
            } else if ctx.carry != 0 && !run.is_empty() {
                run[(anim_now(ctx) / SPRITE_RUN_MS) as usize % run.len()]
            } else if let (Some(g), Some(gi)) = (gaze.as_ref(), ctx.gaze) {
                g[gi.min(g.len() - 1)]
            } else {
                idle[(anim_now(ctx) / SPRITE_IDLE_MS) as usize % idle.len()]
            };
            let frame = &frames[idx];
            canvas.draw_image(
                &frame.pixels,
                pet.width as i32,
                pet.height as i32,
                0,
                ctx.pad,
                ctx.disp_w,
                ctx.disp_h,
                1.0,
                false,
            );
        }
        PetKind::Gif { frames, total_ms } => {
            let idx = gif_frame_at(frames, *total_ms, anim_now(ctx));
            let frame = &frames[idx];
            draw_scaled_frame(canvas, pet, &frame.pixels, ctx);
        }
        PetKind::Static { frame } => {
            draw_scaled_frame(canvas, pet, &frame.pixels, ctx);
        }
        PetKind::Procedural(kind) => match kind {
            ProceduralKind::Cat => draw_cat(canvas, ctx),
            ProceduralKind::Crt => draw_crt(canvas, ctx),
            ProceduralKind::Duck => draw_duck(canvas, ctx),
        },
    }
}

fn draw_scaled_frame(canvas: &mut Canvas, pet: &Pet, pixels: &[u8], ctx: &DrawCtx) {
    let (sx, sy, yoff) = body_transform(ctx);
    let dw = ((ctx.disp_w as f32 * sx).round() as i32).max(1);
    let dh = ((ctx.disp_h as f32 * sy).round() as i32).max(1);
    let dx = (ctx.disp_w - dw) / 2;
    let dy = ctx.pad + (ctx.disp_h - dh) + yoff.round() as i32;
    canvas.draw_image(
        pixels,
        pet.width as i32,
        pet.height as i32,
        dx,
        dy,
        dw,
        dh,
        1.0,
        true,
    );
}

fn anim_now(ctx: &DrawCtx) -> u64 {
    scaled_elapsed(ctx, ctx.now)
}

fn scaled_elapsed(ctx: &DrawCtx, elapsed_ms: u64) -> u64 {
    (elapsed_ms as f64 * ctx.speed.max(0.1) as f64) as u64
}

fn body_transform(ctx: &DrawCtx) -> (f32, f32, f32) {
    if ctx.jumping {
        let elapsed = scaled_elapsed(ctx, ctx.now.saturating_sub(ctx.jump_start));
        let p = (elapsed as f32 / NON_SPRITE_JUMP_MS).clamp(0.0, 1.0);
        let arc = (std::f32::consts::PI * p).sin();
        let squash = if p < 0.16 {
            (p / 0.16 * std::f32::consts::PI).sin() * 0.10
        } else if p > 0.86 {
            ((1.0 - p) / 0.14 * std::f32::consts::PI).sin() * 0.10
        } else {
            0.0
        };
        let sy = 1.0 + 0.06 * arc - squash;
        let sx = 1.0 + 0.08 * squash - 0.03 * arc;
        let y = -0.24 * ctx.disp_h as f32 * arc;
        (sx, sy, y)
    } else {
        let breath = (anim_now(ctx) as f32 / 820.0).sin() * 0.012;
        (1.0 - breath * 0.5, 1.0 + breath, 0.0)
    }
}

fn draw_cat(canvas: &mut Canvas, ctx: &DrawCtx) {
    let (sx, sy, yoff) = body_transform(ctx);
    let scale_x = ctx.disp_w as f32 / 192.0 * sx;
    let scale_y = ctx.disp_h as f32 / 208.0 * sy;
    let cx = ctx.disp_w as f32 / 2.0;
    let bottom = (ctx.pad + ctx.disp_h) as f32 + yoff;

    let map = |x: f32, y: f32| -> (f32, f32) {
        (
            cx + (x - 96.0) * scale_x,
            bottom - (208.0 - y) * scale_y,
        )
    };

    let ell = |c: &mut Canvas, x: f32, y: f32, rx: f32, ry: f32, col: Color| {
        let (px, py) = map(x, y);
        c.fill_ellipse(px, py, rx * scale_x, ry * scale_y, col);
    };
    let tri = |c: &mut Canvas,
               a: (f32, f32),
               b: (f32, f32),
               d: (f32, f32),
               col: Color| {
        let (ax, ay) = map(a.0, a.1);
        let (bx, by) = map(b.0, b.1);
        let (dx, dy) = map(d.0, d.1);
        c.fill_triangle((ax, ay), (bx, by), (dx, dy), col);
    };
    let line = |c: &mut Canvas, a: (f32, f32), b: (f32, f32), width: f32, col: Color| {
        let (ax, ay) = map(a.0, a.1);
        let (bx, by) = map(b.0, b.1);
        c.fill_line(ax, ay, bx, by, width * (scale_x + scale_y) * 0.5, col);
    };

    line(canvas, (147.0, 178.0), (178.0, 172.0), 12.0, OUTLINE);
    line(canvas, (178.0, 172.0), (190.0, 146.0), 12.0, OUTLINE);
    line(canvas, (190.0, 146.0), (182.0, 122.0), 12.0, OUTLINE);
    line(canvas, (147.0, 178.0), (178.0, 172.0), 7.5, BODY);
    line(canvas, (178.0, 172.0), (190.0, 146.0), 7.5, BODY);
    line(canvas, (190.0, 146.0), (182.0, 122.0), 7.5, BODY);

    tri(canvas, (44.0, 124.0), (62.0, 32.0), (96.0, 102.0), OUTLINE);
    tri(canvas, (96.0, 102.0), (130.0, 32.0), (148.0, 124.0), OUTLINE);
    tri(canvas, (52.0, 116.0), (64.0, 48.0), (86.0, 100.0), BODY);
    tri(canvas, (106.0, 100.0), (128.0, 48.0), (140.0, 116.0), BODY);
    tri(canvas, (60.0, 108.0), (65.0, 60.0), (78.0, 96.0), EAR_PINK);
    tri(canvas, (114.0, 96.0), (127.0, 60.0), (132.0, 108.0), EAR_PINK);

    ell(canvas, 96.0, 148.0, 64.0, 55.0, OUTLINE);
    ell(canvas, 96.0, 148.0, 61.0, 52.0, BODY);
    ell(canvas, 96.0, 168.0, 38.0, 30.0, BELLY);

    ell(canvas, 68.0, 196.0, 16.0, 7.0, OUTLINE);
    ell(canvas, 68.0, 195.0, 14.0, 5.2, BODY);
    ell(canvas, 124.0, 196.0, 16.0, 7.0, OUTLINE);
    ell(canvas, 124.0, 195.0, 14.0, 5.2, BODY);

    ell(canvas, 56.0, 152.0, 10.0, 5.0, BLUSH);
    ell(canvas, 136.0, 152.0, 10.0, 5.0, BLUSH);

    let blinking = (anim_now(ctx) % 4300) < 120;
    if blinking {
        line(canvas, (66.0, 132.0), (82.0, 132.0), 3.4, EYE);
        line(canvas, (110.0, 132.0), (126.0, 132.0), 3.4, EYE);
    } else {
        ell(canvas, 74.0, 132.0, 8.0, 10.0, EYE);
        ell(canvas, 118.0, 132.0, 8.0, 10.0, EYE);
        ell(canvas, 71.0, 128.0, 2.6, 2.6, WHITE);
        ell(canvas, 115.0, 128.0, 2.6, 2.6, WHITE);
    }

    tri(canvas, (91.0, 147.0), (101.0, 147.0), (96.0, 153.0), NOSE);
    line(canvas, (96.0, 153.0), (90.0, 158.0), 1.7, EYE);
    line(canvas, (96.0, 153.0), (102.0, 158.0), 1.7, EYE);

    line(canvas, (58.0, 148.0), (32.0, 143.0), 1.2, WHISKER);
    line(canvas, (58.0, 154.0), (30.0, 156.0), 1.2, WHISKER);
    line(canvas, (58.0, 160.0), (33.0, 166.0), 1.2, WHISKER);
    line(canvas, (134.0, 148.0), (160.0, 143.0), 1.2, WHISKER);
    line(canvas, (134.0, 154.0), (162.0, 156.0), 1.2, WHISKER);
    line(canvas, (134.0, 160.0), (159.0, 166.0), 1.2, WHISKER);
}

const CRT_EDGE: Color = Color(70, 66, 56, 255);
const CRT_SHELL: Color = Color(226, 214, 187, 255);
const CRT_BEZEL: Color = Color(188, 174, 146, 255);
const CRT_VENT: Color = Color(112, 102, 82, 255);
const CRT_SCREEN: Color = Color(13, 33, 28, 255);
const CRT_GREEN: Color = Color(130, 255, 194, 255);

const DUCK_EDGE: Color = Color(178, 112, 18, 255);
const DUCK_BODY: Color = Color(255, 214, 80, 255);
const DUCK_BELLY: Color = Color(255, 238, 170, 255);
const DUCK_WING: Color = Color(247, 194, 54, 255);
const DUCK_BEAK: Color = Color(244, 146, 44, 255);
const DUCK_BEAK_DARK: Color = Color(194, 102, 26, 255);
const DUCK_FOOT: Color = Color(235, 132, 38, 255);
const DUCK_EYE: Color = Color(47, 38, 28, 255);
const DUCK_BLUSH: Color = Color(244, 128, 120, 85);

struct ProcPainter<'a> {
    canvas: &'a mut Canvas,
    cx: f32,
    bottom: f32,
    scale_x: f32,
    scale_y: f32,
    shift: f32,
}

impl<'a> ProcPainter<'a> {
    fn new(canvas: &'a mut Canvas, ctx: &DrawCtx, shift: f32) -> Self {
        let (sx, sy, yoff) = body_transform(ctx);
        Self {
            canvas,
            cx: ctx.disp_w as f32 / 2.0,
            bottom: (ctx.pad + ctx.disp_h) as f32 + yoff,
            scale_x: ctx.disp_w as f32 / 192.0 * sx,
            scale_y: ctx.disp_h as f32 / 208.0 * sy,
            shift,
        }
    }

    fn map(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.cx + (x - 96.0) * self.scale_x + self.shift,
            self.bottom - (208.0 - y) * self.scale_y,
        )
    }

    fn ell(&mut self, x: f32, y: f32, rx: f32, ry: f32, color: Color) {
        let (px, py) = self.map(x, y);
        self.canvas
            .fill_ellipse(px, py, rx * self.scale_x, ry * self.scale_y, color);
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
        let (px, py) = self.map(x, y);
        let (px2, py2) = self.map(x + w, y + h);
        let scale = (self.scale_x + self.scale_y) * 0.5;
        self.canvas.fill_round_rect(
            px,
            py,
            px2 - px,
            py2 - py,
            radius * scale,
            color,
        );
    }

    fn soft(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        blur: f32,
        color: Color,
        opacity: f32,
    ) {
        let (px, py) = self.map(x, y);
        let (px2, py2) = self.map(x + w, y + h);
        let scale = (self.scale_x + self.scale_y) * 0.5;
        self.canvas.soft_round_rect(
            px,
            py,
            px2 - px,
            py2 - py,
            radius * scale,
            blur * scale,
            color,
            opacity,
        );
    }

    fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, color: Color) {
        let (ax, ay) = self.map(a.0, a.1);
        let (bx, by) = self.map(b.0, b.1);
        let scale = (self.scale_x + self.scale_y) * 0.5;
        self.canvas
            .fill_line(ax, ay, bx, by, width * scale, color);
    }

    fn tri(
        &mut self,
        a: (f32, f32),
        b: (f32, f32),
        c: (f32, f32),
        color: Color,
    ) {
        let (ax, ay) = self.map(a.0, a.1);
        let (bx, by) = self.map(b.0, b.1);
        let (cx, cy) = self.map(c.0, c.1);
        self.canvas
            .fill_triangle((ax, ay), (bx, by), (cx, cy), color);
    }
}

fn gaze_shift(ctx: &DrawCtx) -> (f32, f32) {
    let Some(index) = ctx.gaze else {
        return (0.0, 0.0);
    };
    let angle = index as f32 * std::f32::consts::TAU / 16.0;
    let (sin, cos) = angle.sin_cos();
    (sin * 3.0, -cos * 2.4)
}

fn draw_crt(canvas: &mut Canvas, ctx: &DrawCtx) {
    let now = anim_now(ctx);
    let pulse = 0.7 + 0.3 * (now as f32 / 540.0).sin();
    let mut p = ProcPainter::new(canvas, ctx, 0.0);

    // Мягкая тень на рабочем столе
    p.ell(96.0, 195.0, 58.0, 7.5, Color(20, 26, 24, 65));

    // Поворотная подставка с объёмом
    p.ell(96.0, 187.0, 36.0, 8.5, CRT_EDGE);
    p.ell(96.0, 185.5, 32.0, 6.2, CRT_BEZEL);
    p.ell(96.0, 184.0, 26.0, 3.2, Color(210, 214, 206, 80));
    p.rect(82.0, 162.0, 28.0, 21.0, 5.0, CRT_EDGE);
    p.rect(85.0, 163.0, 22.0, 18.0, 4.0, CRT_BEZEL);
    p.rect(85.0, 163.0, 22.0, 5.0, 2.0, Color(15, 20, 18, 95));

    // Основной пухлый корпус (классические пропорции 4:3)
    p.rect(20.0, 34.0, 152.0, 134.0, 20.0, CRT_EDGE);
    p.rect(24.0, 38.0, 144.0, 126.0, 17.0, CRT_SHELL);

    // Верхний блик пластика и нижняя тень для объёма корпуса
    p.rect(30.0, 40.0, 132.0, 5.0, 2.5, Color(255, 255, 250, 75));
    p.rect(28.0, 155.0, 136.0, 7.0, 3.5, Color(25, 30, 28, 45));

    // Утопленная рамка вокруг экрана
    p.rect(32.0, 46.0, 128.0, 96.0, 12.0, CRT_BEZEL);
    p.rect(35.0, 49.0, 122.0, 90.0, 10.0, Color(12, 20, 18, 255));

    // Свечение люминофора и сам экран
    p.soft(
        38.0,
        52.0,
        116.0,
        84.0,
        9.0,
        12.0,
        CRT_GREEN,
        0.11 + 0.07 * pulse,
    );
    p.rect(38.0, 52.0, 116.0, 84.0, 8.0, CRT_SCREEN);

    // Внутренняя виньетка по краям стекла
    p.rect(38.0, 52.0, 116.0, 5.0, 4.0, Color(5, 14, 11, 110));

    // Тонкие сканлайны и медленная волна обновления
    let offset = ((now / 150) % 4) as f32;
    let mut sy = 55.0 + offset;
    while sy < 133.0 {
        p.rect(40.0, sy, 112.0, 1.0, 0.0, Color(130, 255, 195, 18));
        sy += 4.0;
    }
    let band = 54.0 + ((now % 8500) as f32 / 8500.0) * 72.0;
    p.soft(
        40.0,
        band,
        112.0,
        7.0,
        3.0,
        5.0,
        Color(130, 255, 205, 255),
        0.05,
    );

    // Лицо на экране
    let blink = now % 4300 < 130;
    let (gx, gy) = gaze_shift(ctx);
    let gx = gx * 0.85;
    let gy = gy * 0.75;

    if ctx.jumping {
        // Радостные > < и открытый ротик + пиксельные искорки
        p.soft(58.0, 74.0, 76.0, 42.0, 12.0, 10.0, CRT_GREEN, 0.14);

        p.line((62.0, 80.0), (74.0, 88.0), 3.4, CRT_GREEN);
        p.line((74.0, 88.0), (62.0, 96.0), 3.4, CRT_GREEN);
        p.line((130.0, 80.0), (118.0, 88.0), 3.4, CRT_GREEN);
        p.line((118.0, 88.0), (130.0, 96.0), 3.4, CRT_GREEN);

        p.ell(96.0, 109.0, 6.5, 7.0, CRT_GREEN);
        p.ell(96.0, 108.5, 3.4, 4.0, CRT_SCREEN);

        // Маленькие искорки по углам экрана
        p.rect(48.0, 63.0, 6.0, 2.0, 0.5, CRT_GREEN);
        p.rect(50.0, 61.0, 2.0, 6.0, 0.5, CRT_GREEN);
        p.rect(138.0, 66.0, 6.0, 2.0, 0.5, CRT_GREEN);
        p.rect(140.0, 64.0, 2.0, 6.0, 0.5, CRT_GREEN);
    } else if blink {
        // Уютное моргание
        p.rect(62.0 + gx, 88.0 + gy, 14.0, 3.2, 1.5, CRT_GREEN);
        p.rect(116.0 + gx, 88.0 + gy, 14.0, 3.2, 1.5, CRT_GREEN);
        // Добрая улыбка
        p.line((88.0 + gx * 0.4, 106.0 + gy * 0.4), (96.0 + gx * 0.4, 111.5 + gy * 0.4), 2.6, CRT_GREEN);
        p.line((96.0 + gx * 0.4, 111.5 + gy * 0.4), (104.0 + gx * 0.4, 106.0 + gy * 0.4), 2.6, CRT_GREEN);
    } else {
        let ex1 = 62.0 + gx;
        let ex2 = 116.0 + gx;
        let ey = 79.0 + gy;

        // Мягкое свечение вокруг глаз
        p.soft(ex1 - 2.0, ey - 2.0, 18.0, 22.0, 6.0, 6.0, CRT_GREEN, 0.22);
        p.soft(ex2 - 2.0, ey - 2.0, 18.0, 22.0, 6.0, 6.0, CRT_GREEN, 0.22);

        // Аккуратные скруглённые пиксельные глазки с бликом
        p.rect(ex1, ey, 14.0, 18.0, 5.0, CRT_GREEN);
        p.rect(ex2, ey, 14.0, 18.0, 5.0, CRT_GREEN);
        p.rect(ex1 + 3.0, ey + 3.0, 4.0, 4.5, 1.5, Color(220, 255, 235, 220));
        p.rect(ex2 + 3.0, ey + 3.0, 4.0, 4.5, 1.5, Color(220, 255, 235, 220));

        // Пиксельный румянец
        p.rect(52.0 + gx * 0.5, 101.0 + gy * 0.5, 10.0, 3.5, 1.5, Color(100, 245, 185, 95));
        p.rect(130.0 + gx * 0.5, 101.0 + gy * 0.5, 10.0, 3.5, 1.5, Color(100, 245, 185, 95));

        // Милая кошачья/улыбчивая мордочка (v-улыбка)
        let mx = 96.0 + gx * 0.4;
        let my = 105.0 + gy * 0.4;
        p.line((mx - 8.0, my), (mx - 3.5, my + 5.0), 2.6, CRT_GREEN);
        p.line((mx - 3.5, my + 5.0), (mx, my + 1.5), 2.6, CRT_GREEN);
        p.line((mx, my + 1.5), (mx + 3.5, my + 5.0), 2.6, CRT_GREEN);
        p.line((mx + 3.5, my + 5.0), (mx + 8.0, my), 2.6, CRT_GREEN);
    }

    // Блик выпуклого стекла CRT в левом верхнем углу
    p.rect(43.0, 56.0, 28.0, 4.5, 2.2, Color(210, 255, 235, 36));
    p.rect(43.0, 63.0, 12.0, 3.5, 1.7, Color(210, 255, 235, 24));

    // Нижняя панель корпуса: вент-прорези, мини-логотип и индикатор питания
    p.rect(36.0, 148.0, 22.0, 2.5, 1.2, CRT_VENT);
    p.rect(36.0, 153.0, 22.0, 2.5, 1.2, CRT_VENT);

    // Маленькая ретро-наклейка (три цветных штриха)
    p.rect(66.0, 149.0, 4.0, 5.0, 1.0, Color(230, 95, 85, 200));
    p.rect(71.5, 149.0, 4.0, 5.0, 1.0, Color(240, 195, 75, 200));
    p.rect(77.0, 149.0, 4.0, 5.0, 1.0, Color(85, 200, 155, 200));

    // Кнопка питания + пульсирующий светодиод
    p.rect(128.0, 147.0, 12.0, 9.0, 3.0, CRT_BEZEL);
    p.rect(130.0, 149.0, 8.0, 5.0, 2.0, CRT_VENT);

    let led = 0.5 + 0.5 * (now as f32 / 620.0).sin();
    p.soft(
        144.0,
        147.0,
        10.0,
        10.0,
        4.0,
        5.0,
        Color(105, 255, 165, 255),
        0.28 + 0.25 * led,
    );
    p.ell(149.0, 152.0, 2.6, 2.6, Color(165, 255, 200, 255));
}

fn draw_duck(canvas: &mut Canvas, ctx: &DrawCtx) {
    let now = anim_now(ctx);
    let sway = (now as f32 / 950.0).sin() * 1.6;
    let bob = (now as f32 / 620.0).sin() * 1.2;

    // Неподвижная мягкая тень на земле
    {
        let mut p = ProcPainter::new(canvas, ctx, 0.0);
        p.ell(96.0, 195.0, 54.0, 7.5, Color(40, 28, 10, 58));
    }

    let mut p = ProcPainter::new(canvas, ctx, sway);

    // Пухлые перепончатые лапки (без палочек)
    let foot_y = 186.0;
    // Левая лапка
    p.ell(73.0, foot_y + 1.0, 17.5, 6.8, DUCK_EDGE);
    p.ell(64.0, foot_y + 3.0, 7.0, 4.5, DUCK_EDGE);
    p.ell(81.0, foot_y + 3.0, 7.0, 4.5, DUCK_EDGE);
    p.ell(73.0, foot_y, 15.0, 4.8, DUCK_FOOT);
    p.ell(65.0, foot_y + 1.8, 5.5, 3.2, DUCK_FOOT);
    p.ell(80.0, foot_y + 1.8, 5.5, 3.2, DUCK_FOOT);

    // Правая лапка
    p.ell(119.0, foot_y + 1.0, 17.5, 6.8, DUCK_EDGE);
    p.ell(111.0, foot_y + 3.0, 7.0, 4.5, DUCK_EDGE);
    p.ell(128.0, foot_y + 3.0, 7.0, 4.5, DUCK_EDGE);
    p.ell(119.0, foot_y, 15.0, 4.8, DUCK_FOOT);
    p.ell(112.0, foot_y + 1.8, 5.5, 3.2, DUCK_FOOT);
    p.ell(127.0, foot_y + 1.8, 5.5, 3.2, DUCK_FOOT);

    // Мягкий хвостик сзади справа
    p.ell(147.0, 144.0 + bob * 0.5, 15.0, 11.0, DUCK_EDGE);
    p.tri((148.0, 134.0 + bob * 0.5), (168.0, 128.0 + bob * 0.5), (159.0, 150.0 + bob * 0.5), DUCK_EDGE);
    p.ell(146.0, 144.0 + bob * 0.5, 12.5, 8.5, DUCK_BODY);
    p.tri((147.0, 137.0 + bob * 0.5), (163.0, 132.0 + bob * 0.5), (156.0, 148.0 + bob * 0.5), DUCK_BODY);

    // Тело (общий силуэт)
    let by = 148.0 + bob * 0.6;
    p.ell(96.0, by, 53.0, 38.0, DUCK_EDGE);
    p.ell(96.0, by - 1.0, 50.0, 35.0, DUCK_BODY);

    // Тёплая нижняя тень для 3D-объёма
    p.ell(96.0, by + 16.0, 42.0, 18.0, Color(218, 152, 24, 95));
    // Мягкое светлое пузико
    p.ell(96.0, by + 9.0, 30.0, 20.0, DUCK_BELLY);

    // Симметричные крылышки (при прыжке весело приподнимаются)
    let flap = if ctx.jumping { -9.0 } else { 0.0 };
    let wx_out = if ctx.jumping { 4.5 } else { 0.0 };

    // Левое крыло
    p.ell(48.0 - wx_out, by - 2.0 + flap, 15.0, 21.0, DUCK_EDGE);
    p.ell(49.0 - wx_out, by - 2.5 + flap, 12.5, 18.2, DUCK_WING);
    p.ell(47.0 - wx_out, by - 9.0 + flap, 5.5, 7.0, Color(255, 245, 190, 90));

    // Правое крыло
    p.ell(144.0 + wx_out, by - 2.0 + flap, 15.0, 21.0, DUCK_EDGE);
    p.ell(143.0 + wx_out, by - 2.5 + flap, 12.5, 18.2, DUCK_WING);
    p.ell(141.0 + wx_out, by - 9.0 + flap, 5.5, 7.0, Color(255, 245, 190, 90));

    // Голова и мягкий хохолок сверху
    let hy = 94.0 + bob;
    // Хохолок из двух мягких пучков
    p.ell(92.0, hy - 39.0, 8.5, 12.0, DUCK_EDGE);
    p.ell(102.0, hy - 36.0, 7.5, 10.0, DUCK_EDGE);
    p.ell(92.0, hy - 38.0, 6.2, 9.5, DUCK_BODY);
    p.ell(102.0, hy - 35.5, 5.5, 7.5, DUCK_BODY);

    // Контур головы
    p.ell(96.0, hy, 44.0, 39.0, DUCK_EDGE);
    p.ell(96.0, hy - 1.0, 41.0, 36.0, DUCK_BODY);

    // Плавное слияние шеи с телом (убираем жёсткую границу между кругами)
    p.ell(96.0, hy + 28.0, 34.0, 14.0, DUCK_BODY);

    // Глянцевый резиновый блик на макушке
    p.soft(70.0, hy - 30.0, 34.0, 14.0, 7.0, 6.0, WHITE, 0.24);
    p.ell(79.0, hy - 23.0, 9.5, 4.2, Color(255, 255, 240, 110));

    // Нежный румянец
    p.ell(64.0, hy + 13.0, 10.5, 5.5, DUCK_BLUSH);
    p.ell(128.0, hy + 13.0, 10.5, 5.5, DUCK_BLUSH);

    // Выразительные глаза (ближе к центру и чуть ниже — милые пропорции)
    let blink = !ctx.jumping && now % 4300 < 130;
    let eye_y = hy - 2.0;

    if blink {
        p.line((66.0, eye_y + 2.0), (74.0, eye_y - 3.0), 3.4, DUCK_EYE);
        p.line((74.0, eye_y - 3.0), (82.0, eye_y + 2.0), 3.4, DUCK_EYE);
        p.line((110.0, eye_y + 2.0), (118.0, eye_y - 3.0), 3.4, DUCK_EYE);
        p.line((118.0, eye_y - 3.0), (126.0, eye_y + 2.0), 3.4, DUCK_EYE);
    } else {
        let (gx, gy) = gaze_shift(ctx);
        let ex1 = 74.0 + gx * 0.7;
        let ex2 = 118.0 + gx * 0.7;
        let ey = eye_y + gy * 0.6;

        // Большие блестящие тёмные глаза
        p.ell(ex1, ey, 9.2, 10.2, DUCK_EYE);
        p.ell(ex2, ey, 9.2, 10.2, DUCK_EYE);

        // Тёплый нижний рефлекс радужки
        p.ell(ex1, ey + 4.5, 5.2, 3.0, Color(95, 70, 55, 130));
        p.ell(ex2, ey + 4.5, 5.2, 3.0, Color(95, 70, 55, 130));

        // Двойной блик (сразу оживляет взгляд)
        p.ell(ex1 - 2.8, ey - 3.2, 3.2, 3.4, WHITE);
        p.ell(ex2 - 2.8, ey - 3.2, 3.2, 3.4, WHITE);
        p.ell(ex1 + 3.0, ey + 2.6, 1.4, 1.4, WHITE);
        p.ell(ex2 + 3.0, ey + 2.6, 1.4, 1.4, WHITE);
    }

    // Округлый мягкий клюв резиновой уточки
    let beak_y = hy + 13.0;
    if ctx.jumping {
        // Радостный открытый «кря!» с розовым язычком
        p.ell(96.0, beak_y + 5.0, 14.5, 9.5, DUCK_EDGE);
        p.ell(96.0, beak_y + 4.5, 12.0, 7.5, Color(115, 35, 35, 255));
        p.ell(96.0, beak_y + 8.5, 7.5, 3.8, Color(245, 125, 145, 255));

        // Приподнятая верхняя часть клюва
        p.ell(96.0, beak_y - 2.5, 19.5, 8.2, DUCK_EDGE);
        p.ell(96.0, beak_y - 3.0, 17.0, 6.2, DUCK_BEAK);
        p.ell(92.0, beak_y - 5.5, 7.0, 2.2, Color(255, 230, 185, 130));
    } else {
        // Нижняя часть клюва
        p.ell(96.0, beak_y + 5.0, 13.5, 6.2, DUCK_EDGE);
        p.ell(96.0, beak_y + 4.5, 11.2, 4.5, DUCK_BEAK_DARK);

        // Широкая мягкая верхняя часть клюва
        p.ell(96.0, beak_y, 20.0, 8.8, DUCK_EDGE);
        p.ell(96.0, beak_y - 0.6, 17.5, 6.8, DUCK_BEAK);

        // Блик на клюве и крошечные ноздри
        p.ell(92.0, beak_y - 3.2, 7.5, 2.3, Color(255, 232, 190, 135));
        p.ell(90.0, beak_y - 0.2, 1.2, 1.0, DUCK_BEAK_DARK);
        p.ell(102.0, beak_y - 0.2, 1.2, 1.0, DUCK_BEAK_DARK);
    }
}
