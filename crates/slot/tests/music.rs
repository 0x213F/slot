use slot::music::{numbered, render, scan, split_name, MusicView};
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
fn renders_both_screens() {
    let mut view = MusicView {
        w: 640,
        h: 480,
        albums: 3,
        album: 1,
        name: "Demos".into(),
        cover: None,
        tracks: vec!["710".into(), "Back Together".into(), "Happy Thing".into()],
        disc: false,
        highlight: 0,
        playing: None,
        paused: false,
        elapsed_s: 0,
        total_s: None,
    };
    let shelf = render(&view, None);
    assert_eq!(shelf.len(), 640 * 480 * 4);
    view.disc = true;
    view.playing = Some(1);
    view.highlight = 2;
    view.elapsed_s = 61;
    view.total_s = Some(200);
    let disc = render(&view, None);
    assert_ne!(shelf, disc);
    // The cover placeholder is white, the background is dark.
    assert!(disc.chunks(4).any(|p| p[..3] == [0xff, 0xff, 0xff]));
    if let Ok(dir) = std::env::var("MUSIC_PREVIEW_DIR") {
        for (name, px) in [("albums.png", &shelf), ("disc.png", &disc)] {
            let f = fs::File::create(Path::new(&dir).join(name)).unwrap();
            let mut e = png::Encoder::new(f, 640, 480);
            e.set_color(png::ColorType::Rgba);
            e.write_header().unwrap().write_image_data(px).unwrap();
        }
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
