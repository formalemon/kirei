use std::time::{Duration, Instant};

use kirei_core::Paths;
use kirei_fs::picture::Details;
use kirei_media::{Media, probe::Video as Pictures};
use kirei_ui::{Offscreen, TextEngine};

use super::*;

/// An 800 × 400 picture, its left half red, its right half blue.
fn wide() -> Photo {
    let mut rgba = Vec::new();
    for _ in 0..400 {
        for x in 0..800 {
            rgba.extend(if x < 400 {
                [200, 40, 40, 255]
            } else {
                [40, 40, 200, 255]
            });
        }
    }
    Photo::new(800, 400, rgba)
}

/// A viewer of an album: `names` in a made-up folder, the one at `at`
/// read as `item`.
fn viewer(names: &[&str], at: usize, item: Item) -> Viewer {
    let root = std::env::temp_dir().join("kirei-view-test");
    let paths = Paths::rooted(&root);
    let _ = kirei_core::theme::set_active(&paths, "vapor-sunset");
    let ctx = Context::load_from(paths);
    let items: Vec<PathBuf> = names
        .iter()
        .map(|name| PathBuf::from("/pictures").join(name))
        .collect();
    let path = items[at].clone();
    let mut viewer = Viewer::new(ctx, Album { items, at });
    viewer.autoplay = None;
    viewer.read.insert(path, Ok(Arc::new(item)));
    viewer.show_current();
    viewer
}

fn picture() -> Item {
    Item::Picture {
        photo: Arc::new(wide()),
        details: Details {
            taken: Some("2026:11:02 10:00:00".to_owned()),
            camera: Some("Google Pixel 8".to_owned()),
        },
    }
}

fn frame(viewer: &mut Viewer, size: (u32, u32), now: Instant) -> Offscreen {
    let mut text = TextEngine::new(&viewer.ctx.config.appearance);
    Offscreen::render(&mut text, size, 1, |canvas| {
        viewer.draw(canvas, now);
    })
}

#[test]
fn fits_the_stage_and_zooms_about_the_pointer() {
    let mut viewer = viewer(&["wide.png"], 0, picture());
    let now = Instant::now() + Duration::from_secs(2);
    let shown = frame(&mut viewer, (600, 500), now);
    let photo = viewer.photo().unwrap();
    // One picture: no strip. The stage is between the title and the status.
    assert_eq!(
        viewer.stage,
        Rect::new(0.0, HEADER, 600.0, 500.0 - HEADER - STATUS)
    );
    // Fitted inside a margin, with room for its shadow down and right.
    let placed = viewer.placement(&photo);
    assert_eq!((placed.w, placed.h), (562.0, 281.0));
    assert_eq!(placed.x, 19.0);
    let middle = viewer.stage.y + viewer.stage.h / 2.0;
    assert_eq!(placed.y, (middle - 140.5).round());
    assert_eq!(shown.pixel(100, middle as u32)[..3], [200, 40, 40]);
    assert_eq!(shown.pixel(500, middle as u32)[..3], [40, 40, 200]);

    // Every pixel, around a point on the blue half: it stays put.
    let at = (450.0, middle);
    let before = viewer.placement(&photo);
    let point = (
        (at.0 - before.x) / before.w * 800.0,
        (at.1 - before.y) / before.h * 400.0,
    );
    viewer.zoom_to(1.0, Some(at));
    let placed = viewer.placement(&photo);
    assert_eq!(placed.w, 800.0);
    let under = (at.0 - placed.x, at.1 - placed.y);
    assert!(
        (under.0 - point.0).abs() < 1.5 && (under.1 - point.1).abs() < 1.5,
        "{under:?} {point:?}"
    );
    // Back to fit; never enlarged past it by fitting.
    viewer.toggle_actual(None);
    assert_eq!(viewer.view, View::FIT);
    frame(&mut viewer, (1600, 1000), now);
    assert_eq!(viewer.placement(&photo).w, 800.0);
}

#[test]
fn turning_swaps_the_sides() {
    let mut viewer = viewer(&["wide.png"], 0, picture());
    viewer.turn(true);
    assert_eq!(viewer.photo().unwrap().size(), (400, 800));
    // Still the one read, so stepping away and back keeps it turned.
    let read = viewer.read.values().next().unwrap().as_ref().unwrap();
    assert_eq!(read.size(), Some((400, 800)));
}

#[test]
fn the_window_as_it_looks() {
    let names = ["a.png", "b.jpg", "wide.png", "d.mp4", "e.png", "f.png"];
    let mut viewer = viewer(&names, 2, picture());
    viewer.info = true;
    let now = Instant::now() + Duration::from_secs(2);
    let shown = frame(&mut viewer, (1100, 640), now);
    shown.snapshot(env!("CARGO_MANIFEST_DIR"), "view");
    let hits: Vec<Hit> = viewer.hits.iter().map(|(_, hit)| *hit).collect();
    for wanted in [
        Hit::Back,
        Hit::Forward,
        Hit::Info,
        Hit::Turn,
        Hit::Trash,
        Hit::Thumb(0),
    ] {
        assert!(hits.contains(&wanted), "{wanted:?}");
    }
    // Half a swipe on: the next comes in beside it, the strip following.
    let width = viewer.stage.w;
    let start = Instant::now();
    for i in 0..10 {
        viewer.slide.scroll(
            (width / 20.0, 0.0, false, false),
            viewer.album.neighbours(),
            width,
            start + Duration::from_millis(i * 10),
        );
    }
    viewer.read.insert(
        PathBuf::from("/pictures/d.mp4"),
        Ok(Arc::new(still_video())),
    );
    frame(&mut viewer, (1100, 640), start + Duration::from_millis(100))
        .snapshot(env!("CARGO_MANIFEST_DIR"), "view-swipe");
}

fn still_video() -> Item {
    let mut rgba = Vec::new();
    for y in 0..360 {
        for x in 0..640 {
            rgba.extend([(x / 3) as u8, (y / 2) as u8, 120, 255]);
        }
    }
    Item::Video {
        media: Media {
            duration: Some(Duration::from_secs(296)),
            video: Some(Pictures {
                width: 640,
                height: 360,
                rate: 30.0,
                codec: "h264".to_owned(),
            }),
            format: "MP4".to_owned(),
            ..Media::default()
        },
        poster: Some(Arc::new(Photo::new(640, 360, rgba))),
    }
}

#[test]
fn a_video_waits_with_its_big_button_and_its_details() {
    let mut viewer = viewer(&["a.png", "d.mp4"], 1, still_video());
    viewer.info = true;
    let now = Instant::now() + Duration::from_secs(2);
    frame(&mut viewer, (1100, 640), now).snapshot(env!("CARGO_MANIFEST_DIR"), "view-video");
    let hits: Vec<Hit> = viewer.hits.iter().map(|(_, hit)| *hit).collect();
    assert!(hits.contains(&Hit::Start), "{hits:?}");
    assert!(!hits.contains(&Hit::Turn), "videos aren't turned");
}

#[test]
fn keeps_in_full_only_the_one_on_screen() {
    let path = |name: &str| PathBuf::from("/pictures").join(name);
    let whole = |viewer: &Viewer, name: &str| {
        viewer.read[&path(name)]
            .as_ref()
            .is_ok_and(|item| item.is_whole())
    };
    let mut viewer = viewer(&["a.png", "b.png", "c.png"], 1, picture());
    // A small window: those either side need only their half.
    viewer.stage = Rect::new(0.0, 0.0, 300.0, 200.0);
    let read = viewer.settle(&path("a.png"), Arc::new(picture()));
    assert!(!read.is_whole());
    assert_eq!(read.size(), Some((800, 400)));
    viewer.read.insert(path("a.png"), Ok(read));
    viewer.read.insert(path("c.png"), Ok(Arc::new(picture())));
    viewer.want();
    assert!(whole(&viewer, "b.png"));
    assert!(!whole(&viewer, "a.png") && !whole(&viewer, "c.png"));

    // Stepped on, it shows at once, small, and the one left is let go of.
    viewer.album.at = 2;
    viewer.want();
    assert!(!whole(&viewer, "b.png"));
    assert!(!viewer.item().unwrap().is_whole());
    // Its full pixels come: the same one, sharper.
    let full = viewer.settle(&path("c.png"), Arc::new(picture()));
    viewer.read.insert(path("c.png"), Ok(full));
    viewer.show_current();
    assert!(viewer.item().unwrap().is_whole());

    // Turned, and read again in full: it comes turned as it was.
    viewer.turn(true);
    let again = viewer.settle(&path("c.png"), Arc::new(picture()));
    assert_eq!(again.size(), Some((400, 800)));
    assert!(again.is_whole());
}

#[test]
fn the_captions_panel_changes_how_they_look_and_keeps_it() {
    let mut viewer = viewer(&["d.mp4"], 0, still_video());
    // Its own state: the other tests draw with the usual look.
    let root = std::env::temp_dir().join(format!("kirei-view-panel-{}", std::process::id()));
    viewer.ctx.paths = Paths::rooted(&root);
    let file = viewer.ctx.paths.state_dir.join(crate::style::FILE);
    viewer.captions_look = Style::default();
    viewer.toggle_panel();
    let now = Instant::now() + Duration::from_secs(2);
    let size = (1100, 760);
    frame(&mut viewer, size, now).snapshot(env!("CARGO_MANIFEST_DIR"), "view-captions");

    // Every option answers where it's drawn, and is chosen there.
    for &row in Tab::Captions.rows() {
        for option in 0..row.options().len() {
            let hit = Hit::Row(row, Some(option));
            let (rect, _) = *viewer.hits.iter().find(|(_, one)| *one == hit).unwrap();
            assert_eq!(viewer.hit(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0), Some(hit));
            viewer.press_row(row, Some(option));
            assert_eq!(viewer.captions_look.chosen(row), Some(option));
            frame(&mut viewer, size, now);
        }
    }
    assert_eq!(Style::load(&file), viewer.captions_look, "kept");
    viewer.press_row(Row::Reset, None);
    assert_eq!(Style::load(&file), Style::default());

    // Dragged to the top left corner, past it: they stop at the edge.
    frame(&mut viewer, size, now);
    let (block, room) = viewer.captions_at.unwrap();
    assert_eq!(block.bottom(), room.bottom());
    viewer.grab_captions(block.x + 10.0, block.y + 10.0);
    viewer.drag_captions(0.0, 0.0);
    viewer.drop_captions();
    frame(&mut viewer, size, now);
    let (block, room) = viewer.captions_at.unwrap();
    assert_eq!((block.x, block.y), (room.x, room.y));
    // Held and not moved, they stay where they were.
    let before = Style { across: 0.3, down: 0.6, ..Style::default() };
    viewer.captions_look = before;
    frame(&mut viewer, size, now);
    let (block, _) = viewer.captions_at.unwrap();
    viewer.grab_captions(block.x + 4.0, block.y + 4.0);
    viewer.drag_captions(block.x + 4.0, block.y + 4.0);
    viewer.drop_captions();
    assert!((viewer.captions_look.across - 0.3).abs() < 0.001);
    assert!((viewer.captions_look.down - 0.6).abs() < 0.001);

    // By the keys: round from Reset, the last, to the size, and one along;
    // then shut.
    let mut key = |key| {
        viewer.panel_key(KeyEvent {
            key,
            mods: kirei_ui::Mods::default(),
            repeat: false,
        })
    };
    for _ in 0..4 {
        assert!(key(Key::Down));
    }
    assert!(key(Key::Right));
    assert!(!key(Key::Char(' ')), "the rest still reaches the video");
    assert!(key(Key::Escape));
    assert_eq!(viewer.captions_look.size, 1.25);
    frame(&mut viewer, size, Instant::now() + Duration::from_secs(2));
    assert!(!viewer.hits.iter().any(|(_, hit)| *hit == Hit::Panel));
    assert!(viewer.captions_at.is_none(), "the sample goes with the panel");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_player_page_sets_how_it_plays_and_keeps_it() {
    let mut viewer = viewer(&["d.mp4"], 0, still_video());
    let root = std::env::temp_dir().join(format!("kirei-view-plays-{}", std::process::id()));
    viewer.ctx.paths = Paths::rooted(&root);
    let file = viewer.ctx.paths.state_dir.join(player::FILE);
    viewer.player = Player::default();
    viewer.video.as_mut().unwrap().started = true;
    viewer.open_tab(Tab::Player);
    let now = Instant::now() + Duration::from_secs(2);
    let size = (1100, 760);
    frame(&mut viewer, size, now).snapshot(env!("CARGO_MANIFEST_DIR"), "view-player");
    for row in [Row::Speed, Row::Skip, Row::Repeat] {
        for option in 0..row.options().len() {
            let hit = Hit::Row(row, Some(option));
            let (rect, _) = *viewer.hits.iter().find(|(_, one)| *one == hit).unwrap();
            assert_eq!(viewer.hit(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0), Some(hit));
            viewer.press_row(row, Some(option));
            assert_eq!(viewer.player.chosen(row), Some(option));
        }
    }
    let playing = |viewer: &Viewer| {
        let playback = &viewer.video.as_ref().unwrap().playback;
        (playback.volume(), playback.speed(), playback.is_muted())
    };
    assert_eq!(playing(&viewer), (1.0, 2.0, false));

    // The slider, held half way along; past its end, it stops there.
    let (track, _) = *viewer.hits.iter().find(|(_, hit)| *hit == Hit::Volume).unwrap();
    viewer.sliding = Some(track);
    viewer.slide_volume(track.x + track.w / 2.0);
    assert_eq!(viewer.player.volume, 0.5);
    viewer.slide_volume(track.x - 40.0);
    assert_eq!(viewer.player.volume, 0.0);
    viewer.sliding = None;
    // Off; on again from nothing, it's heard; turned up, so is a muted one.
    viewer.toggle_mute();
    assert_eq!(playing(&viewer), (0.5, 2.0, false));
    viewer.toggle_mute();
    assert_eq!(playing(&viewer), (0.5, 2.0, true));
    viewer.nudge_volume(true);
    assert_eq!(playing(&viewer), (0.55, 2.0, false));

    // Written once it has settled, or as the viewer goes.
    assert!(!file.exists());
    let kept = viewer.player;
    drop(viewer);
    assert_eq!(Player::load(&file), kept);
    assert_eq!((kept.skip, kept.repeat), (30, true));
    std::fs::remove_dir_all(root).unwrap();
}
