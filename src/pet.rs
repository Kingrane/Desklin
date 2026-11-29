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
    pub kind: PetKind,
}

impl Pet {
    pub fn procedural(kind: ProceduralKind) -> Self {
        Self {
            name: kind.name().to_string(),
            width: 192,
            height: 208,
            kind: PetKind::Procedural(kind),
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
    pub gaze: Option<usize>,
    pub disp_w: i32,
    pub disp_h: i32,
    pub pad: i32,
}

const NON_SPRITE_JUMP_MS: f32 = 620.0;
const SPRITE_IDLE_MS: u64 = 180;
const SPRITE_ACTIVE_MS: u64 = 110;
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
            gaze,
            ..
        } => {
            let idx = if ctx.jumping && !jump.is_empty() {
                let elapsed = scaled_elapsed(ctx, ctx.now.saturating_sub(ctx.jump_start));
                let i = (elapsed / SPRITE_ACTIVE_MS) as usize;
                jump[i.min(jump.len() - 1)]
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

    p.ell(96.0, 198.0, 62.0, 7.0, Color(30, 35, 33, 60));

    p.rect(86.0, 164.0, 20.0, 18.0, 3.0, CRT_EDGE);
    p.rect(72.0, 182.0, 48.0, 9.0, 4.0, CRT_EDGE);
    p.rect(77.0, 184.0, 38.0, 5.0, 2.0, CRT_BEZEL);

    p.rect(26.0, 20.0, 140.0, 150.0, 18.0, CRT_EDGE);
    p.rect(31.0, 25.0, 130.0, 140.0, 15.0, CRT_SHELL);
    p.rect(39.0, 33.0, 114.0, 122.0, 10.0, CRT_BEZEL);
    p.soft(
        44.0,
        38.0,
        104.0,
        112.0,
        8.0,
        12.0,
        CRT_GREEN,
        0.10 + 0.08 * pulse,
    );
    p.rect(44.0, 38.0, 104.0, 112.0, 8.0, Color(8, 17, 15, 255));
    p.rect(48.0, 42.0, 96.0, 104.0, 6.0, CRT_SCREEN);

    let offset = ((now / 130) % 4) as f32;
    let mut sy = 44.0 + offset;
    while sy < 144.0 {
        p.rect(50.0, sy, 92.0, 1.0, 0.0, Color(140, 255, 200, 20));
        sy += 4.0;
    }
    let band = 46.0 + ((now % 9000) as f32 / 9000.0) * 88.0;
    p.soft(
        50.0,
        band,
        92.0,
        8.0,
        3.0,
        6.0,
        Color(120, 255, 200, 255),
        0.05,
    );

    let blink = now % 4300 < 130;
    let (gx, gy) = gaze_shift(ctx);
    if ctx.jumping {
        p.line((68.0, 86.0), (78.0, 92.0), 3.0, CRT_GREEN);
        p.line((78.0, 92.0), (68.0, 98.0), 3.0, CRT_GREEN);
        p.line((124.0, 86.0), (114.0, 92.0), 3.0, CRT_GREEN);
        p.line((114.0, 92.0), (124.0, 98.0), 3.0, CRT_GREEN);
        p.ell(96.0, 120.0, 5.0, 6.0, CRT_GREEN);
        p.ell(96.0, 120.0, 2.5, 3.5, CRT_SCREEN);
    } else if blink {
        p.rect(68.0, 92.0, 12.0, 3.0, 0.0, CRT_GREEN);
        p.rect(112.0, 92.0, 12.0, 3.0, 0.0, CRT_GREEN);
        p.line((88.0, 116.0), (96.0, 122.0), 2.5, CRT_GREEN);
        p.line((96.0, 122.0), (104.0, 116.0), 2.5, CRT_GREEN);
    } else {
        let ex = 68.0 + gx;
        let ex2 = 112.0 + gx;
        let ey = 84.0 + gy;
        p.rect(ex, ey, 12.0, 15.0, 2.0, CRT_GREEN);
        p.rect(ex2, ey, 12.0, 15.0, 2.0, CRT_GREEN);
        p.rect(ex + 4.0, ey + 5.0, 4.0, 5.0, 1.0, CRT_SCREEN);
        p.rect(ex2 + 4.0, ey + 5.0, 4.0, 5.0, 1.0, CRT_SCREEN);
        p.line((86.0, 119.0), (96.0, 111.0), 2.5, CRT_GREEN);
        p.line((96.0, 111.0), (106.0, 119.0), 2.5, CRT_GREEN);
        p.rect(58.0, 108.0, 8.0, 3.0, 1.0, Color(90, 240, 180, 110));
        p.rect(126.0, 108.0, 8.0, 3.0, 1.0, Color(90, 240, 180, 110));
    }

    let led = 0.5 + 0.5 * (now as f32 / 620.0).sin();
    p.soft(
        146.0,
        157.0,
        6.0,
        6.0,
        2.0,
        4.0,
        Color(110, 255, 170, 255),
        0.30 + 0.25 * led,
    );
    p.ell(149.0, 160.0, 2.2, 2.2, Color(150, 255, 190, 255));
    p.rect(44.0, 160.0, 28.0, 3.0, 1.0, CRT_VENT);
    p.rect(78.0, 160.0, 18.0, 3.0, 1.0, CRT_VENT);
}

fn draw_duck(canvas: &mut Canvas, ctx: &DrawCtx) {
    let now = anim_now(ctx);
    let sway = (now as f32 / 950.0).sin() * 1.7;

    {
        let mut p = ProcPainter::new(canvas, ctx, 0.0);
        p.ell(96.0, 198.0, 56.0, 7.0, Color(40, 30, 10, 55));
    }
    let mut p = ProcPainter::new(canvas, ctx, sway);

    p.ell(70.0, 189.0, 15.0, 5.0, DUCK_EDGE);
    p.ell(70.0, 188.0, 13.0, 3.8, DUCK_FOOT);
    p.line((60.0, 191.0), (54.0, 195.0), 2.0, DUCK_FOOT);
    p.line((70.0, 192.0), (70.0, 196.0), 2.0, DUCK_FOOT);
    p.line((80.0, 191.0), (86.0, 195.0), 2.0, DUCK_FOOT);
    p.ell(122.0, 189.0, 15.0, 5.0, DUCK_EDGE);
    p.ell(122.0, 188.0, 13.0, 3.8, DUCK_FOOT);
    p.line((112.0, 191.0), (106.0, 195.0), 2.0, DUCK_FOOT);
    p.line((122.0, 192.0), (122.0, 196.0), 2.0, DUCK_FOOT);
    p.line((132.0, 191.0), (138.0, 195.0), 2.0, DUCK_FOOT);

    p.tri((142.0, 138.0), (170.0, 124.0), (164.0, 154.0), DUCK_EDGE);
    p.tri((145.0, 141.0), (166.0, 130.0), (161.0, 151.0), DUCK_BODY);

    p.ell(96.0, 150.0, 56.0, 38.0, DUCK_EDGE);
    p.ell(96.0, 149.0, 53.0, 35.0, DUCK_BODY);
    p.ell(93.0, 162.0, 33.0, 20.0, DUCK_BELLY);

    p.ell(121.0, 150.0, 24.0, 17.0, DUCK_EDGE);
    p.ell(121.0, 149.0, 21.0, 14.0, DUCK_WING);
    p.line((110.0, 145.0), (131.0, 151.0), 1.3, DUCK_EDGE);
    p.line((112.0, 153.0), (129.0, 157.0), 1.3, DUCK_EDGE);

    p.tri((90.0, 62.0), (82.0, 40.0), (100.0, 56.0), DUCK_EDGE);
    p.tri((91.0, 60.0), (86.0, 46.0), (97.0, 56.0), DUCK_BODY);

    p.ell(96.0, 92.0, 41.0, 39.0, DUCK_EDGE);
    p.ell(96.0, 91.0, 38.0, 36.0, DUCK_BODY);

    p.ell(64.0, 108.0, 10.0, 5.0, DUCK_BLUSH);
    p.ell(128.0, 108.0, 10.0, 5.0, DUCK_BLUSH);

    let blink = !ctx.jumping && now % 4300 < 130;
    if blink {
        p.line((64.0, 84.0), (72.0, 79.0), 3.2, DUCK_EYE);
        p.line((72.0, 79.0), (80.0, 84.0), 3.2, DUCK_EYE);
        p.line((110.0, 84.0), (118.0, 79.0), 3.2, DUCK_EYE);
        p.line((118.0, 79.0), (126.0, 84.0), 3.2, DUCK_EYE);
    } else {
        p.ell(74.0, 84.0, 13.0, 14.0, DUCK_EDGE);
        p.ell(74.0, 84.0, 11.0, 12.0, WHITE);
        p.ell(118.0, 84.0, 13.0, 14.0, DUCK_EDGE);
        p.ell(118.0, 84.0, 11.0, 12.0, WHITE);
        let (gx, gy) = gaze_shift(ctx);
        let (prx, pry) = if ctx.jumping { (3.6, 4.8) } else { (4.6, 6.0) };
        let py = 85.0 + gy - if ctx.jumping { 1.5 } else { 0.0 };
        p.ell(74.0 + gx, py, prx, pry, DUCK_EYE);
        p.ell(118.0 + gx, py, prx, pry, DUCK_EYE);
        p.ell(72.4 + gx, py - 2.1, 1.9, 1.9, WHITE);
        p.ell(116.4 + gx, py - 2.1, 1.9, 1.9, WHITE);
    }

    if ctx.jumping {
        p.tri((84.0, 100.0), (112.0, 100.0), (98.0, 110.0), DUCK_EDGE);
        p.tri((86.0, 100.5), (110.0, 100.5), (98.0, 108.0), DUCK_BEAK);
        p.tri((90.0, 110.0), (106.0, 110.0), (98.0, 121.0), DUCK_BEAK_DARK);
        p.tri((92.0, 110.0), (104.0, 110.0), (98.0, 118.0), DUCK_BEAK);
    } else {
        p.tri((84.0, 101.0), (112.0, 101.0), (98.0, 115.0), DUCK_EDGE);
        p.tri((86.0, 101.5), (110.0, 101.5), (98.0, 112.0), DUCK_BEAK);
        p.tri((90.0, 111.0), (106.0, 111.0), (98.0, 118.0), DUCK_BEAK_DARK);
        p.tri((92.0, 111.0), (104.0, 111.0), (98.0, 116.0), DUCK_BEAK);
        p.ell(92.0, 106.0, 1.2, 1.2, DUCK_BEAK_DARK);
        p.ell(104.0, 106.0, 1.2, 1.2, DUCK_BEAK_DARK);
    }

    p.soft(
        76.0,
        64.0,
        24.0,
        12.0,
        6.0,
        6.0,
        WHITE,
        0.14,
    );
}
