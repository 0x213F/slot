//! Josh's build: the Music screen, his "CD player" (music/README.md and mockups/).
//!
//! Albums stand on a shelf as jewel cases. A on one opens the case, the disc slides down into
//! the disc slot the way a cart goes into the cart slot (same catch-and-seat curve, same click),
//! and the player fades in with the disc already spinning. 1.8 s after the disc seats, track 1
//! plays. Up is back, Down is next (the track starts 0.45 s after the last press), B or A
//! pauses, Start or MENU ejects: the player fades, the disc rises back into the case, the case
//! closes. The audio runs in the Session (it owns the audio ring), which takes `MusicCmd`s.

use std::f32::consts::PI;
use std::path::PathBuf;

use slot_gfx::{Canvas, Draw, TexId};
use slot_input::{Action, Btn, Millis};
use slot_ui::{
    band_y, draw_footer, draw_slot_back, draw_slot_front, ease, footer_ink, travel, QuickRow,
};

use super::{App, Phase, EJECT_S, INSERT_S, SEATED_AT};
use crate::audio::Sfx;
use crate::music::{self, Album};
use crate::music_art::{self as art, PanelView};

/// Josh (2026-11-22): 1.8 s from the disc seating to track 1 (was 1.4 s).
pub const CHOOSE_MS: Millis = 1800;
/// Back and next start the track this long after the last press.
const SKIP_MS: Millis = 450;
const OPEN_S: f32 = 0.45;
const REVEAL_S: f32 = 0.4;
const HIDE_S: f32 = 0.3;
const EJECT_HOLD_S: f32 = 0.15;
const CLOSE_S: f32 = 0.4;
const SPIN_HZ: f32 = 0.45;

const SIDE: f32 = 0.78;
const SPACING: f32 = 252.0;
const FAR_SPACING: f32 = 190.0;
const OPEN_SCALE: f32 = 196.0 / art::CASE_W as f32;
const DISC_R: f32 = 86.0;
const PLAYER_R: f32 = 116.0;

pub type Face = (TexId, u32, u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicCmd {
    Play(PathBuf),
    Pause(bool),
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stage {
    Shelf,
    Open(f32),
    Insert(f32),
    Reveal(f32),
    Player,
    Hide(f32),
    Eject(f32),
    Close(f32),
}

#[derive(Debug, Clone, Copy)]
pub struct PartFaces {
    pub case_frame: TexId,
    pub case_glare: TexId,
    pub case_shade: TexId,
    pub case_edge: TexId,
    pub case_shadow: TexId,
    pub open_case: TexId,
    pub disc_shadow: TexId,
    pub slot_back: TexId,
    pub slot_front: TexId,
    pub slot_back_lit: TexId,
    pub slot_front_lit: TexId,
    pub band: TexId,
    pub tab: Face,
}

#[derive(Debug, Clone, Copy)]
pub struct AlbumFaces {
    pub cover: TexId,
    pub disc: TexId,
    pub disc_spindle: TexId,
    pub page: TexId,
    pub tiny: TexId,
}

#[derive(Debug, Clone, Default)]
pub struct MusicFaces {
    pub parts: Option<PartFaces>,
    pub albums: Vec<AlbumFaces>,
    pub caption: Option<Face>,
    pub panel: Option<Face>,
    pub hints: Option<Face>,
    pub empty: Option<Face>,
}

/// What the frontend has to paint for the Music screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicWants {
    pub w: u32,
    pub h: u32,
    /// (name, cover, artist, track titles) per album, for the case, disc and booklet.
    pub albums: Vec<(String, Option<PathBuf>, Option<String>, Vec<String>)>,
    pub caption: Option<(String, Option<String>)>,
    pub panel: Option<PanelView>,
    pub paused: bool,
}

/// A small summary for tests and the HUD.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicState {
    pub albums: usize,
    pub album: usize,
    pub name: String,
    pub disc: bool,
    pub stage_shelf: bool,
    pub highlight: usize,
    pub playing: Option<usize>,
    pub paused: bool,
}

#[derive(Debug, Default)]
pub struct MusicUi {
    pub albums: Vec<Album>,
    pub artists: Vec<Option<String>>,
    pub album: usize,
    pub pos: f32,
    pub stage: Option<Stage>,
    pub disc: Option<Disc>,
    pub durations: Vec<Option<u64>>,
    pub cmds: Vec<MusicCmd>,
    pub elapsed_ms: u64,
    pub total_ms: Option<u64>,
    pub spin: f32,
    pub faces: MusicFaces,
}

#[derive(Debug, Clone)]
pub struct Disc {
    pub highlight: usize,
    pub playing: Option<usize>,
    pub moved_at: Option<Millis>,
    pub paused: bool,
}

impl MusicUi {
    fn stage(&self) -> Stage {
        self.stage.unwrap_or(Stage::Shelf)
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl App {
    pub(super) fn open_music(&mut self) {
        let albums = self.root().map(music::scan).unwrap_or_default();
        let artists = albums.iter().map(music::artist_of).collect();
        let keep = self.music.take();
        let album = keep
            .as_ref()
            .and_then(|m| m.albums.get(m.album))
            .and_then(|a| albums.iter().position(|b| b.name == a.name))
            .unwrap_or(0);
        self.music = Some(MusicUi {
            albums,
            artists,
            album,
            pos: album as f32,
            faces: keep.map(|m| m.faces).unwrap_or_default(),
            ..Default::default()
        });
        self.phase = Phase::Music;
    }

    pub(super) fn music_input(&mut self, action: Action) {
        let now = self.now();
        let Some(m) = self.music.as_mut() else {
            self.phase = Phase::Shelf;
            return;
        };
        let leave = matches!(
            action,
            Action::GbaDown(Btn::B | Btn::Start) | Action::QuickMenu
        );
        match m.stage() {
            Stage::Shelf => match action {
                Action::GbaDown(Btn::Left | Btn::Up) if m.album > 0 => m.album -= 1,
                Action::GbaDown(Btn::Right | Btn::Down) if m.album + 1 < m.albums.len() => {
                    m.album += 1
                }
                Action::GbaDown(Btn::A) => {
                    if let Some(a) = m.albums.get(m.album).filter(|a| !a.tracks.is_empty()) {
                        m.durations = a
                            .tracks
                            .iter()
                            .map(|t| music::duration_of(&t.path))
                            .collect();
                        m.disc = Some(Disc {
                            highlight: 0,
                            playing: None,
                            moved_at: None,
                            paused: false,
                        });
                        m.elapsed_ms = 0;
                        m.total_ms = None;
                        m.pos = m.album as f32;
                        m.stage = Some(Stage::Open(0.0));
                    }
                }
                Action::GbaDown(Btn::B) => {
                    self.phase = Phase::QuickMenu {
                        row: QuickRow::Music,
                    }
                }
                Action::QuickMenu => self.phase = Phase::Shelf,
                _ => {}
            },
            // Josh (Nov 21): Up is back, Down is next, B pauses, Start ejects. A pauses too, and
            // MENU ejects as well so it stays the way out.
            Stage::Reveal(_) | Stage::Player => {
                let n = m.albums.get(m.album).map_or(0, |a| a.tracks.len());
                let Some(d) = m.disc.as_mut() else { return };
                match action {
                    Action::GbaDown(btn @ (Btn::Up | Btn::Down)) if n > 0 => {
                        let from = d.highlight;
                        d.highlight = match btn {
                            Btn::Up => from.saturating_sub(1),
                            _ => (from + 1).min(n - 1),
                        };
                        // a quick press or two skips straight there; it starts once you stop
                        d.moved_at = Some(now.saturating_sub(CHOOSE_MS - SKIP_MS));
                        if d.highlight == from && d.playing == Some(from) && btn == Btn::Up {
                            // Back on the first track starts it again
                            d.playing = None;
                        }
                    }
                    Action::GbaDown(Btn::A | Btn::B) if d.playing.is_some() => {
                        d.paused = !d.paused;
                        m.cmds.push(MusicCmd::Pause(d.paused));
                    }
                    Action::GbaDown(Btn::Start) | Action::QuickMenu => {
                        d.moved_at = None;
                        m.cmds.push(MusicCmd::Stop);
                        m.stage = Some(match m.stage() {
                            Stage::Reveal(t) => Stage::Hide(HIDE_S * (1.0 - t / REVEAL_S)),
                            _ => Stage::Hide(0.0),
                        });
                    }
                    _ => {}
                }
            }
            Stage::Open(t) if leave => m.stage = Some(Stage::Close(CLOSE_S * (1.0 - t / OPEN_S))),
            Stage::Insert(t) if leave => {
                let seat = (t / SEATED_AT).clamp(0.0, 1.0);
                if let Some(d) = m.disc.as_mut() {
                    d.moved_at = None;
                }
                m.cmds.push(MusicCmd::Stop);
                m.stage = Some(Stage::Eject(EJECT_S * (1.0 - seat)));
                self.sfx = Some(Sfx::Eject);
            }
            _ => {}
        }
    }

    /// Every frame: the animation clock, the 1.8 s autoplay timer, the disc spin.
    pub(super) fn tick_music(&mut self, dt: f32) {
        let now = self.now();
        let in_music = matches!(self.phase, Phase::Music);
        let Some(m) = self.music.as_mut() else { return };
        if !in_music {
            if m.disc.take().is_some() {
                m.cmds.push(MusicCmd::Stop);
            }
            m.stage = None;
            return;
        }
        let target = m.album as f32;
        m.pos += (target - m.pos) * (dt * 14.0).min(1.0);
        if (target - m.pos).abs() < 0.001 {
            m.pos = target;
        }
        let mut sfx = None;
        m.stage = Some(match m.stage() {
            Stage::Shelf => Stage::Shelf,
            Stage::Open(t) if t + dt >= OPEN_S => Stage::Insert(0.0),
            Stage::Open(t) => Stage::Open(t + dt),
            Stage::Insert(t) => {
                let next = t + dt;
                let click = SEATED_AT - Sfx::Insert.lead();
                if t < click && next >= click {
                    sfx = Some(Sfx::Insert);
                }
                if t < SEATED_AT && next >= SEATED_AT {
                    if let Some(d) = m.disc.as_mut() {
                        d.moved_at = Some(now);
                    }
                }
                if next >= INSERT_S {
                    Stage::Reveal(0.0)
                } else {
                    Stage::Insert(next)
                }
            }
            Stage::Reveal(t) if t + dt >= REVEAL_S => Stage::Player,
            Stage::Reveal(t) => Stage::Reveal(t + dt),
            Stage::Player => Stage::Player,
            Stage::Hide(t) if t + dt >= HIDE_S => {
                sfx = Some(Sfx::Eject);
                Stage::Eject(0.0)
            }
            Stage::Hide(t) => Stage::Hide(t + dt),
            Stage::Eject(t) if t + dt >= EJECT_S + EJECT_HOLD_S => Stage::Close(0.0),
            Stage::Eject(t) => Stage::Eject(t + dt),
            Stage::Close(t) if t + dt >= CLOSE_S => {
                m.disc = None;
                Stage::Shelf
            }
            Stage::Close(t) => Stage::Close(t + dt),
        });
        if sfx.is_some() {
            self.sfx = sfx;
        }
        let Some(m) = self.music.as_mut() else { return };
        // Josh: the disc spins as soon as the player shows, before the music starts; a pause stops it.
        let shown = matches!(m.stage(), Stage::Reveal(_) | Stage::Player | Stage::Hide(_));
        let spinning = shown && m.disc.as_ref().is_some_and(|d| !d.paused);
        if spinning {
            m.spin = (m.spin + dt * 2.0 * PI * SPIN_HZ) % (2.0 * PI);
        }
        let Some(d) = m.disc.as_mut() else { return };
        let Some(at) = d.moved_at else { return };
        if now.saturating_sub(at) < CHOOSE_MS {
            return;
        }
        d.moved_at = None;
        if d.playing == Some(d.highlight) {
            return;
        }
        if let Some(track) = m
            .albums
            .get(m.album)
            .and_then(|a| a.tracks.get(d.highlight))
        {
            d.playing = Some(d.highlight);
            d.paused = false;
            m.elapsed_ms = 0;
            m.total_ms = m
                .durations
                .get(d.highlight)
                .copied()
                .flatten()
                .map(|s| s * 1000);
            m.cmds.push(MusicCmd::Play(track.path.clone()));
        }
    }

    pub fn take_music_cmds(&mut self) -> Vec<MusicCmd> {
        self.music
            .as_mut()
            .map(|m| std::mem::take(&mut m.cmds))
            .unwrap_or_default()
    }

    /// The Session reports how far the track has got.
    pub fn set_music_progress(&mut self, elapsed_ms: u64, total_ms: Option<u64>) {
        if let Some(m) = self.music.as_mut() {
            m.elapsed_ms = elapsed_ms;
            m.total_ms = total_ms.or(m.total_ms);
        }
    }

    /// The track played out: on to the next one, or stop after the last.
    pub fn music_track_ended(&mut self) {
        let Some(m) = self.music.as_mut() else { return };
        let n = m.albums.get(m.album).map_or(0, |a| a.tracks.len());
        let Some(d) = m.disc.as_mut() else { return };
        let Some(p) = d.playing else { return };
        if p + 1 < n {
            d.playing = Some(p + 1);
            d.highlight = p + 1;
            d.moved_at = None;
            d.paused = false;
            m.elapsed_ms = 0;
            m.total_ms = m.durations.get(p + 1).copied().flatten().map(|s| s * 1000);
            if let Some(t) = m.albums.get(m.album).and_then(|a| a.tracks.get(p + 1)) {
                m.cmds.push(MusicCmd::Play(t.path.clone()));
            }
        } else {
            d.playing = None;
            m.elapsed_ms = 1;
        }
    }

    pub fn music_playing(&self) -> bool {
        let Some(m) = self
            .music
            .as_ref()
            .filter(|_| matches!(self.phase, Phase::Music))
        else {
            return false;
        };
        let moving = !matches!(m.stage(), Stage::Shelf | Stage::Player);
        moving
            || m.disc
                .as_ref()
                .is_some_and(|d| d.playing.is_some() && !d.paused)
    }

    pub fn music_state(&self) -> Option<MusicState> {
        if !matches!(self.phase, Phase::Music) {
            return None;
        }
        let m = self.music.as_ref()?;
        Some(MusicState {
            albums: m.albums.len(),
            album: m.album,
            name: m
                .albums
                .get(m.album)
                .map(|a| a.name.clone())
                .unwrap_or_default(),
            disc: m.disc.is_some(),
            stage_shelf: m.stage() == Stage::Shelf,
            highlight: m.disc.as_ref().map_or(0, |d| d.highlight),
            playing: m.disc.as_ref().and_then(|d| d.playing),
            paused: m.disc.as_ref().is_some_and(|d| d.paused),
        })
    }

    /// The disc's turn in radians (for tests).
    pub fn music_spin(&self) -> f32 {
        self.music.as_ref().map_or(0.0, |m| m.spin)
    }

    pub fn music_stage(&self) -> Option<Stage> {
        self.music
            .as_ref()
            .filter(|_| matches!(self.phase, Phase::Music))
            .map(|m| m.stage())
    }

    pub fn music_wants(&self) -> Option<MusicWants> {
        if !matches!(self.phase, Phase::Music) {
            return None;
        }
        let m = self.music.as_ref()?;
        let canvas = self.canvas();
        let album = m.albums.get(m.album);
        let shows_player = matches!(m.stage(), Stage::Reveal(_) | Stage::Player | Stage::Hide(_));
        Some(MusicWants {
            w: canvas.w as u32,
            h: canvas.h as u32,
            albums: m
                .albums
                .iter()
                .zip(&m.artists)
                .map(|(a, artist)| {
                    (
                        a.name.clone(),
                        a.cover.clone(),
                        artist.clone(),
                        a.tracks.iter().map(|t| t.title.clone()).collect(),
                    )
                })
                .collect(),
            caption: album.map(|a| (a.name.clone(), m.artists.get(m.album).cloned().flatten())),
            panel: match (shows_player, album, &m.disc) {
                (true, Some(a), Some(d)) => Some(PanelView {
                    title: a.name.clone(),
                    artist: m.artists.get(m.album).cloned().flatten(),
                    tracks: a.tracks.iter().map(|t| t.title.clone()).collect(),
                    durations: m.durations.clone(),
                    highlight: d.highlight,
                    playing: d.playing,
                    paused: d.paused,
                    elapsed_s: m.elapsed_ms / 1000,
                    total_s: m.total_ms.map(|t| t / 1000),
                }),
                _ => None,
            },
            paused: m.disc.as_ref().is_some_and(|d| d.paused),
        })
    }

    pub fn set_music_faces(&mut self, faces: MusicFaces) {
        if let Some(m) = self.music.as_mut() {
            m.faces = faces;
        }
    }

    pub fn music_faces(&self) -> Option<&MusicFaces> {
        self.music.as_ref().map(|m| &m.faces)
    }

    /// The mockups' wooden ground (slot's default background), whatever the game shelf uses.
    fn draw_music_ground(&self, out: &mut Vec<Draw>) {
        let [ground, _, _] = self.grounds();
        slot_ui::draw_ground(self.canvas(), ground, out);
    }

    pub(super) fn draw_music(&self, out: &mut Vec<Draw>) {
        let Some(m) = self.music.as_ref() else { return };
        let canvas = self.canvas();
        let Some(p) = m.faces.parts else {
            out.push(Draw::Rect {
                x: 0.0,
                y: 0.0,
                w: canvas.w,
                h: canvas.h,
                colour: [0.0, 0.0, 0.0, 1.0],
            });
            return;
        };
        let scene = Scene {
            canvas,
            p: &p,
            m,
            band: band_y(canvas),
        };
        let footer = |out: &mut Vec<Draw>| {
            draw_footer(
                canvas,
                self.gauge(),
                self.bolt,
                self.shelf_clock,
                footer_ink(self.light()),
                out,
            );
        };
        match m.stage() {
            Stage::Shelf => {
                self.draw_music_ground(out);
                scene.shelf(out);
                footer(out);
            }
            Stage::Open(t) | Stage::Close(t) => {
                let u = match m.stage() {
                    Stage::Open(_) => ease((t / OPEN_S).clamp(0.0, 1.0)),
                    _ => 1.0 - ease((t / CLOSE_S).clamp(0.0, 1.0)),
                };
                self.draw_music_ground(out);
                scene.opening(u, true, out);
                scene.slot(false, None, out);
                footer(out);
            }
            Stage::Insert(t) => {
                self.draw_music_ground(out);
                scene.opening(1.0, false, out);
                scene.slot(t >= SEATED_AT, Some((t / SEATED_AT).clamp(0.0, 1.0)), out);
                footer(out);
            }
            Stage::Eject(t) => {
                self.draw_music_ground(out);
                scene.opening(1.0, false, out);
                let seat = 1.0 - (t / EJECT_S).clamp(0.0, 1.0);
                scene.slot(seat >= 1.0, Some(seat), out);
                footer(out);
            }
            Stage::Reveal(t) | Stage::Hide(t) => {
                let a = match m.stage() {
                    Stage::Reveal(_) => ease((t / REVEAL_S).clamp(0.0, 1.0)),
                    _ => 1.0 - ease((t / HIDE_S).clamp(0.0, 1.0)),
                };
                self.draw_music_ground(out);
                scene.opening(1.0, false, out);
                scene.slot(true, Some(1.0), out);
                footer(out);
                scene.player(a, out);
            }
            Stage::Player => scene.player(1.0, out),
        }
    }
}

struct Scene<'a> {
    canvas: Canvas,
    p: &'a PartFaces,
    m: &'a MusicUi,
    band: f32,
}

type Pt = [f32; 2];

fn at(q: &[Pt; 4], u: f32, v: f32) -> Pt {
    let top = [lerp(q[0][0], q[1][0], u), lerp(q[0][1], q[1][1], u)];
    let bot = [lerp(q[3][0], q[2][0], u), lerp(q[3][1], q[2][1], u)];
    [lerp(top[0], bot[0], v), lerp(top[1], bot[1], v)]
}

fn sub(q: &[Pt; 4], r: [f32; 4]) -> [Pt; 4] {
    [
        at(q, r[0], r[1]),
        at(q, r[2], r[1]),
        at(q, r[2], r[3]),
        at(q, r[0], r[3]),
    ]
}

fn quad(out: &mut Vec<Draw>, corners: [Pt; 4], tex: TexId, uv: [f32; 4], alpha: f32) {
    out.push(Draw::Quad {
        corners,
        tex,
        uv,
        alpha,
    });
}

const WHOLE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

impl Scene<'_> {
    fn foot(&self) -> f32 {
        self.band - 77.0
    }

    fn album_faces(&self, i: usize) -> Option<&AlbumFaces> {
        self.m.faces.albums.get(i)
    }

    /// A closed case with its top-left at (x, y), `s` times full size.
    fn case(&self, i: usize, x: f32, y: f32, s: f32, alpha: f32, out: &mut Vec<Draw>) {
        let (w, h) = (art::CASE_W as f32 * s, art::CASE_H as f32 * s);
        let pad = art::CASE_SHADOW_PAD * s;
        out.push(Draw::Tex {
            x: x - pad,
            y: y - pad + 8.0 * s,
            w: w + 2.0 * pad,
            h: h + 4.0 * s + 2.0 * pad,
            tex: self.p.case_shadow,
            alpha,
        });
        out.push(Draw::Tex {
            x,
            y: y + h - 4.0 * s,
            w,
            h: art::CASE_EDGE_H as f32 * s,
            tex: self.p.case_edge,
            alpha,
        });
        let q = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        self.case_front(i, q, alpha, out);
    }

    fn case_front(&self, i: usize, q: [Pt; 4], alpha: f32, out: &mut Vec<Draw>) {
        let [wx, wy, ww, wh] = art::CASE_WINDOW.map(|v| v as f32);
        let (cw, ch) = (art::CASE_W as f32, art::CASE_H as f32);
        let win = sub(&q, [wx / cw, wy / ch, (wx + ww) / cw, (wy + wh) / ch]);
        if let Some(f) = self.album_faces(i) {
            quad(out, win, f.cover, WHOLE, alpha);
        } else {
            out.push(Draw::Rect {
                x: win[0][0],
                y: win[0][1],
                w: win[1][0] - win[0][0],
                h: win[3][1] - win[0][1],
                colour: [1.0, 1.0, 1.0, alpha],
            });
        }
        quad(out, win, self.p.case_shade, WHOLE, alpha);
        quad(out, q, self.p.case_frame, WHOLE, alpha);
        quad(out, q, self.p.case_glare, WHOLE, alpha);
    }

    /// Where album `i` stands on the shelf when the shelf is at `pos`: (centre x, scale).
    fn standing(&self, i: usize, pos: f32) -> (f32, f32) {
        let d = i as f32 - pos;
        let a = d.abs();
        let s = lerp(1.0, SIDE, a.min(1.0));
        let off = a.min(1.0) * SPACING + (a - 1.0).max(0.0) * FAR_SPACING;
        (self.canvas.w / 2.0 + off * d.signum(), s)
    }

    fn shelf(&self, out: &mut Vec<Draw>) {
        let m = self.m;
        let c = self.canvas;
        let (tab, tw, th) = self.p.tab;
        out.push(Draw::Tex {
            x: c.centred(tw as f32).round(),
            y: 18.0,
            w: tw as f32,
            h: th as f32,
            tex: tab,
            alpha: 1.0,
        });
        if m.albums.is_empty() {
            if let Some((tex, w, h)) = m.faces.empty {
                out.push(Draw::Tex {
                    x: c.centred(w as f32),
                    y: (self.band - h as f32) / 2.0,
                    w: w as f32,
                    h: h as f32,
                    tex,
                    alpha: 1.0,
                });
            }
        }
        let mut order: Vec<usize> = (0..m.albums.len()).collect();
        order.sort_by(|a, b| {
            let da = (*a as f32 - m.pos).abs();
            let db = (*b as f32 - m.pos).abs();
            db.partial_cmp(&da).unwrap_or(std::cmp::Ordering::Equal)
        });
        for i in order {
            let (cx, s) = self.standing(i, m.pos);
            let w = art::CASE_W as f32 * s;
            if cx + w / 2.0 < -40.0 || cx - w / 2.0 > c.w + 40.0 {
                continue;
            }
            let h = art::CASE_H as f32 * s;
            self.case(i, cx - w / 2.0, self.foot() - h - 4.0, s, 1.0, out);
        }
        if let Some((tex, w, h)) = m.faces.caption {
            let near = 1.0 - ((m.album as f32 - m.pos).abs() * 3.0).min(1.0);
            out.push(Draw::Tex {
                x: c.centred(w as f32),
                y: self.foot() + 4.0,
                w: w as f32,
                h: h as f32,
                tex,
                alpha: near,
            });
        }
        draw_slot_back(c, Some((self.p.slot_back, self.p.slot_front)), 1.0, out);
        draw_slot_front(c, Some((self.p.slot_back, self.p.slot_front)), 1.0, out);
    }

    fn open_top(&self) -> f32 {
        self.band - 302.0
    }

    /// The selected case opening (u 0 = closed on the shelf, 1 = flat open above the slot),
    /// with its neighbours sliding off to the edges.
    fn opening(&self, u: f32, disc_in_tray: bool, out: &mut Vec<Draw>) {
        let m = self.m;
        let c = self.canvas;
        let sel = m.album;
        for i in (0..m.albums.len()).filter(|i| *i != sel) {
            let (cx, s) = self.standing(i, sel as f32);
            let w = art::CASE_W as f32 * s;
            let d = i as f32 - sel as f32;
            let edge = if d < 0.0 {
                34.0 - w / 2.0
            } else {
                c.w - 34.0 + w / 2.0
            };
            let far = (d.abs() - 1.0).max(0.0) * FAR_SPACING * d.signum();
            let x = lerp(cx, edge + far, u);
            if x + w / 2.0 < -40.0 || x - w / 2.0 > c.w + 40.0 {
                continue;
            }
            let h = art::CASE_H as f32 * s;
            self.case(i, x - w / 2.0, self.foot() - h - 4.0 + 4.0 * u, s, 1.0, out);
        }
        let (cw, ch) = (art::CASE_W as f32, art::CASE_H as f32);
        let s = lerp(1.0, OPEN_SCALE, u);
        let x0 = c.w / 2.0 - cw / 2.0;
        let x1 = c.w / 2.0 - (art::OPEN_TRAY_CX - art::OPEN_TRAY_X) * OPEN_SCALE;
        let x = lerp(x0, x1, u);
        let y = lerp(self.foot() - ch - 4.0, self.open_top(), u);
        let (w, h) = (cw * s, ch * s);
        let ow = art::OPEN_W as f32;
        let tray_uv = [art::OPEN_TRAY_X / ow, 0.0, cw / ow, 1.0];
        let theta = PI * u;
        let reach = w * theta.cos();
        let lid_left = x + reach.min(0.0);
        // shadow under whatever is showing
        let pad = art::CASE_SHADOW_PAD * s;
        let sx = lid_left.min(x);
        let sw = (x + w).max(x + reach) - sx;
        out.push(Draw::Tex {
            x: sx - pad,
            y: y - pad + 8.0 * s,
            w: sw + 2.0 * pad,
            h: h + 2.0 * pad,
            tex: self.p.case_shadow,
            alpha: 1.0,
        });
        out.push(Draw::Part {
            x,
            y,
            w,
            h,
            tex: self.p.open_case,
            alpha: 1.0,
            uv: tray_uv,
        });
        if let (true, Some(f)) = (disc_in_tray, self.album_faces(m.album)) {
            let r = DISC_R * s / OPEN_SCALE;
            let (dcx, dcy) = (x + (art::OPEN_TRAY_CX - art::OPEN_TRAY_X) * s, y + h / 2.0);
            out.push(Draw::Turned {
                x: dcx - r,
                y: dcy - r,
                w: 2.0 * r,
                h: 2.0 * r,
                tex: f.disc,
                alpha: 1.0,
                turn: self.m.spin,
            });
        }
        let grow = h * 0.12 * theta.sin();
        let cy = y + h / 2.0;
        let free = [
            [x + reach, cy - h / 2.0 - grow / 2.0],
            [x + reach, cy + h / 2.0 + grow / 2.0],
        ];
        if reach >= 0.0 {
            let q = [[x, y], free[0], free[1], [x, y + h]];
            if u == 0.0 {
                out.push(Draw::Tex {
                    x,
                    y: y + h - 4.0 * s,
                    w,
                    h: art::CASE_EDGE_H as f32 * s,
                    tex: self.p.case_edge,
                    alpha: 1.0,
                });
            }
            self.case_front(m.album, q, 1.0, out);
        } else {
            let hinge = (cw - art::OPEN_TRAY_X) * s;
            let q = [free[0], [x + hinge, y], [x + hinge, y + h], free[1]];
            let [px, py, pw, ph] = art::OPEN_PAGE.map(|v| v as f32);
            let page = sub(&q, [px / cw, py / ch, (px + pw) / cw, (py + ph) / ch]);
            if let Some(f) = self.album_faces(m.album) {
                quad(out, page, f.page, WHOLE, 1.0);
            }
            quad(out, q, self.p.open_case, [0.0, 0.0, cw / ow, 1.0], 1.0);
        }
    }

    /// The footer band's disc slot, with the disc on its way in or out (`seat` 0 = lying in
    /// the open tray, 1 = home in the slot), drawn between the slot's back and front like a cart.
    fn slot(&self, lit: bool, seat: Option<f32>, out: &mut Vec<Draw>) {
        let c = self.canvas;
        let faces = match lit {
            true => (self.p.slot_back_lit, self.p.slot_front_lit),
            false => (self.p.slot_back, self.p.slot_front),
        };
        draw_slot_back(c, Some(faces), 1.0, out);
        if let (Some(seat), Some(f)) = (seat, self.album_faces(self.m.album)) {
            let (cx, cy) = self.disc_centre(seat);
            let r = DISC_R;
            out.push(Draw::Turned {
                x: cx - r,
                y: cy - r,
                w: 2.0 * r,
                h: 2.0 * r,
                tex: f.disc,
                alpha: 1.0,
                turn: self.m.spin + seat * 1.4,
            });
        }
        draw_slot_front(c, Some(faces), 1.0, out);
    }

    fn disc_centre(&self, seat: f32) -> (f32, f32) {
        let cy0 = self.open_top() + art::CASE_H as f32 * OPEN_SCALE / 2.0;
        let cy1 = self.band + 6.0 + DISC_R;
        let (b0, b1) = (cy0 + DISC_R, cy1 + DISC_R);
        let catch = ((self.band - b0) / (b1 - b0)).clamp(0.05, 0.95);
        (self.canvas.w / 2.0, cy0 + (cy1 - cy0) * travel(seat, catch))
    }

    fn player(&self, a: f32, out: &mut Vec<Draw>) {
        let c = self.canvas;
        let band = self.band;
        out.push(Draw::Rect {
            x: 0.0,
            y: 0.0,
            w: c.w,
            h: c.h,
            colour: [0.04, 0.035, 0.05, a],
        });
        let faces = self.album_faces(self.m.album);
        if let Some(f) = faces {
            out.push(Draw::Tex {
                x: -60.0,
                y: -60.0,
                w: c.w + 120.0,
                h: band + 120.0,
                tex: f.tiny,
                alpha: 0.16 * a,
            });
        }
        let (dx, dy, r) = (c.w * 0.2375, band - 216.0, PLAYER_R);
        let pad = art::DISC_SHADOW_PAD;
        out.push(Draw::Tex {
            x: dx - r - pad,
            y: dy - r - pad + 8.0,
            w: 2.0 * (r + pad),
            h: 2.0 * (r + pad),
            tex: self.p.disc_shadow,
            alpha: a,
        });
        if let Some(f) = faces {
            out.push(Draw::Turned {
                x: dx - r,
                y: dy - r,
                w: 2.0 * r,
                h: 2.0 * r,
                tex: f.disc_spindle,
                alpha: a,
                turn: self.m.spin,
            });
        }
        if let Some((tex, w, h)) = self.m.faces.panel {
            out.push(Draw::Tex {
                x: art::PANEL_X,
                y: 0.0,
                w: w as f32,
                h: h as f32,
                tex,
                alpha: a,
            });
        }
        // Josh: the player's bottom row is just the bar with the hints, no slot in the middle.
        draw_slot_back(c, Some((self.p.band, self.p.band)), a, out);
        if let Some((tex, w, h)) = self.m.faces.hints {
            out.push(Draw::Tex {
                x: 0.0,
                y: band + (58.0 - h as f32) / 2.0,
                w: w as f32,
                h: h as f32,
                tex,
                alpha: a,
            });
        }
    }
}
