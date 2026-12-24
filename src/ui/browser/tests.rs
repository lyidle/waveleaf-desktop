use super::{Center, Scope, Sort, Store};
use crate::storage::library::{Tags, Track};
use gpui_kit::{AppContext, MouseButton, TestAppContext, base::Root, point, px, size};

#[gpui_kit::test]
fn artist_and_album_cards_open_once_while_folder_rows_follow_preferences(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
    let (db, config) = Store::open(temp.path().to_owned()).unwrap();
    cx.update(gpui_kit::init);
    let mut subject = None;
    let (_, cx) = cx.add_window_view(|w, cx| {
        let view = cx.new(|cx| {
            let mut s = Center::new(db, config, w, cx);
            let mut track = Track {
                path: temp.path().join("A.wav"),
                size: 0,
                modified: 0,
                tags: Tags::default(),
                search: String::new(),
            };
            track.apply(Tags {
                title: "A".into(),
                album: "Album".into(),
                artist: "Artist".into(),
                ..Default::default()
            });
            s.library.tracks.push(track);
            s.c.roots.push(temp.path().to_owned());
            s.library.rebuild_collections();
            s.select_scope(Scope::Albums, w, cx);
            s
        });
        subject = Some(view.clone());
        Root::new(view, w, cx)
    });
    let view = subject.unwrap();
    cx.simulate_resize(size(px(1216.), px(780.)));
    cx.update(|w, _| w.activate_window());
    cx.run_until_parked();
    let card = cx.debug_bounds("collection-0").unwrap();
    let position = point(card.center().x, card.bottom() - px(20.));
    let on_cover = point(card.center().x - px(19.), card.center().y - px(26.));
    cx.simulate_mouse_move(on_cover, None, Default::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("collection-play-0").is_none());
    cx.simulate_click(on_cover, Default::default());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |s, _| s.library.scope), Scope::Album(0));
    cx.update(|w, cx| view.update(cx, |s, cx| s.select_scope(Scope::Artists, w, cx)));
    cx.run_until_parked();
    let artist = cx.debug_bounds("collection-0").unwrap();
    let on_cover = point(artist.center().x + px(19.), artist.center().y - px(26.));
    cx.simulate_mouse_move(on_cover, None, Default::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("collection-menu-0").is_none());
    cx.simulate_click(on_cover, Default::default());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |s, _| s.library.scope), Scope::Artist(0));
    assert!(view.read_with(cx, |s, _| s.library.picked.is_none()));
    let folder = cx.debug_bounds("root-0").unwrap().center();
    cx.simulate_click(folder, Default::default());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |s, _| s.library.scope), Scope::Artist(0));
    assert_eq!(
        view.read_with(cx, |s, _| s.library.picked),
        Some(super::BrowseItem::Collection(Scope::Folder(0)))
    );
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |s, _| s.library.scope), Scope::Folder(0));
    // Keep device enumeration off the deterministic GPUI test scheduler.
    view.update(cx, |s, cx| {
        s.page = super::Page::General;
        cx.notify();
    });
    cx.run_until_parked();
    let one = cx.debug_bounds("open-lists-single").unwrap().center();
    cx.simulate_mouse_move(one, None, Default::default());
    cx.run_until_parked();
    cx.simulate_click(one, Default::default());
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |s, _| s.c.single_click_open.lists),
        "setting at {one:?}, failed to save: {}",
        view.read_with(cx, |s, _| s.notice.is_some())
    );
    let actions = view.read_with(cx, |s, _| s.c.single_click_open);
    assert!(actions.cards && !actions.tracks);
    let two = cx.debug_bounds("open-cards-double").unwrap().center();
    cx.simulate_mouse_move(two, None, Default::default());
    cx.run_until_parked();
    cx.simulate_click(two, Default::default());
    cx.run_until_parked();
    let actions = view.read_with(cx, |s, _| s.c.single_click_open);
    assert!(!actions.cards && actions.lists && !actions.tracks);
    cx.update(|w, cx| view.update(cx, |s, cx| s.select_scope(Scope::Albums, w, cx)));
    cx.run_until_parked();
    cx.simulate_click(position, Default::default());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |s, _| s.library.scope), Scope::Albums);
    assert_eq!(
        view.read_with(cx, |s, _| s.library.picked),
        Some(super::BrowseItem::Collection(Scope::Album(0)))
    );
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |s, _| s.library.scope), Scope::Album(0));
    let folder = cx.debug_bounds("root-0").unwrap().center();
    cx.simulate_click(folder, Default::default());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |s, _| s.library.scope), Scope::Folder(0));
}

#[gpui_kit::test]
fn library_navigation(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
    let (db, config) = Store::open(temp.path().to_owned()).unwrap();
    cx.update(gpui_kit::init);
    let mut subject = None;
    let (_, cx) = cx.add_window_view(|w, cx| {
        let view = cx.new(|cx| {
            let mut s = Center::new(db, config, w, cx);
            for id in 0..5040 {
                let label = b"0ABCDEFGHIJKLMNOPQRSTUVWXYZ#"[id % 28] as char;
                let path = temp.path().join(format!("{id}.mp3"));
                s.library.positions.insert(path.clone(), id);
                let mut track = Track {
                    path,
                    size: 0,
                    modified: 0,
                    tags: Tags::default(),
                    search: String::new(),
                };
                track.apply(Tags {
                    title: format!("{label} {id:04}"),
                    artist: if id < 56 { "solo" } else { "group" }.into(),
                    ..Default::default()
                });
                s.library.tracks.push(track);
            }
            s.library.rebuild_collections();
            s.library.filter(&s.c, true);
            s.transport.current = Some(5000);
            s
        });
        subject = Some(view.clone());
        Root::new(view, w, cx)
    });
    let view = subject.unwrap();
    cx.update(|w, _| w.activate_window());
    cx.run_until_parked();
    let scroll = view.read_with(cx, |s, _| s.library.scroll.clone());
    let offset = || -scroll.0.borrow().base_handle.offset().y;
    let left = MouseButton::Left;
    for (width, height, scale) in [
        (1216., 780., 1.),
        (1060., 720., 1.25),
        (920., 590., 1.5),
        (1440., 900., 2.),
    ] {
        cx.simulate_resize(size(px(width), px(height)));
        cx.simulate_scale_factor_change(scale);
        cx.run_until_parked();
        cx.simulate_mouse_move(point(px(32.), px(70.)), None, Default::default());
        assert!(cx.debug_bounds("song-index").is_none());
        let edge = cx.debug_bounds("index-trigger").unwrap();
        cx.simulate_mouse_move(edge.center(), None, Default::default());
        let rail = cx.debug_bounds("song-index").unwrap();
        view.update(cx, |s, cx| {
            s.library
                .scroll
                .scroll_to_item_strict(40, gpui_kit::ScrollStrategy::Top);
            cx.notify();
        });
        cx.run_until_parked();
        let top = cx.debug_bounds("back-to-top").unwrap();
        let locate = cx.debug_bounds("locate").unwrap();
        assert!(rail.size.height > px(100.));
        assert!((rail.center().y - edge.center().y).abs() <= px(1.));
        assert!(top.right() < locate.left() && locate.right() < rail.left());
        assert!((top.center().y - locate.center().y).abs() <= px(1.));
        assert!(locate.bottom() <= px(height - 94.));
        let duration = cx.debug_bounds("song-duration-40").unwrap();
        assert!(duration.right() < top.left());
        assert!(rail.right() < px(width) && (rail.size.width - px(26.)).abs() <= px(1.));
        let start = point(rail.center().x, rail.top() + px(2.));
        cx.simulate_mouse_down(start, left, Default::default());
        view.read_with(cx, |s, _| {
            assert_eq!(s.library.sort, Sort::Title);
            assert_eq!(s.library.dragging, Some(0));
        });
        let preview = cx.debug_bounds("song-index-preview").unwrap();
        let viewport = scroll.0.borrow().base_handle.bounds();
        assert!((preview.center().y - viewport.center().y).abs() <= px(1.));
        let middle = point(rail.center().x, rail.center().y - px(1.));
        cx.simulate_mouse_move(middle, left, Default::default());
        view.read_with(cx, |s, _| assert_eq!(s.library.dragging, Some(13)));
        assert!(cx.debug_bounds("song-13").is_some());
        let outside = point(rail.left() - px(100.), rail.bottom() + px(20.));
        cx.simulate_mouse_move(outside, left, Default::default());
        let first = cx.debug_bounds("song-27").unwrap();
        assert!((first.top() - viewport.top() - px(2.)).abs() <= px(1.));
        cx.simulate_mouse_up(outside, left, Default::default());
        assert!(cx.debug_bounds("song-index-preview").is_none());
        view.read_with(cx, |s, _| {
            assert_eq!(s.library.dragging, None);
            assert_eq!(s.library.active_section(), Some(27));
        });
        cx.simulate_click(top.center(), Default::default());
        assert_eq!(offset(), px(0.));
        assert!(cx.debug_bounds("locate").is_none());
        view.update(cx, |s, cx| {
            s.library
                .scroll
                .scroll_to_item_strict(34, gpui_kit::ScrollStrategy::Top);
            cx.notify();
        });
        cx.run_until_parked();
        cx.simulate_click(locate.center(), Default::default());
        view.read_with(cx, |s, _| assert_eq!(s.transport.current, Some(5000)));
        let current = cx.debug_bounds("song-5000").unwrap();
        assert!((current.center().y - viewport.center().y).abs() <= px(1.));
    }

    let edge = cx.debug_bounds("index-trigger").unwrap().center();
    cx.simulate_mouse_move(edge, None, Default::default());
    let rail = cx.debug_bounds("song-index").unwrap();
    cx.simulate_mouse_down(rail.center(), left, Default::default());
    cx.simulate_mouse_move(rail.origin, None, Default::default());
    view.read_with(cx, |s, _| assert_eq!(s.library.dragging, None));

    view.update(cx, |s, cx| {
        s.library.query = "solo".into();
        s.library.filter(&s.c, true);
        assert_eq!(s.library.visible.len(), 56);
        assert_eq!(s.library.sections.as_ref().unwrap().marks[15].row, Some(30));
        assert!(s.library.jump_to_section(15));
        assert!(!s.library.jump_to_section(15));
        s.library.scope = Scope::Favorites;
        for track in &s.library.tracks[0..28] {
            s.c.favorites.insert(track.path.clone());
            s.c.remember(&track.path);
        }
        s.library.filter(&s.c, true);
        assert_eq!(s.library.visible.len(), 28);
        assert_eq!(s.library.sections.as_ref().unwrap().marks[15].row, Some(15));
        assert!(s.library.dragging.is_none());
        s.library.scope = Scope::Recent;
        s.library.sort = Sort::Folder;
        s.library.filter(&s.c, true);
        assert!(s.library.visible.iter().copied().eq((0..28).rev()));
        assert!(s.library.sections.is_some());
        s.choose_sort(
            crate::domain::catalog::Rule {
                sort: Sort::Title,
                descending: false,
            },
            cx,
        );
        assert_eq!(s.library.sections.as_ref().unwrap().marks[0].label, "0");
        s.choose_sort(
            crate::domain::catalog::Rule {
                sort: Sort::Title,
                descending: true,
            },
            cx,
        );
        assert_eq!(s.library.sections.as_ref().unwrap().marks[0].label, "#");
        s.choose_sort(Default::default(), cx);
        assert!(s.library.sections.is_some());
        assert!(s.library.visible.iter().copied().eq((0..28).rev()));
        s.library.query = "absent".into();
        s.library.filter(&s.c, true);
        assert!(s.library.sections.is_none() && s.library.dragging.is_none());
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("song-index").is_none());
    assert!(cx.debug_bounds("back-to-top").is_none());
    assert!(cx.debug_bounds("locate").is_none());
    cx.update(|w, cx| view.update(cx, |s, cx| s.locate(w, cx)));
    cx.run_until_parked();
    view.read_with(cx, |s, _| {
        assert_eq!(s.library.scope, Scope::All);
        assert!(s.library.query.is_empty());
        assert_eq!(s.transport.current, Some(5000));
        assert!(s.library.visible.contains(&5000));
    });
    let edge = cx.debug_bounds("index-trigger").unwrap().center();
    cx.simulate_mouse_move(edge, None, Default::default());
    let rail = cx.debug_bounds("song-index").unwrap();
    cx.simulate_mouse_down(rail.center(), left, Default::default());
    assert!(cx.debug_bounds("song-index-preview").is_some());
    cx.deactivate_window();
    view.read_with(cx, |s, _| assert_eq!(s.library.dragging, None));
}

#[gpui_kit::test]
fn custom_drag_reverses_live_then_persists_in_each_scope(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
    let (db, config) = Store::open(temp.path().to_owned()).unwrap();
    cx.update(gpui_kit::init);
    let mut subject = None;
    let (_, cx) = cx.add_window_view(|w, cx| {
        let view = cx.new(|cx| {
            let mut s = Center::new(db, config, w, cx);
            for id in 0..18 {
                let path = temp.path().join(format!("{id}.mp3"));
                s.library.positions.insert(path.clone(), id);
                s.c.favorites.insert(path.clone());
                s.c.remember(&path);
                s.library.tracks.push(Track {
                    path,
                    size: 0,
                    modified: 0,
                    tags: Tags {
                        title: format!("Track {id}"),
                        artist: format!("Performer {id}"),
                        album: format!("Album {id}"),
                        ..Default::default()
                    },
                    search: String::new(),
                });
            }
            s.library.rebuild_collections();
            s.library.filter(&s.c, true);
            s
        });
        subject = Some(view.clone());
        Root::new(view, w, cx)
    });
    let view = subject.unwrap();
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1080.), px(740.)));
    cx.simulate_scale_factor_change(1.25);
    let rows = |s: &Center, _: &gpui_kit::App| {
        if s.library.scope.group_list() {
            s.library.group_rows.clone()
        } else {
            s.library.visible.clone()
        }
    };
    let left = MouseButton::Left;
    for scope in [
        Scope::All,
        Scope::Favorites,
        Scope::Recent,
        Scope::Artists,
        Scope::Albums,
    ] {
        view.update_in(cx, |s, w, cx| {
            s.select_scope(scope, w, cx);
            s.choose_sort(
                crate::domain::catalog::Rule {
                    sort: Sort::Custom,
                    descending: false,
                },
                cx,
            );
        });
        cx.run_until_parked();
        let mut expected = view.read_with(cx, rows);
        assert_eq!(expected.len(), 18);
        let cells = [
            "reorder-slot-0",
            "reorder-slot-1",
            "reorder-slot-2",
            "reorder-slot-3",
            "reorder-slot-4",
        ]
        .map(|id| {
            cx.debug_bounds(id)
                .unwrap_or_else(|| panic!("missing {id} in {scope:?}"))
        });
        let step = cells[0].size.height;
        let points = cells.map(|b| point(b.center().x, b.bottom() - px(22.)));
        let at = |slot: usize| points[slot];
        let start = at(1);
        use crate::ui::flip::FRAME;
        let frame = std::time::Instant::now();
        let check_row = scope == Scope::All;
        let original = if check_row {
            assert_eq!(expected[2], 2);
            FRAME.set(Some(frame));
            Some(cx.debug_bounds("song-2").unwrap().top())
        } else {
            None
        };
        let mut mid = None;
        cx.simulate_mouse_move(start, None, Default::default());
        cx.simulate_mouse_down(start, left, Default::default());
        cx.simulate_mouse_move(point(start.x + px(12.), start.y), left, Default::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
        for dest in [4, 0, 2, 3] {
            cx.simulate_mouse_move(at(dest), left, Default::default());
            cx.update(|w, cx| w.draw(cx).clear(cx));
            view.read_with(cx, |s, _| {
                assert_eq!(s.library.flip.slots(), Some((1, dest)), "{scope:?}");
                assert_eq!(s.library.flip.projected(dest), 1);
            });
            let preview = cx.debug_bounds("reorder-preview").unwrap();
            let gap = cx.debug_bounds("reorder-placeholder").unwrap();
            assert!(gap.contains(&at(dest)), "{scope:?} {gap:?} {:?}", at(dest));
            assert!((cells[1].size.width - preview.size.width).abs() < px(1.));
            assert!((cells[1].size.height - preview.size.height).abs() < px(1.));
            assert_eq!(view.read_with(cx, rows), expected);
            if let Some(initial) = original {
                let y = cx.debug_bounds("song-2").unwrap().top();
                if dest == 4 {
                    assert!(
                        (initial - y).abs() < px(1.),
                        "first projected frame {initial:?} {y:?}"
                    );
                    FRAME.set(Some(frame + std::time::Duration::from_millis(49)));
                    cx.update(|w, cx| {
                        w.simulate_next_frame(cx);
                    });
                    cx.update(|w, cx| w.draw(cx).clear(cx));
                    let between = cx.debug_bounds("song-2").unwrap().top();
                    assert!(
                        between < initial - px(4.) && between > initial - step + px(4.),
                        "mid {initial:?} {between:?}"
                    );
                    mid = Some(between);
                } else if dest == 0 {
                    assert!(
                        (mid.unwrap() - y).abs() < px(1.),
                        "reversal jumped {mid:?} {y:?}"
                    );
                    FRAME.set(None);
                }
            }
        }
        cx.simulate_mouse_up(at(3), left, Default::default());
        cx.run_until_parked();
        expected[1..=3].rotate_left(1);
        assert_eq!(view.read_with(cx, rows), expected, "{scope:?}");
        view.update_in(cx, |s, w, cx| {
            assert!(s.transport.idle());
            s.select_scope(Scope::All, w, cx);
            s.select_scope(scope, w, cx);
        });
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, rows), expected, "persist {scope:?}");
    }
}
