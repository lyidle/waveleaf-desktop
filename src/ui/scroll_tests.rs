use super::{Center, Page, Store};
use gpui_kit::{
    AppContext, TestAppContext, VisualTestContext, base::Root, px, size, test::TestWindowExt,
};

#[gpui_kit::test]
fn settings_rail_keeps_the_same_inset_at_each_width(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
    let (db, cfg) = Store::open(tmp.path().to_owned()).unwrap();
    cx.update(gpui_kit::init);
    let mut subject = None;
    let handle = cx.open_window(size(px(920.), px(730.)), |w, cx| {
        let view = cx.new(|cx| Center::new(db, cfg, w, cx));
        subject = Some(view.clone());
        Root::new(view, w, cx)
    });
    let view = subject.unwrap();
    let mut window = VisualTestContext::from_window(handle.into(), cx);
    window.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.activate_window();
    });
    for width in [920., 1280., 1880.] {
        window.simulate_resize(size(px(width), px(730.)));
        for page in [
            Page::General,
            Page::Appearance,
            Page::PlayerLyrics,
            Page::Desktop,
            Page::Keys,
            Page::Storage,
            Page::Plugins,
            Page::About,
        ] {
            // Only exercise layout here. General navigation triggers a hardware scan
            // on an OS audio thread outside the deterministic GPUI test scheduler.
            window.update(|_, cx| {
                view.update(cx, |v, cx| {
                    v.page = page;
                    cx.notify();
                })
            });
            window.run_until_parked();
            window.update(|w, cx| w.render_frame(cx));
            let bounds = window
                .debug_bounds("form-scrollbar")
                .expect("settings scrollbar");
            let edge = px(width - crate::ui::style::SCROLL_EDGE);
            assert!(
                (bounds.right() - edge).abs() <= px(1.),
                "{bounds:?} expected {edge:?}"
            );
            assert!(bounds.size.height > px(80.));
        }
    }
}
