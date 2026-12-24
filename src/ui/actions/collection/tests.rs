use super::{Center, Scope, Store, Track, queue_at};
use crate::storage::library::Tags;
use gpui_kit::{
    AppContext, Entity, MouseButton, ScrollDelta, ScrollEvent, ScrollStrategy, TestAppContext,
    VisualTestContext, base::Root, component::WindowExt, point, px, size,
};

fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, Entity<Center>, &mut VisualTestContext) {
    let temp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
    let (db, config) = Store::open(temp.path().to_owned()).unwrap();
    cx.update(gpui_kit::init);
    let mut subject = None;
    let (_, cx) = cx.add_window_view(|w, cx| {
        let view = cx.new(|cx| {
            let mut s = Center::new(db, config, w, cx);
            for id in 0..5040 {
                let path = temp.path().join(format!("{id}.wav"));
                let (artist, album, album_artist, number) = match id {
                    40 => ("A / B", "Shared", "A", 2),
                    41 => ("B", "Shared", "A", 1),
                    42 => ("B", "Shared", "B", 1),
                    43.. => ("A", "Other", "A", 1),
                    _ => ("C", "Other", "C", 1),
                };
                s.library.positions.insert(path.clone(), id);
                if id < 80 {
                    s.c.favorites.insert(path.clone());
                }
                s.library.tracks.push(Track {
                    path,
                    size: 0,
                    modified: 0,
                    tags: Tags {
                        title: if matches!(id, 41 | 42) {
                            format!("Extra {id}")
                        } else {
                            format!("Song {id}")
                        },
                        artist: artist.into(),
                        album: album.into(),
                        album_artist: album_artist.into(),
                        number,
                        ..Default::default()
                    },
                    search: String::new(),
                });
            }
            s.library.rebuild_collections();
            s.library.scope = Scope::Favorites;
            s.library
                .input
                .update(cx, |v, cx| v.set_value("Song", w, cx));
            s.library.query = "song".into();
            s.library.filter(&s.c, true);
            s.library
                .scroll
                .scroll_to_item_strict(38, ScrollStrategy::Top);
            s.transport.current = Some(0);
            s.transport.queue = queue_at(&s, &[0, 1], 0);
            s
        });
        subject = Some(view.clone());
        Root::new(view, w, cx)
    });
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.activate_window();
    });
    cx.simulate_resize(size(px(920.), px(590.)));
    cx.simulate_scale_factor_change(1.5);
    cx.run_until_parked();
    (temp, subject.unwrap(), cx)
}

fn click(cx: &mut VisualTestContext, id: &'static str) {
    let p = cx
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("missing {id}"))
        .center();
    cx.simulate_mouse_move(p, None, Default::default());
    cx.simulate_click(p, Default::default());
    cx.run_until_parked();
}

fn choose(cx: &mut VisualTestContext, action: &'static str) {
    let p = cx.debug_bounds("song-40").unwrap().center();
    cx.simulate_mouse_move(p, None, Default::default());
    cx.simulate_mouse_down(p, MouseButton::Right, Default::default());
    cx.simulate_mouse_up(p, MouseButton::Right, Default::default());
    cx.run_until_parked();
    click(cx, action);
}

#[gpui_kit::test]
fn album_uses_album_artist_order_and_appends_without_navigating(cx: &mut TestAppContext) {
    let (_temp, view, cx) = setup(cx);
    let original = cx.debug_bounds("song-40").unwrap();
    choose(cx, "menu-album");
    let first = cx.debug_bounds("related-song-41").unwrap();
    let second = cx.debug_bounds("related-song-40").unwrap();
    assert!(first.top() < second.top());
    assert!(cx.debug_bounds("related-song-42").is_none());
    assert!(cx.debug_bounds("related-play-all").is_some());
    assert!(cx.debug_bounds("related-play-41").is_some());
    view.read_with(cx, |s, _| {
        // Inspect the queue a play click would construct without invoking audio.
        let q = queue_at(s, &[41, 40], 40);
        assert_eq!(q.cursor(), 1);
        assert_eq!(q.at(0), Some(s.library.tracks[41].path.as_path()));
        assert_eq!(q.current(), Some(s.library.tracks[40].path.as_path()));
        assert_eq!(s.transport.queue.len(), 2);
    });
    click(cx, "related-append-40");
    view.read_with(cx, |s, _| assert_eq!(s.transport.queue.len(), 3));
    click(cx, "related-append-all");
    click(cx, "related-close");
    cx.update(|w, cx| assert!(!w.has_active_dialog(cx)));
    assert_eq!(cx.debug_bounds("song-40"), Some(original));
    view.read_with(cx, |s, cx| {
        assert_eq!(s.library.scope, Scope::Favorites);
        assert_eq!(s.library.input.read(cx).value().as_ref(), "Song");
        assert_eq!(s.library.query, "song");
        assert!(!s.library.visible.contains(&41));
        assert_eq!(s.transport.current, Some(0));
        assert!(s.transport.idle());
        assert_eq!(s.transport.queue.len(), 4);
        for (n, id) in [0, 1, 41, 40].into_iter().enumerate() {
            assert_eq!(
                s.transport.queue.at(n),
                Some(s.library.tracks[id].path.as_path())
            );
        }
    });
}

#[gpui_kit::test]
fn multiple_artists_scroll_independently_and_resolve_again_after_scan(cx: &mut TestAppContext) {
    let (_temp, view, cx) = setup(cx);
    let original = cx.debug_bounds("song-40").unwrap();
    choose(cx, "menu-artist");
    click(cx, "artist-0");
    let first = cx.debug_bounds("related-song-43").unwrap().center();
    assert!(cx.debug_bounds("related-song-5039").is_none());
    cx.simulate_mouse_move(first, None, Default::default());
    cx.simulate_event(ScrollEvent {
        position: first,
        delta: ScrollDelta::Pixels(point(px(0.), px(-1200.))),
        ..Default::default()
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("related-song-43").is_none());
    assert!(cx.debug_bounds("related-song-66").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.update(|w, cx| assert!(!w.has_active_dialog(cx)));
    assert_eq!(cx.debug_bounds("song-40"), Some(original));
    choose(cx, "menu-artist");
    click(cx, "artist-1");
    assert!(cx.debug_bounds("related-song-42").is_some());
    assert!(cx.debug_bounds("related-song-43").is_none());
    let stale = cx.debug_bounds("related-append-42").unwrap().center();
    cx.simulate_mouse_down(stale, MouseButton::Left, Default::default());
    view.update(cx, |s, cx| {
        assert_eq!(s.transport.queue.len(), 2);
        s.library.busy = true;
        s.selection.revision += 1;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("related-append-all").is_none());
    cx.simulate_mouse_up(stale, MouseButton::Left, Default::default());
    view.update(cx, |s, cx| {
        assert_eq!(s.transport.queue.len(), 2);
        s.library.tracks.swap(42, 45);
        for id in [42, 45] {
            s.library
                .positions
                .insert(s.library.tracks[id].path.clone(), id);
        }
        s.library.busy = false;
        s.library.rebuild_collections();
        s.library.filter(&s.c, false);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("related-song-42").is_none());
    click(cx, "related-append-45");
    view.update(cx, |s, cx| {
        assert_eq!(
            s.transport.queue.at(2),
            Some(s.library.tracks[45].path.as_path())
        );
        for id in [40, 41, 45] {
            s.library.tracks[id].tags.artist = "C".into();
        }
        s.selection.revision += 1;
        s.library.rebuild_collections();
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("related-play-all").is_none());
    assert!(cx.debug_bounds("related-append-45").is_none());
    click(cx, "related-close");
    view.read_with(cx, |s, _| {
        assert_eq!(s.library.scope, Scope::Favorites);
        assert_eq!(s.library.query, "song");
        assert_eq!(s.transport.queue.len(), 3);
        assert_eq!(s.transport.current, Some(0));
    });
}

#[gpui_kit::test]
fn missing_tags_open_the_unnamed_collections_and_keep_selection(cx: &mut TestAppContext) {
    let (_temp, view, cx) = setup(cx);
    view.update(cx, |s, cx| {
        for id in [40, 41] {
            let tags = &mut s.library.tracks[id].tags;
            tags.artist.clear();
            tags.album.clear();
        }
        s.library.rebuild_collections();
        s.selection.active = true;
        s.selection.toggle(39);
        cx.notify();
    });
    cx.run_until_parked();
    for menu in ["menu-artist", "menu-album"] {
        choose(cx, menu);
        assert!(cx.debug_bounds("artist-0").is_none());
        assert!(cx.debug_bounds("related-song-40").is_some());
        assert!(cx.debug_bounds("related-song-41").is_some());
        assert!(cx.debug_bounds("related-song-42").is_none());
        if menu == "menu-album" {
            click(cx, "related-append-41");
        }
        click(cx, "related-close");
        view.read_with(cx, |s, _| {
            assert!(s.selection.active && s.selection.selected.contains(&39));
            assert_eq!(s.transport.current, Some(0));
            assert_eq!(s.library.scope, Scope::Favorites);
        });
    }
}
