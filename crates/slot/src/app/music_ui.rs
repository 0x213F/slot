//! Josh's build: the Music screen. MENU > Music opens the album list; A puts the "disc" in and
//! track 1 starts after 1.4 s. Moving through the track list is choosing: the highlighted track
//! becomes now playing 1.4 s after the last move. A pauses, B or MENU ejects back to the albums.
//! The audio itself runs in the Session (it owns the audio ring), which takes `MusicCmd`s.

use std::path::PathBuf;

use slot_gfx::{Draw, TexId};
use slot_input::{Action, Btn, Millis};
use slot_ui::QuickRow;

use super::{App, Phase};
use crate::music::{self, Album, MusicView};

pub const CHOOSE_MS: Millis = 1400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicCmd {
    Play(PathBuf),
    Pause(bool),
    Stop,
}

#[derive(Debug, Default)]
pub struct MusicUi {
    pub albums: Vec<Album>,
    pub album: usize,
    pub disc: Option<Disc>,
    pub cmds: Vec<MusicCmd>,
    pub elapsed_ms: u64,
    pub total_ms: Option<u64>,
    pub face: Option<(TexId, u32, u32)>,
}

#[derive(Debug, Clone)]
pub struct Disc {
    pub highlight: usize,
    pub playing: Option<usize>,
    pub moved_at: Option<Millis>,
    pub paused: bool,
}

impl App {
    pub(super) fn open_music(&mut self) {
        let albums = self.root().map(music::scan).unwrap_or_default();
        let keep = self.music.take();
        let album = keep
            .as_ref()
            .and_then(|m| m.albums.get(m.album))
            .and_then(|a| albums.iter().position(|b| b.name == a.name))
            .unwrap_or(0);
        self.music = Some(MusicUi {
            albums,
            album,
            face: keep.and_then(|m| m.face),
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
        match (&mut m.disc, action) {
            (None, Action::GbaDown(Btn::Left | Btn::Up)) if !m.albums.is_empty() => {
                m.album = (m.album + m.albums.len() - 1) % m.albums.len();
            }
            (None, Action::GbaDown(Btn::Right | Btn::Down)) if !m.albums.is_empty() => {
                m.album = (m.album + 1) % m.albums.len();
            }
            (None, Action::GbaDown(Btn::A)) => {
                if m.albums.get(m.album).is_some_and(|a| !a.tracks.is_empty()) {
                    m.disc = Some(Disc {
                        highlight: 0,
                        playing: None,
                        moved_at: Some(now),
                        paused: false,
                    });
                    m.elapsed_ms = 0;
                    m.total_ms = None;
                }
            }
            (None, Action::GbaDown(Btn::B)) => {
                self.phase = Phase::QuickMenu {
                    row: QuickRow::Music,
                };
            }
            (None, Action::QuickMenu) => self.phase = Phase::Shelf,
            (Some(d), Action::GbaDown(btn @ (Btn::Up | Btn::Down))) => {
                let n = m.albums.get(m.album).map_or(0, |a| a.tracks.len());
                if n > 0 {
                    d.highlight = match btn {
                        Btn::Up => (d.highlight + n - 1) % n,
                        _ => (d.highlight + 1) % n,
                    };
                    d.moved_at = Some(now);
                }
            }
            (Some(d), Action::GbaDown(Btn::A)) if d.playing.is_some() => {
                d.paused = !d.paused;
                m.cmds.push(MusicCmd::Pause(d.paused));
            }
            (Some(_), Action::GbaDown(Btn::B) | Action::QuickMenu) => {
                m.disc = None;
                m.cmds.push(MusicCmd::Stop);
            }
            _ => {}
        }
    }

    /// Called every frame: starts the chosen track once the list has been still for 1.4 s.
    pub(super) fn tick_music(&mut self) {
        let now = self.now();
        let in_music = matches!(self.phase, Phase::Music);
        let Some(m) = self.music.as_mut() else { return };
        if !in_music {
            if m.disc.take().is_some() {
                m.cmds.push(MusicCmd::Stop);
            }
            return;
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
            m.total_ms = None;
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
            m.total_ms = None;
            if let Some(t) = m.albums.get(m.album).and_then(|a| a.tracks.get(p + 1)) {
                m.cmds.push(MusicCmd::Play(t.path.clone()));
            }
        } else {
            d.playing = None;
            m.elapsed_ms = 0;
        }
    }

    pub fn music_playing(&self) -> bool {
        matches!(self.phase, Phase::Music)
            && self
                .music
                .as_ref()
                .and_then(|m| m.disc.as_ref())
                .is_some_and(|d| d.playing.is_some() && !d.paused)
    }

    pub fn music_view(&self) -> Option<MusicView> {
        if !matches!(self.phase, Phase::Music) {
            return None;
        }
        let m = self.music.as_ref()?;
        let canvas = self.canvas();
        let album = m.albums.get(m.album);
        Some(MusicView {
            w: canvas.w as u32,
            h: canvas.h as u32,
            albums: m.albums.len(),
            album: m.album,
            name: album.map(|a| a.name.clone()).unwrap_or_default(),
            cover: album.and_then(|a| a.cover.clone()),
            tracks: album
                .map(|a| a.tracks.iter().map(|t| t.title.clone()).collect())
                .unwrap_or_default(),
            disc: m.disc.is_some(),
            highlight: m.disc.as_ref().map_or(0, |d| d.highlight),
            playing: m.disc.as_ref().and_then(|d| d.playing),
            paused: m.disc.as_ref().is_some_and(|d| d.paused),
            elapsed_s: m.elapsed_ms / 1000,
            total_s: m.total_ms.map(|t| t / 1000),
        })
    }

    pub fn set_music_face(&mut self, face: (TexId, u32, u32)) {
        if let Some(m) = self.music.as_mut() {
            m.face = Some(face);
        }
    }

    pub fn music_face(&self) -> Option<(TexId, u32, u32)> {
        self.music.as_ref().and_then(|m| m.face)
    }

    pub(super) fn draw_music(&self, out: &mut Vec<Draw>) {
        let canvas = self.canvas();
        out.push(Draw::Rect {
            x: 0.0,
            y: 0.0,
            w: canvas.w,
            h: canvas.h,
            colour: [0.106, 0.102, 0.094, 1.0],
        });
        if let Some((tex, _, _)) = self.music_face() {
            out.push(Draw::Tex {
                x: 0.0,
                y: 0.0,
                w: canvas.w,
                h: canvas.h,
                tex,
                alpha: 1.0,
            });
        }
    }
}
