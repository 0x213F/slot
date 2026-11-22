mod common;

use common::{app_booting_at, tmp_root_with_carts, CLOCK_IS_SET};
use slot::app::{App, MusicCmd, Phase};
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

#[test]
fn inserting_an_album_plays_track_one_after_the_pause() {
    let (_d, mut a) = on_music();
    let v = a.music_view().unwrap();
    assert_eq!((v.albums, v.name.as_str(), v.disc), (2, "Demos", false));
    press(&mut a, Btn::Right);
    assert_eq!(a.music_view().unwrap().name, "Live");
    press(&mut a, Btn::A);
    assert!(a.music_view().unwrap().disc);
    wait(&mut a, 1000);
    assert!(
        a.take_music_cmds().is_empty(),
        "played before the 1.4 s insert"
    );
    wait(&mut a, 600);
    let cmds = a.take_music_cmds();
    assert!(
        matches!(&cmds[..], [MusicCmd::Play(p)] if p.ends_with("01 Sound Check.mp3")),
        "{cmds:?}"
    );
    assert!(a.expects_sound());
}

#[test]
fn moving_the_highlight_chooses_after_it_settles_and_tracks_run_on() {
    let (_d, mut a) = on_music();
    press(&mut a, Btn::A);
    wait(&mut a, 1500);
    a.take_music_cmds();
    press(&mut a, Btn::Down);
    wait(&mut a, 700);
    press(&mut a, Btn::Up);
    press(&mut a, Btn::Down);
    wait(&mut a, 700);
    assert!(
        a.take_music_cmds().is_empty(),
        "each move restarts the wait"
    );
    wait(&mut a, 800);
    let cmds = a.take_music_cmds();
    assert!(
        matches!(&cmds[..], [MusicCmd::Play(p)] if p.ends_with("02 Back Together.mp3")),
        "{cmds:?}"
    );
    press(&mut a, Btn::A);
    assert_eq!(a.take_music_cmds(), [MusicCmd::Pause(true)]);
    a.music_track_ended();
    assert_eq!(
        a.music_view().unwrap().playing,
        None,
        "stops after the last track"
    );
    press(&mut a, Btn::B);
    assert_eq!(a.take_music_cmds(), [MusicCmd::Stop]);
    assert!(!a.music_view().unwrap().disc);
    press(&mut a, Btn::B);
    assert_eq!(a.quick_menu(), Some(QuickRow::Music));
}

#[test]
fn track_end_moves_to_the_next() {
    let (_d, mut a) = on_music();
    press(&mut a, Btn::A);
    wait(&mut a, 1500);
    a.take_music_cmds();
    a.music_track_ended();
    let cmds = a.take_music_cmds();
    assert!(
        matches!(&cmds[..], [MusicCmd::Play(p)] if p.ends_with("02 Back Together.mp3")),
        "{cmds:?}"
    );
    assert_eq!(a.music_view().unwrap().highlight, 1);
    a.apply(Action::QuickMenu);
    assert_eq!(a.take_music_cmds(), [MusicCmd::Stop]);
}
