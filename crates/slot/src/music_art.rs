//! Josh's build: the pictures of the Music player, put together on the CPU. The parts that do
//! not depend on an album (jewel case plastic, open case, disc data side, disc slot, legends)
//! are baked from music/mockups/build_device_parts.py; here they meet each album's cover and
//! text. The scene itself (positions, the insert animation) is in app/music_ui.rs.

use std::f32::consts::PI;

use crate::music::Cover;

pub const CASE_W: u32 = 226;
pub const CASE_H: u32 = 210;
/// The cover window inside the closed case (x, y, w, h), from build.py's case_geom.
pub const CASE_WINDOW: [u32; 4] = [21, 5, 200, 200];
pub const CASE_SHADOW_PAD: f32 = 26.0;
pub const CASE_EDGE_H: u32 = 8;
/// The open case: lid | hinge | tray. The tray starts at x 207; its disc well is centred at x 327.
pub const OPEN_W: u32 = 433;
pub const OPEN_TRAY_X: f32 = 207.0;
pub const OPEN_TRAY_CX: f32 = 327.0;
pub const OPEN_PAGE: [u32; 4] = [5, 5, 200, 200];
pub const DISC_PX: u32 = 232;
pub const DISC_SHADOW_PAD: f32 = 30.0;
pub const LABEL_IN: f32 = 0.40;
pub const LABEL_OUT: f32 = 0.80;

pub const INK: [u8; 3] = [0xf6, 0xf4, 0xef];
pub const DIM: [u8; 3] = [0xb9, 0xb4, 0xab];
pub const ACCENT: [u8; 3] = [0xff, 0x7a, 0xaa];

pub mod parts {
    pub const CASE_FRAME: &[u8] = include_bytes!("../assets/music/case_frame.png");
    pub const CASE_GLARE: &[u8] = include_bytes!("../assets/music/case_glare.png");
    pub const CASE_SHADE: &[u8] = include_bytes!("../assets/music/case_shade.png");
    pub const CASE_EDGE: &[u8] = include_bytes!("../assets/music/case_edge.png");
    pub const CASE_SHADOW: &[u8] = include_bytes!("../assets/music/case_shadow.png");
    pub const OPEN_CASE: &[u8] = include_bytes!("../assets/music/open_case.png");
    pub const DISC_BASE: &[u8] = include_bytes!("../assets/music/disc_base.png");
    pub const DISC_BASE_SPINDLE: &[u8] = include_bytes!("../assets/music/disc_base_spindle.png");
    pub const DISC_SHADOW: &[u8] = include_bytes!("../assets/music/disc_shadow.png");
    pub const SLOT_BACK: &[u8] = include_bytes!("../assets/music/slot_back.png");
    pub const SLOT_FRONT: &[u8] = include_bytes!("../assets/music/slot_front.png");
    pub const SLOT_BACK_LIT: &[u8] = include_bytes!("../assets/music/slot_back_lit.png");
    pub const SLOT_FRONT_LIT: &[u8] = include_bytes!("../assets/music/slot_front_lit.png");
    pub const BAND: &[u8] = include_bytes!("../assets/music/band.png");
    pub const MUSIC_TAB: &[u8] = include_bytes!("../assets/music/music_tab.png");
    pub const LEGEND_UP: &[u8] = include_bytes!("../assets/music/legend_dpad_up.png");
    pub const LEGEND_DOWN: &[u8] = include_bytes!("../assets/music/legend_dpad_down.png");
    pub const LEGEND_LEFT: &[u8] = include_bytes!("../assets/music/legend_dpad_left.png");
    pub const LEGEND_RIGHT: &[u8] = include_bytes!("../assets/music/legend_dpad_right.png");
    pub const LEGEND_MENU: &[u8] = include_bytes!("../assets/music/legend_round_menu.png");
    pub const LEGEND_A: &[u8] = include_bytes!("../assets/music/legend_round_a.png");
    pub const LEGEND_B: &[u8] = include_bytes!("../assets/music/legend_round_b.png");
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

impl Rgba {
    pub fn new(w: u32, h: u32) -> Rgba {
        Rgba {
            w,
            h,
            px: vec![0; (w * h * 4) as usize],
        }
    }

    pub fn filled(w: u32, h: u32, c: [u8; 4]) -> Rgba {
        Rgba {
            w,
            h,
            px: c.repeat((w * h) as usize),
        }
    }

    fn at(&self, x: u32, y: u32) -> usize {
        ((y * self.w + x) * 4) as usize
    }

    /// Source-over a colour with coverage `a` (0..255) at (x, y).
    fn blend(&mut self, x: i32, y: i32, c: [u8; 3], a: u32) {
        if a == 0 || x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let i = self.at(x as u32, y as u32);
        let da = self.px[i + 3] as u32;
        let oa = a + da * (255 - a) / 255;
        if oa == 0 {
            return;
        }
        for k in 0..3 {
            let d = self.px[i + k] as u32;
            self.px[i + k] = ((c[k] as u32 * a + d * da * (255 - a) / 255) / oa) as u8;
        }
        self.px[i + 3] = oa as u8;
    }

    pub fn over(&mut self, src: &Rgba, x: i32, y: i32) {
        for sy in 0..src.h {
            for sx in 0..src.w {
                let i = src.at(sx, sy);
                let a = src.px[i + 3] as u32;
                if a > 0 {
                    self.blend(
                        x + sx as i32,
                        y + sy as i32,
                        [src.px[i], src.px[i + 1], src.px[i + 2]],
                        a,
                    );
                }
            }
        }
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: [u8; 3], a: u32) {
        for yy in y.floor() as i32..(y + h).ceil() as i32 {
            for xx in x.floor() as i32..(x + w).ceil() as i32 {
                self.blend(xx, yy, c, a);
            }
        }
    }

    fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: [u8; 3], a: u32) {
        for yy in y.floor() as i32..(y + h).ceil() as i32 {
            for xx in x.floor() as i32..(x + w).ceil() as i32 {
                let (px, py) = (xx as f32 + 0.5, yy as f32 + 0.5);
                let dx = (x + r - px).max(px - (x + w - r)).max(0.0);
                let dy = (y + r - py).max(py - (y + h - r)).max(0.0);
                let d = (dx * dx + dy * dy).sqrt() - r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                self.blend(xx, yy, c, (cov * a as f32) as u32);
            }
        }
    }

    fn disc_fill(&mut self, cx: f32, cy: f32, r: f32, c: [u8; 3], a: u32) {
        for yy in (cy - r).floor() as i32..(cy + r).ceil() as i32 {
            for xx in (cx - r).floor() as i32..(cx + r).ceil() as i32 {
                let d = ((xx as f32 + 0.5 - cx).powi(2) + (yy as f32 + 0.5 - cy).powi(2)).sqrt();
                let cov = (r - d + 0.5).clamp(0.0, 1.0);
                self.blend(xx, yy, c, (cov * a as f32) as u32);
            }
        }
    }
}

pub fn decode_png(bytes: &[u8]) -> Rgba {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let Ok(mut reader) = dec.read_info() else {
        return Rgba::new(1, 1);
    };
    let mut buf = vec![0; reader.output_buffer_size()];
    let Ok(info) = reader.next_frame(&mut buf) else {
        return Rgba::new(1, 1);
    };
    let n = (info.width * info.height) as usize;
    let px = match info.color_type {
        png::ColorType::Rgba => buf[..n * 4].to_vec(),
        png::ColorType::Rgb => buf[..n * 3]
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf[..n * 2]
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        _ => buf[..n].iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
    };
    Rgba {
        w: info.width,
        h: info.height,
        px,
    }
}

// ---------------------------------------------------------------------------------------------
// Text, mixed case in slot's label font

pub fn text_width(text: &str, px: f32) -> f32 {
    let Some(f) = slot_ui::text::label_font() else {
        return 0.0;
    };
    text.chars().map(|c| f.metrics(c, px).advance_width).sum()
}

#[derive(Copy, Clone, PartialEq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

/// Draw `text` with its vertical middle at `y`. Returns the drawn width. Cut with an ellipsis
/// to fit `max_w`.
pub fn draw_text(
    img: &mut Rgba,
    x: f32,
    y: f32,
    text: &str,
    px: f32,
    c: [u8; 3],
    align: Align,
    max_w: f32,
) -> f32 {
    let Some(f) = slot_ui::text::label_font() else {
        return 0.0;
    };
    let mut shown: String = text.to_string();
    if text_width(&shown, px) > max_w {
        while !shown.is_empty() && text_width(&format!("{shown}…"), px) > max_w {
            shown.pop();
        }
        shown = format!("{}…", shown.trim_end());
    }
    let w = text_width(&shown, px);
    let Some(vm) = f.horizontal_line_metrics(px) else {
        return 0.0;
    };
    let baseline = y + (vm.ascent + vm.descent) / 2.0 + px * 0.04;
    let mut pen = match align {
        Align::Left => x,
        Align::Centre => x - w / 2.0,
        Align::Right => x - w,
    };
    for ch in shown.chars() {
        let (m, cov) = f.rasterize(ch, px);
        let ox = (pen + m.xmin as f32).round() as i32;
        let oy = (baseline - (m.height as f32 + m.ymin as f32)).round() as i32;
        for gy in 0..m.height {
            for gx in 0..m.width {
                let a = cov[gy * m.width + gx] as u32;
                img.blend(ox + gx as i32, oy + gy as i32, c, a);
            }
        }
        pen += m.advance_width;
    }
    w
}

/// Text with the soft drop shadow the shelf titles use.
fn shadowed_text(
    img: &mut Rgba,
    x: f32,
    y: f32,
    text: &str,
    px: f32,
    c: [u8; 3],
    align: Align,
    max_w: f32,
) {
    let mut sh = Rgba::new(img.w, img.h);
    draw_text(&mut sh, x, y + 2.0, text, px, [0, 0, 0], align, max_w);
    let sh = blur_alpha(&sh, 2);
    for i in 0..(img.w * img.h) as usize {
        let a = sh.px[i * 4 + 3] as u32 * 170 / 255;
        if a > 0 {
            img.blend(
                (i as u32 % img.w) as i32,
                (i as u32 / img.w) as i32,
                [0, 0, 0],
                a,
            );
        }
    }
    draw_text(img, x, y, text, px, c, align, max_w);
}

fn blur_alpha(src: &Rgba, r: i32) -> Rgba {
    let (w, h) = (src.w as i32, src.h as i32);
    let mut tmp = vec![0u32; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let mut s = 0;
            for k in -r..=r {
                let xx = (x + k).clamp(0, w - 1);
                s += src.px[((y * w + xx) * 4 + 3) as usize] as u32;
            }
            tmp[(y * w + x) as usize] = s / (2 * r as u32 + 1);
        }
    }
    let mut out = Rgba::new(src.w, src.h);
    for y in 0..h {
        for x in 0..w {
            let mut s = 0;
            for k in -r..=r {
                let yy = (y + k).clamp(0, h - 1);
                s += tmp[(yy * w + x) as usize];
            }
            out.px[((y * w + x) * 4 + 3) as usize] = (s / (2 * r as u32 + 1)) as u8;
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Album pictures

/// The cover as a `side` x `side` square (box filtered). No cover: Josh's plain cover, white
/// with the title in black.
pub fn cover_square(cover: Option<&Cover>, title: &str, side: u32) -> Rgba {
    let Some(c) = cover else {
        let mut img = Rgba::filled(side, side, [255, 255, 255, 255]);
        let mut px = side as f32 * 0.107;
        while px > 8.0 && text_width(title, px) > side as f32 * 0.8 {
            px -= 1.0;
        }
        draw_text(
            &mut img,
            side as f32 / 2.0,
            side as f32 / 2.0,
            title,
            px,
            [0, 0, 0],
            Align::Centre,
            side as f32 * 0.9,
        );
        return img;
    };
    let mut out = Rgba::new(side, side);
    for dy in 0..side {
        let sy0 = dy * c.h / side;
        let sy1 = ((dy + 1) * c.h / side).max(sy0 + 1).min(c.h);
        for dx in 0..side {
            let sx0 = dx * c.w / side;
            let sx1 = ((dx + 1) * c.w / side).max(sx0 + 1).min(c.w);
            let mut sum = [0u32; 3];
            let mut n = 0;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    let i = ((sy * c.w + sx) * 3) as usize;
                    for k in 0..3 {
                        sum[k] += c.rgb[i + k] as u32;
                    }
                    n += 1;
                }
            }
            let o = out.at(dx, dy);
            let n = n.max(1);
            out.px[o..o + 4].copy_from_slice(&[
                (sum[0] / n) as u8,
                (sum[1] / n) as u8,
                (sum[2] / n) as u8,
                255,
            ]);
        }
    }
    out
}

fn sample(img: &Rgba, u: f32, v: f32) -> [f32; 4] {
    let x = (u * img.w as f32 - 0.5).clamp(0.0, img.w as f32 - 1.0);
    let y = (v * img.h as f32 - 0.5).clamp(0.0, img.h as f32 - 1.0);
    let (x0, y0) = (x.floor() as u32, y.floor() as u32);
    let (x1, y1) = ((x0 + 1).min(img.w - 1), (y0 + 1).min(img.h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let p = |x, y| {
        let i = img.at(x, y);
        [
            img.px[i] as f32,
            img.px[i + 1] as f32,
            img.px[i + 2] as f32,
            img.px[i + 3] as f32,
        ]
    };
    let (a, b, c, d) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
    let mut out = [0.0; 4];
    for k in 0..4 {
        out[k] =
            (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy;
    }
    out
}

/// A printed CD (Josh, 2026-11-21): the label ring is plain white print with the album title
/// set in black along the top arc, near the outer edge, like the lettering on a pressed disc.
/// It turns with the disc. The hole, the clear hub and the silver rim stay as they are.
pub fn disc(base: &Rgba, title: &str) -> Rgba {
    let mut out = base.clone();
    let n = out.w as f32;
    let (c, r) = (n / 2.0, n / 2.0);
    for y in 0..out.h {
        for x in 0..out.w {
            let (dx, dy) = (x as f32 + 0.5 - c, y as f32 + 0.5 - c);
            let rho = (dx * dx + dy * dy).sqrt() / r;
            if !(LABEL_IN - 0.01..=LABEL_OUT + 0.01).contains(&rho) {
                continue;
            }
            let edge = ((LABEL_OUT - rho) * r + 0.5).clamp(0.0, 1.0)
                * ((rho - LABEL_IN) * r + 0.5).clamp(0.0, 1.0);
            out.blend(x as i32, y as i32, [248, 247, 244], (edge * 255.0) as u32);
        }
    }
    for (rr, a) in [(LABEL_OUT, 200u32), (LABEL_IN, 220)] {
        ring(&mut out, c, c, rr * r, 1.0, [250, 250, 250], a);
    }
    arc_text(&mut out, c, r, title);
    out
}

/// `title` along the top of the label ring, reading left to right, letters standing outward.
fn arc_text(img: &mut Rgba, c: f32, r: f32, title: &str) {
    const S: f32 = 3.0;
    let Some(f) = slot_ui::text::label_font() else {
        return;
    };
    let base_r = r * 0.66;
    // up to about two thirds of the way round, shrinking the type for long titles
    let mut px = r * 0.15;
    while px > r * 0.07 && text_width(title, px) > base_r * PI * 1.3 {
        px -= 0.5;
    }
    let Some(vm) = f.horizontal_line_metrics(px * S) else {
        return;
    };
    let tw = text_width(title, px * S);
    let (sw, sh) = (
        tw.ceil() as usize + 2,
        (vm.ascent - vm.descent).ceil() as usize + 2,
    );
    let baseline = vm.ascent.ceil() + 1.0;
    let mut strip = vec![0u8; sw * sh];
    let mut pen = 1.0;
    for ch in title.chars() {
        let (m, cov) = f.rasterize(ch, px * S);
        let ox = (pen + m.xmin as f32).round() as i32;
        let oy = (baseline - (m.height as f32 + m.ymin as f32)).round() as i32;
        for gy in 0..m.height {
            for gx in 0..m.width {
                let (x, y) = (ox + gx as i32, oy + gy as i32);
                if x >= 0 && y >= 0 && (x as usize) < sw && (y as usize) < sh {
                    let i = y as usize * sw + x as usize;
                    strip[i] = strip[i].max(cov[gy * m.width + gx]);
                }
            }
        }
        pen += m.advance_width;
    }
    // the arc is centred on the top of the disc
    let span = tw / S / base_r;
    let start = -PI / 2.0 - span / 2.0;
    let at = |u: f32, v: f32| -> f32 {
        let (x, y) = (u - 0.5, v - 0.5);
        if x < 0.0 || y < 0.0 || x >= (sw - 1) as f32 || y >= (sh - 1) as f32 {
            return 0.0;
        }
        let (x0, y0) = (x as usize, y as usize);
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let g = |x: usize, y: usize| strip[y * sw + x] as f32;
        (g(x0, y0) * (1.0 - fx) + g(x0 + 1, y0) * fx) * (1.0 - fy)
            + (g(x0, y0 + 1) * (1.0 - fx) + g(x0 + 1, y0 + 1) * fx) * fy
    };
    let size = img.w;
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = (x as f32 + 0.5 - c, y as f32 + 0.5 - c);
            let rho = (dx * dx + dy * dy).sqrt();
            if rho < r * LABEL_IN || rho > r * LABEL_OUT {
                continue;
            }
            let mut phi = dy.atan2(dx) - start;
            while phi < -PI {
                phi += 2.0 * PI;
            }
            while phi > PI {
                phi -= 2.0 * PI;
            }
            if phi < 0.0 || phi > span {
                continue;
            }
            let u = phi * base_r * S + 1.0;
            let v = baseline - (rho - base_r) * S;
            // a 3x3 average of the 3x strip is the pixel's ink
            let mut ink = 0.0;
            for k in [-1.0, 0.0, 1.0] {
                for l in [-1.0, 0.0, 1.0] {
                    ink += at(u + k, v + l);
                }
            }
            let a = (ink / 9.0) as u32;
            img.blend(x as i32, y as i32, [0x16, 0x15, 0x14], a.min(255));
        }
    }
}

fn ring(img: &mut Rgba, cx: f32, cy: f32, r: f32, width: f32, col: [u8; 3], a: u32) {
    for yy in (cy - r - 2.0) as i32..(cy + r + 2.0) as i32 {
        for xx in (cx - r - 2.0) as i32..(cx + r + 2.0) as i32 {
            let d = ((xx as f32 + 0.5 - cx).powi(2) + (yy as f32 + 0.5 - cy).powi(2)).sqrt();
            let cov = (width / 2.0 + 0.5 - (d - r).abs()).clamp(0.0, 1.0);
            img.blend(xx, yy, col, (cov * a as f32) as u32);
        }
    }
}

/// The cover shrunk to a few pixels: the GPU stretches it into a soft wash behind the player.
pub fn tiny(cover: &Rgba) -> Rgba {
    let side = 8;
    let mut out = Rgba::new(side, side);
    for y in 0..side {
        for x in 0..side {
            let s = sample(
                cover,
                (x as f32 + 0.5) / side as f32,
                (y as f32 + 0.5) / side as f32,
            );
            let i = out.at(x, y);
            out.px[i..i + 4].copy_from_slice(&[s[0] as u8, s[1] as u8, s[2] as u8, 255]);
        }
    }
    out
}

/// The back of the booklet, seen through the open lid: the cover blurred and darkened, the
/// album title and the track list.
pub fn booklet(cover: &Rgba, title: &str, artist: Option<&str>, tracks: &[String]) -> Rgba {
    let [_, _, side, _] = OPEN_PAGE;
    let soft = tiny(cover);
    let mut img = Rgba::new(side, side);
    for y in 0..side {
        for x in 0..side {
            let s = sample(&soft, x as f32 / side as f32, y as f32 / side as f32);
            let i = img.at(x, y);
            let mix = |v: f32, d: f32| (v * 0.45 + d * 0.55) as u8;
            img.px[i..i + 4].copy_from_slice(&[
                mix(s[0], 20.0),
                mix(s[1], 8.0),
                mix(s[2], 34.0),
                255,
            ]);
        }
    }
    let w = side as f32;
    draw_text(
        &mut img,
        14.0,
        22.0,
        &title.to_uppercase(),
        15.0,
        [255, 240, 230],
        Align::Left,
        w - 24.0,
    );
    let rows = tracks.len().min(12);
    let pitch = if rows > 10 { 10.5 } else { 12.0 };
    for (i, t) in tracks.iter().take(rows).enumerate() {
        let y = 44.0 + i as f32 * pitch;
        draw_text(
            &mut img,
            26.0,
            y,
            &format!("{}", i + 1),
            9.0,
            [255, 220, 235],
            Align::Right,
            20.0,
        );
        draw_text(
            &mut img,
            32.0,
            y,
            t,
            9.0,
            [255, 220, 235],
            Align::Left,
            w - 44.0,
        );
    }
    if let Some(a) = artist {
        draw_text(
            &mut img,
            14.0,
            w - 14.0,
            a,
            8.0,
            [255, 200, 225],
            Align::Left,
            w - 24.0,
        );
    }
    img
}

/// Album title and artist under the selected case on the shelf.
pub fn caption(w: u32, title: &str, artist: Option<&str>) -> Rgba {
    let mut img = Rgba::new(w, 46);
    let cx = w as f32 / 2.0;
    shadowed_text(
        &mut img,
        cx,
        12.0,
        title,
        18.0,
        INK,
        Align::Centre,
        w as f32 - 40.0,
    );
    if let Some(a) = artist {
        shadowed_text(
            &mut img,
            cx,
            34.0,
            a,
            14.0,
            DIM,
            Align::Centre,
            w as f32 - 40.0,
        );
    }
    img
}

fn legend_row(img: &mut Rgba, x: f32, y: f32, icons: &[&Rgba], label: &str, right: bool) {
    let px = 16.0;
    let tw = text_width(label, px);
    let total = icons.iter().map(|i| i.w as f32 + 2.0).sum::<f32>() - 2.0 + 6.0 + tw;
    let mut cx = if right { x - total } else { x };
    for i in icons {
        img.over(i, cx as i32, (y - i.h as f32 / 2.0).round() as i32);
        cx += i.w as f32 + 2.0;
    }
    draw_text(img, cx + 4.0, y, label, px, INK, Align::Left, tw + 4.0);
}

pub struct Legends {
    pub up: Rgba,
    pub down: Rgba,
    pub left: Rgba,
    pub right: Rgba,
    pub menu: Rgba,
    pub a: Rgba,
    pub b: Rgba,
}

impl Legends {
    pub fn load() -> Legends {
        Legends {
            up: decode_png(parts::LEGEND_UP),
            down: decode_png(parts::LEGEND_DOWN),
            left: decode_png(parts::LEGEND_LEFT),
            right: decode_png(parts::LEGEND_RIGHT),
            menu: decode_png(parts::LEGEND_MENU),
            a: decode_png(parts::LEGEND_A),
            b: decode_png(parts::LEGEND_B),
        }
    }
}

/// The footer hints of the player: back/next on the left, pause and eject on the right
/// (Josh: Up back, Down next, B pause, Start eject).
pub fn player_hints(w: u32, l: &Legends, paused: bool) -> Rgba {
    let mut img = Rgba::new(w, 30);
    legend_row(
        &mut img,
        22.0,
        15.0,
        &[&l.up, &l.down],
        "Back / Next",
        false,
    );
    let ex = w as f32 - 22.0;
    let eject_w = legend_text_row(&mut img, ex, 15.0, "START", "Eject");
    legend_row(
        &mut img,
        ex - eject_w - 22.0,
        15.0,
        &[&l.b],
        if paused { "Play" } else { "Pause" },
        true,
    );
    img
}

/// A pill with a button name (for START, which has no round legend) and a label, right aligned
/// at `x`. Returns its width.
fn legend_text_row(img: &mut Rgba, x: f32, y: f32, key: &str, label: &str) -> f32 {
    let (kpx, px) = (11.0, 16.0);
    let kw = text_width(key, kpx) + 12.0;
    let tw = text_width(label, px);
    let total = kw + 6.0 + tw;
    let x0 = x - total;
    img.round_rect(x0, y - 9.0, kw, 18.0, 9.0, [0xd8, 0xd4, 0xcc], 255);
    draw_text(
        img,
        x0 + kw / 2.0,
        y,
        key,
        kpx,
        [0x24, 0x22, 0x20],
        Align::Centre,
        kw,
    );
    draw_text(img, x0 + kw + 6.0, y, label, px, INK, Align::Left, tw + 4.0);
    total
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelView {
    pub title: String,
    pub artist: Option<String>,
    pub tracks: Vec<String>,
    pub durations: Vec<Option<u64>>,
    pub highlight: usize,
    pub playing: Option<usize>,
    pub paused: bool,
    pub elapsed_s: u64,
    pub total_s: Option<u64>,
}

fn clock(s: u64) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

pub const PANEL_X: f32 = 284.0;

/// The right side of the player, from x = PANEL_X to the right edge, top to the footer band.
pub fn panel(v: &PanelView, w: u32, h: u32) -> Rgba {
    let mut img = Rgba::new(w, h);
    let x0 = 12.0;
    let x1 = w as f32 - 24.0;
    let span = x1 - x0;
    shadowed_text(&mut img, x0, 44.0, &v.title, 26.0, INK, Align::Left, span);
    if let Some(a) = &v.artist {
        draw_text(&mut img, x0, 72.0, a, 16.0, DIM, Align::Left, span);
    }
    img.rect(x0, 88.0, span, 1.0, [255, 255, 255], 40);
    let py = h as f32 - 54.0;
    let row_h = 24.0;
    let top = 95.0;
    let rows = (((py - 26.0) - top) / row_h).floor().max(1.0) as usize;
    let first = v
        .highlight
        .saturating_sub(rows / 2)
        .min(v.tracks.len().saturating_sub(rows));
    for (i, t) in v.tracks.iter().enumerate().skip(first).take(rows) {
        let y = top + (i - first) as f32 * row_h;
        let cy = y + row_h / 2.0;
        let dur = v
            .durations
            .get(i)
            .copied()
            .flatten()
            .map(clock)
            .unwrap_or_default();
        if i == v.highlight {
            img.round_rect(x0 - 8.0, y + 3.0, span + 14.0, row_h, 6.0, [0, 0, 0], 70);
            img.round_rect(x0 - 8.0, y + 1.0, span + 14.0, row_h - 2.0, 6.0, INK, 240);
            let ink = [0x1a, 0x19, 0x17];
            let sub = [90, 86, 80];
            if Some(i) == v.playing {
                bars(&mut img, x0 + 6.0, cy, [0xd0, 0x40, 0x78]);
            } else {
                draw_text(
                    &mut img,
                    x0 + 18.0,
                    cy - 1.0,
                    &format!("{}", i + 1),
                    15.0,
                    sub,
                    Align::Right,
                    30.0,
                );
            }
            draw_text(
                &mut img,
                x0 + 30.0,
                cy - 1.0,
                t,
                16.0,
                ink,
                Align::Left,
                span - 80.0,
            );
            draw_text(&mut img, x1, cy - 1.0, &dur, 15.0, sub, Align::Right, 60.0);
            continue;
        }
        if Some(i) == v.playing {
            bars(&mut img, x0 + 6.0, cy, ACCENT);
            draw_text(
                &mut img,
                x0 + 30.0,
                cy,
                t,
                16.0,
                ACCENT,
                Align::Left,
                span - 80.0,
            );
            draw_text(&mut img, x1, cy, &dur, 15.0, ACCENT, Align::Right, 60.0);
            continue;
        }
        draw_text(
            &mut img,
            x0 + 18.0,
            cy,
            &format!("{}", i + 1),
            15.0,
            [150, 144, 136],
            Align::Right,
            30.0,
        );
        draw_text(
            &mut img,
            x0 + 30.0,
            cy,
            t,
            16.0,
            INK,
            Align::Left,
            span - 80.0,
        );
        draw_text(
            &mut img,
            x1,
            cy,
            &dur,
            15.0,
            [170, 164, 156],
            Align::Right,
            60.0,
        );
    }
    // now playing and the progress bar
    let line = match v.playing {
        Some(p) => format!(
            "{}  {}. {}",
            if v.paused { "Paused" } else { "Now playing" },
            p + 1,
            v.tracks.get(p).map(String::as_str).unwrap_or("")
        ),
        None if v.elapsed_s == 0 => String::new(),
        None => "End of the disc".to_string(),
    };
    draw_text(&mut img, x0, py - 10.0, &line, 13.0, DIM, Align::Left, span);
    img.round_rect(x0, py + 4.0, span, 5.0, 2.5, [255, 255, 255], 50);
    if let (Some(_), Some(total)) = (v.playing, v.total_s.filter(|t| *t > 0)) {
        let frac = (v.elapsed_s.min(total) as f32 / total as f32).clamp(0.0, 1.0);
        let px = x0 + span * frac;
        img.round_rect(x0, py + 4.0, (px - x0).max(5.0), 5.0, 2.5, ACCENT, 255);
        img.disc_fill(px, py + 6.5, 6.0, INK, 255);
        draw_text(
            &mut img,
            x0,
            py + 24.0,
            &clock(v.elapsed_s),
            13.0,
            DIM,
            Align::Left,
            80.0,
        );
        draw_text(
            &mut img,
            x1,
            py + 24.0,
            &format!("-{}", clock(total.saturating_sub(v.elapsed_s))),
            13.0,
            DIM,
            Align::Right,
            80.0,
        );
    } else if v.playing.is_some() {
        draw_text(
            &mut img,
            x0,
            py + 24.0,
            &clock(v.elapsed_s),
            13.0,
            DIM,
            Align::Left,
            80.0,
        );
    }
    img
}

fn bars(img: &mut Rgba, x: f32, cy: f32, c: [u8; 3]) {
    for (k, h) in [9.0, 14.0, 6.0].iter().enumerate() {
        img.rect(x + k as f32 * 5.0, cy + 6.0 - h, 3.0, *h, c, 255);
    }
}

/// "No music yet" for an empty Music folder, centred on the shelf.
pub fn empty_note(w: u32) -> Rgba {
    let mut img = Rgba::new(w, 80);
    shadowed_text(
        &mut img,
        w as f32 / 2.0,
        24.0,
        "No albums yet",
        22.0,
        INK,
        Align::Centre,
        w as f32,
    );
    shadowed_text(
        &mut img,
        w as f32 / 2.0,
        56.0,
        "Add them at sp.local, on the Music page",
        15.0,
        DIM,
        Align::Centre,
        w as f32,
    );
    img
}
