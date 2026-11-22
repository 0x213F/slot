//! Music on the card (Josh's build): `Music/<Album>/NN Title.mp3` plus an optional `cover.png`
//! (or `cover.jpg`). The folder name is the album title, the file names give the order and the
//! track titles, so the device, the web page and a plain file copy all agree. The player decodes
//! MP3 on its own thread into the same audio ring the games use.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::audio::Ring;

pub const DIR: &str = "Music";
pub const TRACK_EXTENSIONS: [&str; 1] = ["mp3"];
pub const COVER_NAMES: [&str; 5] = [
    "cover.png",
    "cover.jpg",
    "cover.jpeg",
    "folder.png",
    "folder.jpg",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    pub file: String,
    pub path: PathBuf,
    pub title: String,
    pub number: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Album {
    pub name: String,
    pub dir: PathBuf,
    pub cover: Option<PathBuf>,
    pub tracks: Vec<Track>,
}

pub fn is_track(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    !name.starts_with('.')
        && TRACK_EXTENSIONS
            .iter()
            .any(|e| lower.ends_with(&format!(".{e}")))
}

/// "07 Spanish Cabage.mp3" -> (Some(7), "Spanish Cabage"). Only a 1-3 digit lead counts as a
/// track number, so "2026-06-10 Improv #1.mp3" keeps its date.
pub fn split_name(file: &str) -> (Option<u32>, String) {
    let stem = Path::new(file)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let digits = stem.chars().take_while(|c| c.is_ascii_digit()).count();
    if (1..=3).contains(&digits) {
        let rest = &stem[digits..];
        if let Some(sep) = rest
            .chars()
            .next()
            .filter(|c| matches!(c, ' ' | '.' | '-' | '_'))
        {
            let title = rest[sep.len_utf8()..]
                .trim_start_matches([' ', '-', '.', '_'])
                .trim();
            if !title.is_empty() {
                return (stem[..digits].parse().ok(), title.to_string());
            }
        }
    }
    (None, stem.trim().to_string())
}

/// The file name for track `n` (1-based) called `title`, e.g. "03 Happy Thing.mp3".
pub fn numbered(n: usize, title: &str, ext: &str) -> String {
    format!("{n:02} {}.{ext}", clean_title(title))
}

/// A title the card can store as a file name: no slashes, colons and the like, no trailing dot.
pub fn clean_title(title: &str) -> String {
    let s: String = title
        .chars()
        .map(|c| {
            if c.is_control() || "\\/:*?\"<>|".contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    s.trim().trim_end_matches(['.', ' ']).to_string()
}

pub fn extension(file: &str) -> String {
    Path::new(file)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_else(|| "mp3".to_string())
}

pub fn cover_of(dir: &Path) -> Option<PathBuf> {
    let names: Vec<String> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    COVER_NAMES.iter().find_map(|want| {
        names
            .iter()
            .find(|n| n.eq_ignore_ascii_case(want))
            .map(|n| dir.join(n))
    })
}

pub fn tracks_in(dir: &Path) -> Vec<Track> {
    let mut tracks: Vec<Track> = fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().is_file())
                .filter_map(|e| {
                    let file = e.file_name().into_string().ok()?;
                    if !is_track(&file) {
                        return None;
                    }
                    let (number, title) = split_name(&file);
                    Some(Track {
                        path: e.path(),
                        file,
                        title,
                        number,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    tracks.sort_by(|a, b| {
        (a.number.unwrap_or(u32::MAX), a.file.to_lowercase())
            .cmp(&(b.number.unwrap_or(u32::MAX), b.file.to_lowercase()))
    });
    tracks
}

pub fn album_at(dir: &Path) -> Album {
    Album {
        name: dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        dir: dir.to_path_buf(),
        cover: cover_of(dir),
        tracks: tracks_in(dir),
    }
}

/// Every album folder under `Music/`, A-Z. Empty folders count (the web page makes them first).
pub fn scan(root: &Path) -> Vec<Album> {
    let Ok(rd) = fs::read_dir(root.join(DIR)) else {
        return Vec::new();
    };
    let mut albums: Vec<Album> = rd
        .flatten()
        .filter(|e| e.path().is_dir() && !e.file_name().to_string_lossy().starts_with('.'))
        .map(|e| album_at(&e.path()))
        .collect();
    albums.sort_by_key(|a| a.name.to_lowercase());
    albums
}

// ---------------------------------------------------------------------------------------------
// Player

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    paused: AtomicBool,
    finished: AtomicBool,
    failed: AtomicBool,
    pos_ms: AtomicU64,
    dur_ms: AtomicU64,
    volume: AtomicU8,
}

/// One track playing. Dropping it (or `stop`) ends the decoder thread.
pub struct Playing {
    shared: Arc<Shared>,
}

impl Playing {
    pub fn start(path: PathBuf, ring: Arc<Ring>, volume: u8) -> Playing {
        let shared = Arc::new(Shared::default());
        shared.volume.store(volume, Ordering::Relaxed);
        let s = shared.clone();
        let spawned = thread::Builder::new().name("music".into()).spawn(move || {
            if let Err(e) = decode(&path, &ring, &s) {
                eprintln!("slot: music: {}: {e}", path.display());
                s.failed.store(true, Ordering::Relaxed);
            }
            s.finished.store(true, Ordering::Relaxed);
        });
        if spawned.is_err() {
            shared.failed.store(true, Ordering::Relaxed);
            shared.finished.store(true, Ordering::Relaxed);
        }
        Playing { shared }
    }

    pub fn stop(&self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }

    pub fn set_paused(&self, paused: bool) {
        self.shared.paused.store(paused, Ordering::Relaxed);
    }

    pub fn set_volume(&self, volume: u8) {
        self.shared.volume.store(volume, Ordering::Relaxed);
    }

    /// True once the track has played out (or could not be read). Not after `stop`.
    pub fn finished(&self) -> bool {
        self.shared.finished.load(Ordering::Relaxed) && !self.shared.stop.load(Ordering::Relaxed)
    }

    pub fn failed(&self) -> bool {
        self.shared.failed.load(Ordering::Relaxed)
    }

    pub fn position_ms(&self) -> u64 {
        self.shared.pos_ms.load(Ordering::Relaxed)
    }

    pub fn duration_ms(&self) -> Option<u64> {
        Some(self.shared.dur_ms.load(Ordering::Relaxed)).filter(|d| *d > 0)
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        self.stop();
    }
}

fn decode(path: &Path, ring: &Ring, s: &Shared) -> Result<(), String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::DecoderOptions;
    use symphonia::core::errors::Error;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let file = File::open(path).map_err(|e| e.to_string())?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("mp3");
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| e.to_string())?;
    let mut format = probed.format;
    let track = format.default_track().ok_or("no audio track")?;
    let id = track.id;
    let src_hz = track.codec_params.sample_rate.unwrap_or(44_100);
    if let Some(n) = track.codec_params.n_frames {
        s.dur_ms.store(n * 1000 / src_hz as u64, Ordering::Relaxed);
    }
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| e.to_string())?;

    let mut resampler: Option<(u32, crate::resample::Resampler)> = None;
    let mut stereo: Vec<i16> = Vec::new();
    let mut out: Vec<i16> = Vec::new();
    let mut played: u64 = 0;
    loop {
        if s.stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) => break,
            Err(e) => return Err(e.to_string()),
        };
        if packet.track_id() != id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(Error::DecodeError(_)) | Err(Error::IoError(_)) => continue,
            Err(e) => return Err(e.to_string()),
        };
        let spec = *decoded.spec();
        let channels = spec.channels.count().max(1);
        let frames = decoded.frames();
        let mut buf = SampleBuffer::<i16>::new(decoded.capacity() as u64, spec);
        buf.copy_interleaved_ref(decoded);
        let samples = buf.samples();
        stereo.clear();
        for f in 0..frames {
            let l = samples[f * channels];
            let r = if channels > 1 {
                samples[f * channels + 1]
            } else {
                l
            };
            stereo.push(l);
            stereo.push(r);
        }
        played += frames as u64;
        let rate = ring.sample_rate();
        if rate == 0 {
            thread::sleep(Duration::from_millis(20));
            continue;
        }
        let chunk: &mut Vec<i16> = if spec.rate == rate {
            out.clear();
            out.extend_from_slice(&stereo);
            &mut out
        } else {
            if resampler.as_ref().is_none_or(|(hz, _)| *hz != spec.rate) {
                resampler = Some((
                    spec.rate,
                    crate::resample::Resampler::new(spec.rate as f64, rate as f64),
                ));
            }
            if let Some((_, r)) = resampler.as_mut() {
                r.process(&stereo, &mut out);
            }
            &mut out
        };
        crate::audio::volume::apply(chunk, s.volume.load(Ordering::Relaxed));
        if !feed(ring, chunk, s) {
            return Ok(());
        }
        s.pos_ms
            .store(played * 1000 / spec.rate.max(1) as u64, Ordering::Relaxed);
    }
    // Let the last of it play out of the ring before calling the track done.
    let rate = ring.sample_rate().max(1) as u64;
    let left_ms = ring.queued_frames() as u64 * 1000 / rate;
    thread::sleep(Duration::from_millis(left_ms.min(500)));
    Ok(())
}

/// Push `samples` into the ring without overrunning it: wait for room, hold while paused.
fn feed(ring: &Ring, samples: &[i16], s: &Shared) -> bool {
    let mut rest = samples;
    while !rest.is_empty() {
        if s.stop.load(Ordering::Relaxed) {
            return false;
        }
        if s.paused.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(20));
            continue;
        }
        let cap = ring.capacity_frames();
        let room = cap.saturating_sub(ring.queued_frames()).saturating_sub(64);
        if cap == 0 {
            thread::sleep(Duration::from_millis(20));
            continue;
        }
        if room < 256 {
            thread::sleep(Duration::from_millis(4));
            continue;
        }
        let n = (room * 2).min(rest.len());
        ring.push(&rest[..n]);
        rest = &rest[n..];
    }
    true
}

// ---------------------------------------------------------------------------------------------
// Screen

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MusicView {
    pub w: u32,
    pub h: u32,
    pub albums: usize,
    pub album: usize,
    pub name: String,
    pub cover: Option<PathBuf>,
    pub tracks: Vec<String>,
    pub disc: bool,
    pub highlight: usize,
    pub playing: Option<usize>,
    pub paused: bool,
    pub elapsed_s: u64,
    pub total_s: Option<u64>,
}

const BG: [u8; 3] = [0x1b, 0x1a, 0x18];
const INK: [u8; 3] = [0xf6, 0xf4, 0xef];
const DIM: [u8; 3] = [0x8d, 0x8a, 0x84];
const BAR: [u8; 3] = [0x3a, 0x38, 0x34];

pub struct Cover {
    pub path: PathBuf,
    pub rgb: Vec<u8>,
    pub w: u32,
    pub h: u32,
}

/// Decode a cover (PNG or JPEG) to RGB.
pub fn load_cover(path: &Path) -> Option<Cover> {
    let bytes = fs::read(path).ok()?;
    let (rgb, w, h) = if bytes.starts_with(b"\x89PNG") {
        let mut dec = png::Decoder::new(std::io::Cursor::new(&bytes));
        dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = dec.read_info().ok()?;
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).ok()?;
        let px = (info.width * info.height) as usize;
        let rgb: Vec<u8> = match info.color_type {
            png::ColorType::Rgb => buf[..px * 3].to_vec(),
            png::ColorType::Rgba => buf[..px * 4]
                .chunks_exact(4)
                .flat_map(|p| {
                    let a = p[3] as u32;
                    [0, 1, 2].map(|i| ((p[i] as u32 * a + 255 * (255 - a)) / 255) as u8)
                })
                .collect(),
            png::ColorType::Grayscale => buf[..px].iter().flat_map(|g| [*g, *g, *g]).collect(),
            png::ColorType::GrayscaleAlpha => buf[..px * 2]
                .chunks_exact(2)
                .flat_map(|p| {
                    let g = ((p[0] as u32 * p[1] as u32 + 255 * (255 - p[1] as u32)) / 255) as u8;
                    [g, g, g]
                })
                .collect(),
            _ => return None,
        };
        (rgb, info.width, info.height)
    } else {
        let mut dec = jpeg_decoder::Decoder::new(std::io::Cursor::new(&bytes));
        let pixels = dec.decode().ok()?;
        let info = dec.info()?;
        let rgb = match info.pixel_format {
            jpeg_decoder::PixelFormat::RGB24 => pixels,
            jpeg_decoder::PixelFormat::L8 => pixels.iter().flat_map(|g| [*g, *g, *g]).collect(),
            _ => return None,
        };
        (rgb, info.width as u32, info.height as u32)
    };
    (w > 0 && h > 0 && rgb.len() >= (w * h * 3) as usize).then(|| Cover {
        path: path.to_path_buf(),
        rgb,
        w,
        h,
    })
}

struct Img<'a> {
    rgba: &'a mut [u8],
    w: u32,
    h: u32,
}

impl Img<'_> {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
        for yy in y.max(0)..(y + h).min(self.h as i32) {
            for xx in x.max(0)..(x + w).min(self.w as i32) {
                let i = ((yy as u32 * self.w + xx as u32) * 4) as usize;
                self.rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 0xff]);
            }
        }
    }

    fn text(
        &mut self,
        x: i32,
        y: i32,
        w: u32,
        h: u32,
        text: &str,
        px: f32,
        centred: bool,
        c: [u8; 3],
    ) {
        let Some(font) = slot_ui::text::label_font() else {
            return;
        };
        if w == 0 || h == 0 || text.is_empty() {
            return;
        }
        let layout = slot_ui::text::fit(font, text, w as f32, 1, px, (px * 0.6).max(10.0));
        let cov = if centred {
            slot_ui::text::coverage(w, h, &layout)
        } else {
            slot_ui::text::coverage_left(w, h, &layout, 0.0)
        };
        for (i, a) in cov.into_iter().enumerate() {
            if a == 0 {
                continue;
            }
            let (xx, yy) = (x + (i as u32 % w) as i32, y + (i as u32 / w) as i32);
            if xx < 0 || yy < 0 || xx >= self.w as i32 || yy >= self.h as i32 {
                continue;
            }
            let o = ((yy as u32 * self.w + xx as u32) * 4) as usize;
            let a = a as u32;
            for k in 0..3 {
                self.rgba[o + k] =
                    ((c[k] as u32 * a + self.rgba[o + k] as u32 * (255 - a)) / 255) as u8;
            }
        }
    }

    /// Box-filtered copy of `cover` into the square at (x, y) of side `side`.
    fn cover(&mut self, x: i32, y: i32, side: u32, cover: Option<&Cover>, name: &str) {
        let Some(c) = cover else {
            self.rect(x, y, side as i32, side as i32, [0xff, 0xff, 0xff]);
            self.text(
                x + 12,
                y,
                side - 24,
                side,
                name,
                side as f32 / 7.0,
                true,
                [0, 0, 0],
            );
            return;
        };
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
                        sum[0] += c.rgb[i] as u32;
                        sum[1] += c.rgb[i + 1] as u32;
                        sum[2] += c.rgb[i + 2] as u32;
                        n += 1;
                    }
                }
                let (px, py) = (x + dx as i32, y + dy as i32);
                if px < 0 || py < 0 || px >= self.w as i32 || py >= self.h as i32 || n == 0 {
                    continue;
                }
                let o = ((py as u32 * self.w + px as u32) * 4) as usize;
                self.rgba[o..o + 4].copy_from_slice(&[
                    (sum[0] / n) as u8,
                    (sum[1] / n) as u8,
                    (sum[2] / n) as u8,
                    0xff,
                ]);
            }
        }
    }

    fn triangle(&mut self, x: i32, y: i32, size: i32, c: [u8; 3]) {
        for row in 0..size {
            let half = if row < size / 2 { row } else { size - 1 - row };
            self.rect(x, y + row, half + 1, 1, c);
        }
    }
}

fn clock(s: u64) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

/// The whole music screen as one RGBA picture of `view.w` x `view.h`.
pub fn render(view: &MusicView, cover: Option<&Cover>) -> Vec<u8> {
    let (w, h) = (view.w.max(1), view.h.max(1));
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let mut img = Img {
        rgba: &mut rgba,
        w,
        h,
    };
    img.rect(0, 0, w as i32, h as i32, BG);
    let (wi, hi) = (w as i32, h as i32);
    if view.albums == 0 {
        img.text(20, hi / 2 - 60, w - 40, 50, "No music yet", 34.0, true, INK);
        img.text(
            20,
            hi / 2,
            w - 40,
            40,
            "Add albums at sp.local > Music",
            22.0,
            true,
            DIM,
        );
        img.text(20, hi - 50, w - 40, 36, "B Back", 20.0, true, DIM);
        return rgba;
    }
    let cover = cover.filter(|c| Some(&c.path) == view.cover.as_ref());
    if !view.disc {
        let side = (h as f32 * 0.56) as u32;
        let x = (wi - side as i32) / 2;
        let y = (hi as f32 * 0.07) as i32;
        img.cover(x, y, side, cover, &view.name);
        let ty = y + side as i32 + 14;
        img.text(20, ty, w - 40, 50, &view.name, 34.0, true, INK);
        let count = match view.tracks.len() {
            1 => "1 track".to_string(),
            n => format!("{n} tracks"),
        };
        img.text(
            20,
            ty + 48,
            w - 40,
            30,
            &format!("{} of {}  ·  {count}", view.album + 1, view.albums),
            20.0,
            true,
            DIM,
        );
        if view.albums > 1 {
            let mid = y + side as i32 / 2;
            for (ax, flip) in [(x - 44, true), (x + side as i32 + 24, false)] {
                for row in 0..28 {
                    let half = if row < 14 { row } else { 27 - row };
                    let len = half + 1;
                    let sx = if flip { ax + 14 - half } else { ax };
                    img.rect(sx, mid - 14 + row, len, 1, DIM);
                }
            }
        }
        img.text(
            20,
            hi - 44,
            w - 40,
            34,
            "A Play  ·  B Back",
            20.0,
            true,
            DIM,
        );
        return rgba;
    }

    // Disc in: cover on the left, track list on the right, progress along the bottom.
    let pad = 24;
    let side = ((h as f32 * 0.42) as u32).min(w / 3);
    img.cover(pad, pad + 8, side, cover, &view.name);
    img.text(
        pad,
        pad + 16 + side as i32,
        side,
        40,
        &view.name,
        24.0,
        true,
        INK,
    );
    if let Some(p) = view.playing {
        let state = if view.paused { "Paused" } else { "Playing" };
        img.text(
            pad,
            pad + 56 + side as i32,
            side,
            30,
            &format!("{state} {}/{}", p + 1, view.tracks.len()),
            18.0,
            true,
            DIM,
        );
    }
    let lx = pad * 2 + side as i32;
    let lw = (wi - lx - pad).max(40) as u32;
    let row_h = 40;
    let list_top = pad;
    let list_bottom = hi - 96;
    let rows = ((list_bottom - list_top) / row_h).max(1) as usize;
    let first = view
        .highlight
        .saturating_sub(rows / 2)
        .min(view.tracks.len().saturating_sub(rows));
    for (i, title) in view.tracks.iter().enumerate().skip(first).take(rows) {
        let y = list_top + (i - first) as i32 * row_h;
        let lit = i == view.highlight;
        if lit {
            img.rect(lx, y, lw as i32, row_h - 4, BAR);
        }
        let ink = if lit || Some(i) == view.playing {
            INK
        } else {
            DIM
        };
        if Some(i) == view.playing {
            img.triangle(lx + 10, y + (row_h - 4) / 2 - 8, 16, INK);
        } else {
            img.text(
                lx,
                y,
                34,
                (row_h - 4) as u32,
                &format!("{}", i + 1),
                18.0,
                true,
                ink,
            );
        }
        img.text(
            lx + 40,
            y,
            lw.saturating_sub(48),
            (row_h - 4) as u32,
            title,
            22.0,
            false,
            ink,
        );
    }
    // Progress.
    let by = hi - 84;
    img.rect(pad, by, wi - 2 * pad, 6, BAR);
    if let (Some(total), Some(_)) = (view.total_s.filter(|t| *t > 0), view.playing) {
        let done = ((wi - 2 * pad) as u64 * view.elapsed_s.min(total) / total) as i32;
        img.rect(pad, by, done, 6, INK);
    }
    if view.playing.is_some() {
        let t = match view.total_s {
            Some(total) => format!("{} / {}", clock(view.elapsed_s), clock(total)),
            None => clock(view.elapsed_s),
        };
        img.text(pad, by + 10, 200, 30, &t, 18.0, false, DIM);
    }
    img.text(
        20,
        hi - 44,
        w - 40,
        34,
        "Up/Down Pick  ·  A Pause  ·  B Eject",
        20.0,
        true,
        DIM,
    );
    rgba
}
