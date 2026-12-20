use super::*;
use crate::storage::library::{self, Track, Update};
use gpui_kit::component::input::InputState;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

mod index;
pub(super) use index::Sections;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Scope {
    #[default]
    All,
    Favorites,
    Recent,
    Folder(usize),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Sort {
    #[default]
    Folder,
    Title,
    Artist,
    Album,
    Duration,
}
pub(super) struct Library {
    pub tracks: Vec<Track>,
    pub positions: HashMap<PathBuf, usize>,
    pub visible: Vec<usize>,
    pub scope: Scope,
    pub sort: Sort,
    pub desc: bool,
    pub input: Entity<InputState>,
    pub query: String,
    pub scroll: UniformListScrollHandle,
    pub sections: Option<Sections>,
    pub dragging: Option<usize>,
    pub busy: bool,
    pub progress: (usize, usize),
    pub skipped: usize,
    pub invalid: usize,
    pub favorite_count: usize,
    scanner: Arc<library::Scanner>,
    scan: Option<Task<()>>,
}
impl Library {
    pub fn new(w: &mut Window, cx: &mut Cx) -> Self {
        let input = cx.new(|cx| InputState::new(w, cx).placeholder(tr("搜索歌曲、歌手、专辑")));
        cx.observe_window_activation(w, |s, w, cx| {
            if !w.is_window_active() && s.library.dragging.take().is_some() {
                cx.notify();
            }
        })
        .detach();
        cx.subscribe_in(
            &input,
            w,
            |s, entity, event: &InputEvent, w, cx| match event {
                InputEvent::Change => {
                    let q = entity.read(cx).value().trim().to_lowercase();
                    if q != s.library.query {
                        s.library.query = q;
                        s.library.filter(&s.c, true);
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { .. } => {
                    if let Some(index) = s.first_playable() {
                        s.focus.focus(w, cx);
                        s.play_in_view(index, cx);
                    }
                }
                _ => {}
            },
        )
        .detach();
        Self {
            tracks: vec![],
            positions: HashMap::new(),
            visible: vec![],
            scope: Scope::All,
            sort: Sort::Folder,
            desc: false,
            input,
            query: String::new(),
            scroll: UniformListScrollHandle::new(),
            sections: None,
            dragging: None,
            busy: false,
            progress: (0, 0),
            skipped: 0,
            invalid: 0,
            favorite_count: 0,
            scanner: Default::default(),
            scan: None,
        }
    }
    pub fn name(&self, c: &Config) -> String {
        match self.scope {
            Scope::All => tr("全部歌曲").to_owned(),
            Scope::Favorites => tr("我的收藏").to_owned(),
            Scope::Recent => tr("最近播放").to_owned(),
            Scope::Folder(k) => c.roots.get(k).map(|p| folder_name(p)).unwrap_or_default(),
        }
    }
    pub fn filter(&mut self, c: &Config, reset: bool) {
        let tracks = &self.tracks;
        self.visible = match self.scope {
            Scope::All => (0..tracks.len()).collect(),
            Scope::Folder(k) => tracks
                .iter()
                .enumerate()
                .filter_map(|(idx, t)| {
                    c.roots
                        .get(k)
                        .is_some_and(|root| t.path.starts_with(root))
                        .then_some(idx)
                })
                .collect(),
            Scope::Favorites => tracks
                .iter()
                .enumerate()
                .filter_map(|(idx, t)| c.favorites.contains(&t.path).then_some(idx))
                .collect(),
            Scope::Recent => c
                .recent
                .iter()
                .filter_map(|p| self.positions.get(p).copied())
                .collect(),
        };
        if !self.query.is_empty() {
            let terms = self.query.split_whitespace().collect::<Vec<_>>();
            self.visible
                .retain(|&idx| terms.iter().all(|term| tracks[idx].search.contains(term)));
        }
        self.order();
        if reset {
            self.scroll.scroll_to_item_strict(0, ScrollStrategy::Top);
        }
    }
    fn count_favorites(&mut self, c: &Config) {
        self.favorite_count = c
            .favorites
            .iter()
            .filter(|p| self.positions.contains_key(*p))
            .count();
    }
    fn replace_tracks(&mut self, tracks: Vec<Track>) {
        // A warm rescan usually preserves every path and its slot. Compare the
        // native strings so that even a spelling change replaces the map key.
        let unchanged = self.positions.len() == tracks.len()
            && self.tracks.len() == tracks.len()
            && self
                .tracks
                .iter()
                .zip(&tracks)
                .all(|(a, b)| a.path.as_os_str() == b.path.as_os_str());
        if !unchanged {
            self.positions = tracks
                .iter()
                .enumerate()
                .map(|(id, t)| (t.path.clone(), id))
                .collect();
        }
        self.invalid = tracks.iter().filter(|t| t.tags.unreadable).count();
        self.tracks = tracks;
    }
}

pub(super) fn folder_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .to_string()
}

impl Center {
    pub(super) fn scan(&mut self, cx: &mut Cx) {
        self.library.busy = true;
        self.library.sections = None;
        self.library.dragging = None;
        self.library.progress = (0, 0);
        self.library.skipped = 0;
        self.notice = None;
        let home = self.db.root.clone();
        let roots = self.c.roots.clone();
        let (tx, rx) = async_channel::bounded(4);
        let scanner = self.library.scanner.clone();
        let id = scanner.begin();
        std::thread::spawn(move || scanner.scan(id, roots, home, tx));
        self.library.scan = Some(cx.spawn(async move |view, cx| {
            while let Ok(update) = rx.recv().await {
                let Ok(true) = view.update(cx, |s, cx| {
                    if !s.library.scanner.current(id) {
                        return false;
                    }
                    s.accept_scan(update, cx);
                    true
                }) else {
                    return;
                };
            }
        }));
        cx.notify();
    }
    fn accept_scan(&mut self, update: Update, cx: &mut Cx) {
        match update {
            Update::Found {
                tracks,
                pending,
                skipped,
            } => {
                let old = self.now().map(|t| t.path.clone());
                let lib = &mut self.library;
                // A complete snapshot can build its alphabet sections immediately.
                lib.busy = pending != 0;
                lib.progress = (0, pending);
                lib.skipped = skipped;
                lib.replace_tracks(tracks);
                lib.filter(&self.c, false);
                lib.count_favorites(&self.c);
                let previous = old.as_ref().and_then(|p| lib.positions.get(p)).copied();
                if old.is_some() && previous.is_none() {
                    self.transport.reset();
                }
                self.transport
                    .queue
                    .retain(|p| lib.positions.contains_key(p));
                self.transport.current = previous
                    .or_else(|| {
                        self.c
                            .recent
                            .iter()
                            .find_map(|p| lib.positions.get(p).copied())
                    })
                    .or_else(|| lib.visible.first().copied())
                    .or_else(|| (!lib.tracks.is_empty()).then_some(0));
                self.art.invalidate();
                self.detail.reset_lyrics();
            }
            Update::Details { rows, done } => {
                let lib = &mut self.library;
                for (idx, details) in rows {
                    if details.unreadable {
                        lib.invalid += 1;
                    }
                    lib.tracks[idx].apply(details);
                }
                lib.progress.0 = done;
                if done < lib.progress.1 && !lib.query.is_empty() {
                    lib.filter(&self.c, false);
                }
            }
            Update::Finished { cached } => {
                if self.library.busy {
                    self.library.busy = false;
                    self.library.filter(&self.c, false);
                }
                if !cached {
                    self.problem("无法保存索引，下次将重新扫描");
                }
                if self.transport.idle() && self.now().is_some_and(|t| t.tags.unreadable) {
                    self.transport.current = self.first_playable().or(self.transport.current);
                }
            }
        }
        cx.notify();
    }
    pub(super) fn pick_folder(&mut self, w: &mut Window, cx: &mut Cx) {
        if let Some(roots) = rfd::FileDialog::new()
            .set_title(tr("选择音乐文件夹"))
            .pick_folders()
        {
            self.add_roots(roots, w, cx);
        }
    }
    pub(super) fn add_roots(&mut self, paths: Vec<PathBuf>, w: &mut Window, cx: &mut Cx) {
        let mut next = self.c.clone();
        let mut changed = false;
        let mut duplicate = None;
        for path in paths {
            match next.add_root(&path) {
                Ok(true) => changed = true,
                Ok(false) => duplicate = crate::storage::normal_path(&path).ok(),
                Err(e) => {
                    self.report(Err(e), "");
                    cx.notify();
                    return;
                }
            }
        }
        if !changed {
            if let Some(p) = duplicate
                && let Some(id) = self.c.roots.iter().position(|r| *r == p)
            {
                self.select_scope(Scope::Folder(id), w, cx);
                self.report(Ok(()), tr("此文件夹已在音乐库中"));
            }
            cx.notify();
            return;
        }
        if self.commit(next) {
            self.select_scope(Scope::All, w, cx);
            self.scan(cx);
        }
        cx.notify();
    }
    pub(super) fn remove_root(&mut self, idx: usize, w: &mut Window, cx: &mut Cx) {
        let Some(path) = self.c.roots.get(idx).cloned() else {
            return;
        };
        ask(
            tr("移除文件夹"),
            tf(
                "从音乐库中移除「{0}」？磁盘上的文件将保留。",
                &[&folder_name(&path)],
            ),
            w,
            cx,
            move |s, w, cx| {
                let mut next = s.c.clone();
                next.roots.retain(|p| *p != path);
                let keep = |p: &Path| next.roots.iter().any(|r| p.starts_with(r));
                next.favorites.retain(|p| keep(p));
                next.recent.retain(|p| keep(p));
                if s.commit(next) {
                    s.select_scope(Scope::All, w, cx);
                    s.scan(cx);
                }
            },
        );
    }
    pub(super) fn select_scope(&mut self, scope: Scope, w: &mut Window, cx: &mut Cx) {
        self.show_page(Page::Library, w, cx);
        let lib = &mut self.library;
        lib.scope = scope;
        lib.query.clear();
        lib.input.update(cx, |state, cx| state.set_value("", w, cx));
        lib.sort = Sort::Folder;
        lib.desc = false;
        lib.filter(&self.c, true);
        self.focus.focus(w, cx);
        cx.notify();
    }
    pub(super) fn sort_by(&mut self, sort: Sort, cx: &mut Cx) {
        let lib = &mut self.library;
        if lib.sort == sort && lib.desc {
            lib.sort = Sort::Folder;
            lib.desc = false;
        } else {
            lib.desc = lib.sort == sort;
            lib.sort = sort;
        }
        lib.filter(&self.c, true);
        cx.notify();
    }
    pub(super) fn locate(&mut self, w: &mut Window, cx: &mut Cx) {
        if let Some(index) = self.transport.current {
            let row = self
                .library
                .visible
                .iter()
                .position(|&v| v == index)
                .or_else(|| {
                    self.select_scope(Scope::All, w, cx);
                    self.library.visible.iter().position(|&v| v == index)
                });
            if let Some(row) = row {
                self.library.dragging = None;
                self.library
                    .scroll
                    .scroll_to_item_strict(row, ScrollStrategy::Center);
            }
        }
        cx.notify();
    }
    pub(super) fn favorite(&mut self, index: usize, cx: &mut Cx) {
        let Some(track) = self.library.tracks.get(index) else {
            return;
        };
        let mut next = self.c.clone();
        next.toggle_favorite(&track.path);
        if self.commit(next) {
            self.library.count_favorites(&self.c);
            if self.library.scope == Scope::Favorites {
                self.library.filter(&self.c, false);
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{Center, Update};
    use crate::storage::{Store, library::Track};
    use gpui_kit::{AppContext, Focusable, TestAppContext, base::Root};

    #[gpui_kit::test]
    fn rescan_rebuilds_sections_once_and_reloads_sidecar_for_unchanged_audio(
        cx: &mut TestAppContext,
    ) {
        let temp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
        let (db, config) = Store::open(temp.path().to_owned()).unwrap();
        let audio = temp.path().join("0.wav");
        std::fs::write(&audio, crate::audio::tests::wav(160)).unwrap();
        let lrc = audio.with_extension("lrc");
        let snapshot = || Update::Found {
            tracks: (0..20)
                .map(|i| {
                    let mut track = Track {
                        path: temp.path().join(format!("{i}.wav")),
                        size: 364,
                        modified: 1,
                        tags: Default::default(),
                        search: String::new(),
                    };
                    track.tags.title = format!("{} {i}", if i < 10 { "A" } else { "B" });
                    track.tags.millis = 10;
                    track
                })
                .collect(),
            pending: 0,
            skipped: 0,
        };
        cx.update(gpui_kit::init);
        let mut subject = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| Center::new(db, config, w, cx));
            subject = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = subject.unwrap();
        for (text, count) in [
            (Some("[00:01]first"), 1),
            (Some("[00:02]second\n[00:03]third"), 2),
            (None, 0),
        ] {
            match text {
                Some(text) => std::fs::write(&lrc, text).unwrap(),
                None => std::fs::remove_file(&lrc).unwrap(),
            }
            view.update(cx, |s, cx| {
                s.library.busy = true;
                s.accept_scan(snapshot(), cx);
                assert!(!s.library.busy);
                assert!(s.library.sections.is_some());
                // A second order() in Finished would clear the active drag.
                s.library.dragging = Some(0);
                s.accept_scan(Update::Finished { cached: true }, cx);
                assert_eq!(s.library.dragging, Some(0));
                assert_eq!(s.detail.line_at(4000), 0);
                assert_eq!(s.now().unwrap().path, audio);
                s.detail.open = true;
            });
            cx.run_until_parked();
            cx.update(|_, cx| assert_eq!(view.read(cx).detail.line_at(4000), count));
        }
        view.update(cx, |s, cx| {
            let mut changed = snapshot();
            let Update::Found { tracks, .. } = &mut changed else {
                unreachable!()
            };
            let replacement = temp.path().join("replacement.wav");
            tracks[0].path = replacement.clone();
            s.accept_scan(changed, cx);
            assert!(!s.library.positions.contains_key(&audio));
            assert_eq!(s.library.positions.get(&replacement), Some(&0));
            assert_eq!(s.now().unwrap().path, replacement);
            s.accept_scan(
                Update::Found {
                    tracks: vec![],
                    pending: 0,
                    skipped: 0,
                },
                cx,
            );
            assert!(s.now().is_none());
            assert!(s.library.sections.is_none());
            assert!(s.library.positions.is_empty());
            assert!(s.library.visible.is_empty());
        });
    }

    #[gpui_kit::test]
    async fn search_enter_returns_focus_to_player(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
        let (db, config) = Store::open(temp.path().to_owned()).unwrap();
        cx.update(gpui_kit::init);
        let mut subject = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| {
                let mut s = Center::new(db, config, w, cx);
                // The missing synthetic file fails before an output device can be opened.
                let path = temp.path().join("demo.wav");
                s.library.positions.insert(path.clone(), 0);
                s.library.tracks.push(Track {
                    path,
                    size: 0,
                    modified: 0,
                    tags: Default::default(),
                    search: "demo".into(),
                });
                s.library.filter(&s.c, true);
                s
            });
            subject = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = subject.unwrap();
        cx.update(|w, _| w.activate_window());
        cx.run_until_parked();
        cx.simulate_keystrokes("ctrl-f");
        cx.simulate_input("demo");
        // The audio worker reports the missing file from its own OS thread.
        cx.executor().allow_parking();
        cx.simulate_keystrokes("enter");
        cx.condition(&view, |s, _| {
            s.transport.current == Some(0) && s.transport.idle()
        })
        .await;
        cx.executor().forbid_parking();
        cx.update(|w, cx| {
            let s = view.read(cx);
            assert_eq!(s.library.query, "demo");
            assert!(s.focus.is_focused(w));
        });
        cx.simulate_keystrokes("ctrl-f");
        cx.update(|w, cx| assert!(view.read(cx).library.input.focus_handle(cx).is_focused(w)));
    }
}
