use slot::music::{numbered, scan, split_name};
use std::fs;
use std::path::Path;

fn put(root: &Path, rel: &str, data: &[u8]) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, data).unwrap();
}

#[test]
fn file_names_give_number_and_title() {
    assert_eq!(
        split_name("07 Spanish Cabage.mp3"),
        (Some(7), "Spanish Cabage".into())
    );
    assert_eq!(split_name("1 - Intro.mp3"), (Some(1), "Intro".into()));
    assert_eq!(
        split_name("04 Mr. Frosty.mp3"),
        (Some(4), "Mr. Frosty".into())
    );
    assert_eq!(
        split_name("2026-06-10 Improv #1.mp3"),
        (None, "2026-06-10 Improv #1".into())
    );
    assert_eq!(
        split_name("01 2026-06-10 Improv #1.mp3"),
        (Some(1), "2026-06-10 Improv #1".into())
    );
    assert_eq!(split_name("710.mp3"), (None, "710".into()));
    assert_eq!(numbered(3, "Happy: Thing.", "mp3"), "03 Happy- Thing.mp3");
}

#[test]
fn scan_lists_albums_tracks_in_order_and_covers() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "Music/Demos/02 Back Together.mp3", b"x");
    put(d.path(), "Music/Demos/01 710.mp3", b"x");
    put(d.path(), "Music/Demos/10 Late.mp3", b"x");
    put(d.path(), "Music/Demos/notes.txt", b"x");
    put(d.path(), "Music/Demos/Cover.PNG", b"x");
    put(d.path(), "Music/2026 (Jammed)/01 a.MP3", b"x");
    fs::create_dir_all(d.path().join("Music/Empty")).unwrap();
    let albums = scan(d.path());
    let names: Vec<&str> = albums.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["2026 (Jammed)", "Demos", "Empty"]);
    let titles: Vec<&str> = albums[1].tracks.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(titles, ["710", "Back Together", "Late"]);
    assert!(albums[1].cover.as_ref().unwrap().ends_with("Cover.PNG"));
    assert!(albums[2].tracks.is_empty() && albums[2].cover.is_none());
}

#[test]
fn draws_the_album_pictures() {
    use slot::music_art::{self as art, decode_png, parts, PanelView};
    let white = art::cover_square(None, "Demos", 200);
    assert_eq!((white.w, white.h), (200, 200));
    assert_eq!(
        &white.px[..4],
        &[255, 255, 255, 255],
        "plain cover is white"
    );
    assert!(
        white.px.chunks(4).any(|p| p[0] < 60),
        "with the title in black"
    );
    let disc = art::disc(&decode_png(parts::DISC_BASE), "Austin Beckwith Live");
    assert_eq!(disc.w, art::DISC_PX);
    let c = (disc.w / 2) as usize;
    let at = |x: usize, y: usize| &disc.px[(y * disc.w as usize + x) * 4..][..4];
    assert_eq!(at(c, c)[3], 0, "the centre hole is see-through");
    assert_eq!(at(0, 0)[3], 0, "outside the disc is see-through");
    assert!(
        at(c + 70, c)[..3].iter().all(|v| *v > 200),
        "the label ring carries the white cover"
    );
    let page = art::booklet(
        &white,
        "Demos",
        Some("Nathan Band"),
        &["710".into(), "Back Together".into()],
    );
    assert_eq!((page.w, page.h), (200, 200));
    let panel = art::panel(
        &PanelView {
            title: "Demos".into(),
            artist: Some("Nathan Band".into()),
            tracks: vec!["710".into(), "Back Together".into(), "Happy Thing".into()],
            durations: vec![Some(201), Some(185), None],
            highlight: 2,
            playing: Some(1),
            paused: false,
            elapsed_s: 61,
            total_s: Some(185),
        },
        356,
        422,
    );
    assert_eq!((panel.w, panel.h), (356, 422));
    assert!(
        panel.px.chunks(4).any(|p| p[..3] == [0xff, 0x7a, 0xaa]),
        "the playing row is in the accent colour"
    );
    for bytes in [
        parts::CASE_FRAME,
        parts::OPEN_CASE,
        parts::SLOT_BACK,
        parts::MUSIC_TAB,
    ] {
        assert!(decode_png(bytes).w > 1);
    }
}

#[test]
fn plays_an_mp3_into_the_ring_at_48k() {
    use slot::audio::Ring;
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    let ring = Arc::new(Ring::new(48_000 / 8));
    ring.reopen(48_000);
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone-1s.mp3");
    let player = slot::music::Playing::start(path, ring.clone(), 100);
    let mut heard = 0usize;
    let mut loud = 0i16;
    let mut buf = vec![0i16; 1024];
    let start = Instant::now();
    while !player.finished() && start.elapsed() < Duration::from_secs(10) {
        ring.fill(&mut buf);
        heard += buf.len() / 2;
        loud = loud.max(buf.iter().map(|s| s.saturating_abs()).max().unwrap_or(0));
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(player.finished() && !player.failed());
    assert!(loud > 3000, "tone too quiet: {loud}");
    assert!(heard >= 40_000, "only {heard} frames came out");
    assert!(player.position_ms() >= 900, "{}", player.position_ms());
}

#[test]
fn loads_png_and_jpeg_covers() {
    let d = tempfile::tempdir().unwrap();
    let png_path = d.path().join("cover.png");
    {
        let f = fs::File::create(&png_path).unwrap();
        let mut e = png::Encoder::new(f, 4, 2);
        e.set_color(png::ColorType::Rgba);
        e.write_header()
            .unwrap()
            .write_image_data(&[255u8; 4 * 2 * 4])
            .unwrap();
    }
    let c = slot::music::load_cover(&png_path).unwrap();
    assert_eq!((c.w, c.h, c.rgb.len()), (4, 2, 24));
    let jpg = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/solid_scan.jpg");
    let c = slot::music::load_cover(&jpg).unwrap();
    assert_eq!(c.rgb.len(), (c.w * c.h * 3) as usize);
    assert!(slot::music::load_cover(&d.path().join("missing.png")).is_none());
}

#[test]
fn disc_closeups() {
    use slot::music_art::{self as art, decode_png, parts};
    let base = decode_png(parts::DISC_BASE_SPINDLE);
    for title in ["Demos", "2026 (Jammed)", "Austin Beckwith Live"] {
        let d = art::disc(&base, title);
        assert_eq!(d.w, art::DISC_PX);
        if let Ok(dir) = std::env::var("MUSIC_PNG_DIR") {
            let f = fs::File::create(Path::new(&dir).join(format!("disc-{title}.png"))).unwrap();
            let mut e = png::Encoder::new(f, d.w, d.h);
            e.set_color(png::ColorType::Rgba);
            e.write_header().unwrap().write_image_data(&d.px).unwrap();
        }
    }
}
