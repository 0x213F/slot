#![cfg(target_os = "macos")]
//! Josh's build: the Music screen through the real frontend, headless. Set MUSIC_PNG_DIR to
//! keep the frames (and MUSIC_ALBUMS to a folder of albums to use instead of the test ones).

mod common;

use std::collections::VecDeque;
use std::path::Path;

use common::tmp_root_with_carts;
use slot::app::MusicStage;
use slot::frontend::Frontend;
use slot_gfx::{Compositor, HeadlessSurface, OUT_H, OUT_W};
use slot_input::{Btn, InputSource, Millis, RawEvent};
use slot_power::SimPlatform;
use slot_store::{write_slot_state, SlotState};

struct Script(VecDeque<Vec<RawEvent>>);

impl InputSource for Script {
    fn poll(&mut self, _now: Millis) -> Vec<RawEvent> {
        self.0.pop_front().unwrap_or_default()
    }
}

struct Rig {
    f: Frontend,
    c: Compositor,
    input: Script,
    now: Millis,
    _surface: HeadlessSurface,
}

impl Rig {
    fn step(&mut self, ms: u32) {
        let n = ms / 16;
        for _ in 0..n.max(1) {
            self.now += 16;
            self.f.advance_at(&mut self.input, self.now, 0.016);
        }
    }

    fn tap(&mut self, btn: Btn) {
        self.input.0.push_back(vec![RawEvent::Down(btn)]);
        self.step(16);
        self.input.0.push_back(vec![RawEvent::Up(btn)]);
        self.step(16);
    }

    fn shot(&mut self, name: &str) -> Vec<u8> {
        // twice: the first compose uploads the faces the second one draws
        self.f.compose(&mut self.c);
        self.f.compose(&mut self.c);
        let mut px = self.c.read_frame();
        px.chunks_mut(4).for_each(|p| p[3] = 255);
        if let Ok(dir) = std::env::var("MUSIC_PNG_DIR") {
            let w = self.f.app().canvas().w as u32;
            let h = self.f.app().canvas().h as u32;
            let file =
                std::fs::File::create(format!("{dir}/music-{name}.png")).expect("create png");
            let mut e = png::Encoder::new(std::io::BufWriter::new(file), OUT_W, OUT_H);
            e.set_color(png::ColorType::Rgba);
            e.write_header().unwrap().write_image_data(&px).unwrap();
            let _ = (w, h);
        }
        px
    }
}

fn albums(root: &Path) {
    if let Ok(src) = std::env::var("MUSIC_ALBUMS") {
        std::os::unix::fs::symlink(src, root.join("Music")).unwrap();
        return;
    }
    let tone = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone-1s.mp3");
    for (album, tracks) in [
        (
            "Demos",
            vec!["01 710.mp3", "02 Back Together.mp3", "03 Happy Thing.mp3"],
        ),
        ("Live", vec!["01 Sound Check.mp3", "02 The Jody Grind.mp3"]),
        ("2026 (Jammed)", vec!["01 2026-06-10 Improv #1.mp3"]),
    ] {
        let dir = root.join("Music").join(album);
        std::fs::create_dir_all(&dir).unwrap();
        for t in tracks {
            std::fs::copy(&tone, dir.join(t)).unwrap();
        }
    }
}

fn rig() -> Option<(tempfile::TempDir, Rig)> {
    let surface = HeadlessSurface::new().ok()?;
    let mut c = Compositor::new(&surface).ok()?;
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    write_slot_state(
        d.path(),
        &SlotState {
            clock_set: true,
            ..SlotState::default()
        },
    )
    .unwrap();
    albums(d.path());
    let mut f = Frontend::boot(Box::new(SimPlatform::at(d.path().to_path_buf())));
    f.upload_faces(&mut c);
    let mut r = Rig {
        f,
        c,
        input: Script(VecDeque::new()),
        now: 0,
        _surface: surface,
    };
    r.step(500);
    Some((d, r))
}

fn differs(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4)
        .zip(b.chunks(4))
        .filter(|(x, y)| x[..3] != y[..3])
        .count()
}

#[test]
fn the_jewel_cases_open_and_the_disc_slides_into_the_slot() {
    let Some((_d, mut r)) = rig() else { return };
    r.tap(Btn::Menu);
    r.step(200);
    r.tap(Btn::A);
    r.step(300);
    assert_eq!(r.f.app().music_stage(), Some(MusicStage::Shelf));
    let shelf = r.shot("1-shelf");
    r.tap(Btn::Right);
    r.step(48);
    r.shot("1b-scrolling");
    r.step(500);
    let next = r.shot("1c-next-album");
    assert!(
        differs(&shelf, &next) > 5_000,
        "moving along the shelf changes the picture"
    );
    r.tap(Btn::Left);
    r.step(600);
    r.tap(Btn::A);
    let mut frames = Vec::new();
    for (i, ms) in [96, 96, 96, 96, 96, 96, 96, 96, 96, 96]
        .into_iter()
        .enumerate()
    {
        r.step(ms);
        frames.push(r.shot(&format!("2-insert-{i:02}")));
    }
    assert!(
        frames.windows(2).all(|w| differs(&w[0], &w[1]) > 0),
        "every insert frame moves"
    );
    // the player fades in with the disc already turning, before track 1 starts at 1.8 s
    let mut spin = Vec::new();
    for i in 0..6 {
        r.step(160);
        spin.push(r.shot(&format!("2b-player-spinning-{i:02}")));
    }
    assert_eq!(r.f.app().music_stage(), Some(MusicStage::Player));
    assert_eq!(
        r.f.app().music_state().unwrap().playing,
        None,
        "still in the 1.8 s wait"
    );
    assert!(
        differs(&spin[4], &spin[5]) > 200,
        "the disc turns while it waits"
    );
    r.step(1600);
    r.tap(Btn::Down);
    r.step(300);
    let player = r.shot("3-player");
    assert!(differs(&shelf, &player) > 50_000);
    r.tap(Btn::Start);
    assert!(
        matches!(r.f.app().music_stage(), Some(MusicStage::Hide(_))),
        "Start ejects"
    );
    for i in 0..6 {
        r.step(160);
        r.shot(&format!("4-eject-{i:02}"));
    }
    r.step(1000);
    assert_eq!(r.f.app().music_stage(), Some(MusicStage::Shelf));
}
