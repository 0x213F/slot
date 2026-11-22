mod common;

use common::{app_booting_at, tmp_root_with_carts, CLOCK_IS_SET};
use slot::app::{App, MusicCmd, MusicStage, Phase};
use slot::audio::Sfx;
use slot_input::{Action, Btn};
use slot_store::{write_slot_state, SlotState};
use slot_ui::QuickRow;

fn press(a: &mut App, btn: Btn) {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
}

fn wait(a: &mut App, ms: u32) {
    for _ in 0..ms / 10 {
        a.update(0.010);
    }
}

/// Open, slide in, seat: the disc is home 0.45 + 0.45 s after A.
const SEATED_MS: u32 = 900;

fn on_music() -> (tempfile::TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    for (album, tracks) in [
        ("Demos", ["01 710.mp3", "02 Back Together.mp3"]),
        ("Live", ["01 Sound Check.mp3", "02 Jody Grind.mp3"]),
    ] {
        std::fs::create_dir_all(d.path().join("Music").join(album)).unwrap();
        for t in tracks {
            std::fs::write(d.path().join("Music").join(album).join(t), b"x").unwrap();
        }
    }
    write_slot_state(
        d.path(),
        &SlotState {
            clock_set: true,
            ..SlotState::default()
        },
    )
    .unwrap();
    let (mut a, _clock) = app_booting_at(d.path(), CLOCK_IS_SET);
    assert!(matches!(a.phase(), Phase::Shelf), "{:?}", a.phase());
    a.apply(Action::QuickMenu);
    assert_eq!(
        a.quick_menu(),
        Some(QuickRow::Music),
        "Music is the first menu row"
    );
    press(&mut a, Btn::A);
    assert!(matches!(a.phase(), Phase::Music));
    (d, a)
}

fn insert(a: &mut App) {
    press(a, Btn::A);
    wait(a, SEATED_MS + 1900);
    a.take_music_cmds();
}

#[test]
fn the_case_opens_the_disc_seats_with_a_click_then_track_one_plays() {
    let (_d, mut a) = on_music();
    let s = a.music_state().unwrap();
    assert_eq!((s.albums, s.name.as_str(), s.disc), (2, "Demos", false));
    press(&mut a, Btn::Right);
    assert_eq!(a.music_state().unwrap().name, "Live");
    press(&mut a, Btn::Right);
    assert_eq!(
        a.music_state().unwrap().name,
        "Live",
        "the shelf stops at the last album"
    );
    press(&mut a, Btn::A);
    assert!(matches!(a.music_stage(), Some(MusicStage::Open(_))));
    assert!(a.expects_sound(), "keeps the audio awake for the click");
    wait(&mut a, 460);
    assert!(
        matches!(a.music_stage(), Some(MusicStage::Insert(_))),
        "{:?}",
        a.music_stage()
    );
    let mut clicked = false;
    for _ in 0..50 {
        a.update(0.010);
        clicked |= a.take_sfx() == Some(Sfx::Insert);
    }
    assert!(clicked, "the disc clicks into the slot like a cart");
    wait(&mut a, 1000);
    let spin = a.music_spin();
    wait(&mut a, 100);
    assert_ne!(
        a.music_spin(),
        spin,
        "the disc spins in the player before the music starts"
    );
    wait(&mut a, 500);
    assert!(a.take_music_cmds().is_empty(), "played before 1.8 s");
    wait(&mut a, 300);
    let cmds = a.take_music_cmds();
    assert!(
        matches!(&cmds[..], [MusicCmd::Play(p)] if p.ends_with("01 Sound Check.mp3")),
        "{cmds:?}"
    );
    assert_eq!(a.music_stage(), Some(MusicStage::Player));
}

#[test]
fn up_is_back_down_is_next_b_pauses() {
    let (_d, mut a) = on_music();
    insert(&mut a);
    press(&mut a, Btn::Down);
    wait(&mut a, 200);
    assert!(
        a.take_music_cmds().is_empty(),
        "waits a moment in case you press again"
    );
    wait(&mut a, 400);
    let cmds = a.take_music_cmds();
    assert!(
        matches!(&cmds[..], [MusicCmd::Play(p)] if p.ends_with("02 Back Together.mp3")),
        "{cmds:?}"
    );
    press(&mut a, Btn::Down);
    wait(&mut a, 600);
    assert!(
        a.take_music_cmds().is_empty(),
        "no next after the last track"
    );
    press(&mut a, Btn::Up);
    wait(&mut a, 600);
    let cmds = a.take_music_cmds();
    assert!(
        matches!(&cmds[..], [MusicCmd::Play(p)] if p.ends_with("01 710.mp3")),
        "{cmds:?}"
    );
    press(&mut a, Btn::Up);
    wait(&mut a, 600);
    let cmds = a.take_music_cmds();
    assert!(
        matches!(&cmds[..], [MusicCmd::Play(p)] if p.ends_with("01 710.mp3")),
        "back on track 1 restarts it: {cmds:?}"
    );
    press(&mut a, Btn::B);
    assert_eq!(a.take_music_cmds(), [MusicCmd::Pause(true)]);
    assert_eq!(
        a.music_stage(),
        Some(MusicStage::Player),
        "B no longer ejects"
    );
    press(&mut a, Btn::A);
    assert_eq!(a.take_music_cmds(), [MusicCmd::Pause(false)]);
    a.music_track_ended();
    a.music_track_ended();
    assert_eq!(
        a.music_state().unwrap().playing,
        None,
        "stops after the last track"
    );
}

#[test]
fn start_ejects_too() {
    let (_d, mut a) = on_music();
    insert(&mut a);
    press(&mut a, Btn::Start);
    assert_eq!(a.take_music_cmds(), [MusicCmd::Stop]);
    assert!(matches!(a.music_stage(), Some(MusicStage::Hide(_))));
}

#[test]
fn eject_runs_the_animation_backwards_to_the_shelf() {
    let (_d, mut a) = on_music();
    insert(&mut a);
    a.apply(Action::QuickMenu);
    assert_eq!(a.take_music_cmds(), [MusicCmd::Stop]);
    assert!(matches!(a.music_stage(), Some(MusicStage::Hide(_))));
    let mut ejected = false;
    for _ in 0..100 {
        a.update(0.010);
        ejected |= a.take_sfx() == Some(Sfx::Eject);
    }
    assert!(ejected, "eject click");
    wait(&mut a, 600);
    let s = a.music_state().unwrap();
    assert!(
        s.stage_shelf && !s.disc,
        "back on the shelf: {:?}",
        a.music_stage()
    );
    assert!(matches!(a.phase(), Phase::Music));
    press(&mut a, Btn::B);
    assert_eq!(a.quick_menu(), Some(QuickRow::Music));
}

#[test]
fn track_end_moves_to_the_next() {
    let (_d, mut a) = on_music();
    insert(&mut a);
    a.music_track_ended();
    let cmds = a.take_music_cmds();
    assert!(
        matches!(&cmds[..], [MusicCmd::Play(p)] if p.ends_with("02 Back Together.mp3")),
        "{cmds:?}"
    );
    assert_eq!(a.music_state().unwrap().highlight, 1);
}
