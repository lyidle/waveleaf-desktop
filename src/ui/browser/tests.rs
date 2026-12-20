use super::{Center, Scope, Sort, Store};
use crate::storage::library::{Tags, Track};
use gpui_kit::{AppContext, MouseButton, TestAppContext, base::Root, point, px, size};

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
        let rail = cx.debug_bounds("song-index").unwrap();
        let top = cx.debug_bounds("back-to-top").unwrap();
        let locate = cx.debug_bounds("locate").unwrap();
        assert!(rail.size.height > px(100.) && rail.bottom() < top.top());
        assert!(top.bottom() < locate.top() && locate.bottom() <= px(height - 94.));
        assert!(rail.right() < px(width) && (rail.size.width - px(24.)).abs() <= px(1.));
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
        cx.simulate_click(locate.center(), Default::default());
        view.read_with(cx, |s, _| assert_eq!(s.transport.current, Some(5000)));
        let current = cx.debug_bounds("song-5000").unwrap();
        assert!((current.center().y - viewport.center().y).abs() <= px(1.));
    }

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
        assert!(s.library.sections.is_none());
        s.sort_by(Sort::Title, cx);
        assert_eq!(s.library.sections.as_ref().unwrap().marks[0].label, "0");
        s.sort_by(Sort::Title, cx);
        assert_eq!(s.library.sections.as_ref().unwrap().marks[0].label, "#");
        s.sort_by(Sort::Title, cx);
        assert!(s.library.sections.is_none());
        assert!(s.library.visible.iter().copied().eq((0..28).rev()));
        s.library.query = "absent".into();
        s.library.filter(&s.c, true);
        assert!(s.library.sections.is_none() && s.library.dragging.is_none());
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("song-index").is_none());
    assert!(cx.debug_bounds("back-to-top").is_none());
    let locate = cx.debug_bounds("locate").unwrap();
    cx.simulate_click(locate.center(), Default::default());
    view.read_with(cx, |s, _| {
        assert_eq!(s.library.scope, Scope::All);
        assert!(s.library.query.is_empty());
        assert_eq!(s.transport.current, Some(5000));
        assert!(s.library.visible.contains(&5000));
    });
    let rail = cx.debug_bounds("song-index").unwrap();
    cx.simulate_mouse_down(rail.center(), left, Default::default());
    assert!(cx.debug_bounds("song-index-preview").is_some());
    cx.deactivate_window();
    view.read_with(cx, |s, _| assert_eq!(s.library.dragging, None));
}
