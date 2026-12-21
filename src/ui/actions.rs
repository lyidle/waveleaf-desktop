//! Commands operate on a particular scan generation. Never let a delayed
//! confirmation or context click refer to the new occupant of an old row.
use super::*;
use crate::{
    domain::queue::Queue,
    storage::{
        self,
        library::Track,
        operations::{self, Operation, Source},
    },
};
use component::input::InputState;
use popup::Item;
use std::{collections::HashSet, path::PathBuf, sync::Arc};
mod files;
mod information;

#[derive(Default)]
pub(super) struct Selection {
    pub active: bool,
    pub selected: HashSet<usize>,
    pub revision: u64,
    pub progress: Option<files::Progress>,
}
impl Selection {
    pub fn working(&self) -> bool {
        self.progress.is_some()
    }
    pub fn reset(&mut self) {
        self.active = false;
        self.selected.clear();
    }
    pub fn toggle(&mut self, id: usize) {
        if !self.selected.insert(id) {
            self.selected.remove(&id);
        }
    }
}
#[derive(Clone, Copy)]
enum MediaAction {
    Play,
    Next,
    Append,
    Save,
    Create,
    Artist,
    Album,
    Reveal,
    Details,
    Remove,
    Move,
    Copy,
    Delete,
}
impl MediaAction {
    fn fields(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Play => ("play", "play", tr("播放")),
            Self::Next => ("next", "list-start", tr("下一首播放")),
            Self::Append => ("append", "list-end", tr("添加到队尾")),
            Self::Save => ("save", "list-plus", tr("收藏到歌单")),
            Self::Create => ("create", "list-music", tr("创建为歌单")),
            Self::Artist => ("artist", "mic-vocal", tr("查看艺术家")),
            Self::Album => ("album", "disc-3", tr("查看专辑")),
            Self::Reveal => ("reveal", "folder-open", tr("打开文件所在目录")),
            Self::Details => ("details", "file-music", tr("查看歌曲信息")),
            Self::Remove => ("remove", "list-minus", tr("从列表移除")),
            Self::Move => ("move", "folder-input", tr("移动到文件夹")),
            Self::Copy => ("copy", "copy", tr("复制到文件夹")),
            Self::Delete => ("delete", "trash", tr("删除文件")),
        }
    }
}
impl Center {
    pub(super) fn play_indices(&mut self, ids: &[usize], shuffle: bool, cx: &mut Cx) {
        let tracks = &self.library.tracks;
        let items = ids
            .iter()
            .filter_map(|&id| tracks.get(id))
            .filter(|t| !t.tags.unreadable)
            .map(|t| t.path.clone())
            .collect::<Vec<_>>();
        if items.is_empty() {
            self.problem("没有可播放的歌曲");
            cx.notify();
            return;
        }
        let path = items[if shuffle {
            fastrand::usize(..items.len())
        } else {
            0
        }]
        .clone();
        let Some(&index) = self.library.positions.get(&path) else {
            return;
        };
        self.transport.queue = Queue::new(items, &path, shuffle);
        self.c.shuffle = shuffle;
        self.c.repeat_one = false;
        self.save();
        self.selection.reset();
        self.start_track(index, 0, false, true, cx);
    }
    fn enqueue(&mut self, ids: &[usize], next: bool, cx: &mut Cx) {
        let items = self.item_paths(ids);
        if self.transport.queue.current().is_none()
            && let Some(now) = self.now()
        {
            self.transport.queue = Queue::new(vec![now.path.clone()], &now.path, false);
        }
        self.transport.queue.insert(items, next);
        self.selection.reset();
        self.report(
            Ok(()),
            if next {
                tr("将于下一首播放")
            } else {
                tr("已加入播放队列")
            },
        );
        cx.notify();
    }
    fn item_paths(&self, ids: &[usize]) -> Vec<PathBuf> {
        ids.iter()
            .filter_map(|&id| self.library.tracks.get(id).map(|t| t.path.clone()))
            .collect()
    }
    pub(super) fn song_menu(&self, id: usize, at: Point<Pixels>, w: &mut Window, cx: &mut Cx) {
        use MediaAction::*;
        self.action_menu(
            at,
            vec![id],
            &[
                Play, Next, Append, Save, Artist, Album, Reveal, Details, Remove,
            ],
            false,
            w,
            cx,
        );
    }
    pub(super) fn group_menu(&self, k: usize, at: Point<Pixels>, w: &mut Window, cx: &mut Cx) {
        use MediaAction::*;
        if let Some(group) = self.library.groups().get(k) {
            self.action_menu(
                at,
                group.items.clone(),
                &[Play, Append, Create, Save],
                true,
                w,
                cx,
            );
        }
    }
    fn action_menu(
        &self,
        at: Point<Pixels>,
        ids: Vec<usize>,
        actions: &[MediaAction],
        group: bool,
        w: &mut Window,
        cx: &mut Cx,
    ) {
        let ids = Rc::new(ids);
        let rev = self.selection.revision;
        let items = actions
            .iter()
            .map(|&cmd| {
                let (id, icon, label) = cmd.fields();
                let label = match cmd {
                    MediaAction::Append if group => tr("添加到播放队列"),
                    MediaAction::Save if group => tr("添加到歌单"),
                    _ => label,
                };
                let ids = ids.clone();
                let owner = cx.weak_entity();
                let mut item = Item::new(format!("menu-{id}"), icon, label, move |w, cx| {
                    let _ = owner.update(cx, |s, cx| {
                        if s.selection.revision == rev {
                            s.apply_action(cmd, &ids, at, w, cx);
                        }
                    });
                });
                if matches!(cmd, MediaAction::Remove) {
                    item = item.separate().danger();
                }
                if matches!(
                    cmd,
                    MediaAction::Artist | MediaAction::Reveal | MediaAction::Create
                ) {
                    item = item.separate();
                }
                if matches!(cmd, MediaAction::Next) {
                    item = item.hint(tr("优先"));
                }
                item
            })
            .collect();
        popup::open(at, items, self.i.menu(), w, cx);
    }
    fn apply_action(
        &mut self,
        cmd: MediaAction,
        ids: &[usize],
        at: Point<Pixels>,
        w: &mut Window,
        cx: &mut Cx,
    ) {
        let Some(&id) = ids.first() else {
            return;
        };
        let Some(track) = self.library.tracks.get(id) else {
            return;
        };
        match cmd {
            MediaAction::Play
                if ids.len() == 1 && !self.selection.active && !self.library.scope.group_list() =>
            {
                self.play_in_view(id, cx)
            }
            MediaAction::Play => self.play_indices(ids, false, cx),
            MediaAction::Next | MediaAction::Append => {
                self.enqueue(ids, matches!(cmd, MediaAction::Next), cx)
            }
            MediaAction::Save => self.playlist_menu(self.item_paths(ids), at, w, cx),
            MediaAction::Create => self.create_playlist(self.item_paths(ids), w, cx),
            MediaAction::Artist => self.artist_menu(track, at, w, cx),
            MediaAction::Album => {
                if let Some(&n) = self
                    .library
                    .album_ids
                    .get(&library::collections::album_id(track))
                {
                    self.select_scope(Scope::Album(n), w, cx);
                }
            }
            MediaAction::Reveal => cx.reveal_path(&track.path),
            MediaAction::Details => self.information(id, w, cx),
            MediaAction::Remove => self.remove_items(ids, w, cx),
            _ => self.file_action(cmd, ids, w, cx),
        }
    }
    fn artist_menu(&self, t: &Track, at: Point<Pixels>, w: &mut Window, cx: &mut Cx) {
        let mut artists = Vec::new();
        for name in library::collections::artists(t) {
            let key = name.to_lowercase();
            let owner = cx.weak_entity();
            let item = Item::new(
                format!("artist-{}", artists.len()),
                "mic-vocal",
                if name.is_empty() {
                    tr("未知艺术家")
                } else {
                    name
                }
                .to_owned(),
                move |w, cx| {
                    let _ = owner.update(cx, |s, cx| {
                        if let Some(&k) = s.library.artist_ids.get(&key) {
                            s.select_scope(Scope::Artist(k), w, cx)
                        }
                    });
                },
            );
            artists.push(item);
        }
        if artists.len() == 1 {
            let key = library::collections::artists(t)[0].to_lowercase();
            let owner = cx.weak_entity();
            w.defer(cx, move |w, cx| {
                let _ = owner.update(cx, |s, cx| {
                    if let Some(&k) = s.library.artist_ids.get(&key) {
                        s.select_scope(Scope::Artist(k), w, cx)
                    }
                });
            });
        } else {
            popup::open(at, artists, self.i.menu(), w, cx);
        }
    }
    fn playlist_menu(&self, paths: Vec<PathBuf>, at: Point<Pixels>, w: &mut Window, cx: &mut Cx) {
        let paths = Rc::new(paths);
        let owner = cx.weak_entity();
        let create = paths.clone();
        let mut items = vec![Item::new(
            "new-playlist",
            "plus",
            tr("新建歌单"),
            move |w, cx| {
                let _ = owner.update(cx, |s, cx| s.create_playlist((*create).clone(), w, cx));
            },
        )];
        for (n, p) in self.c.catalog.playlists.iter().enumerate() {
            let owner = cx.weak_entity();
            let paths = paths.clone();
            let name = p.name.clone();
            let item = Item::new(
                format!("playlist-{n}"),
                "list-music",
                name.clone(),
                move |_, cx| {
                    let _ = owner.update(cx, |s, cx| {
                        let mut next = s.c.clone();
                        if let Some(list) =
                            next.catalog.playlists.iter_mut().find(|v| v.name == name)
                        {
                            list.append((*paths).clone());
                            if s.commit(next) {
                                s.library.filter(&s.c, false);
                                s.selection.reset();
                                s.report(Ok(()), tr("已添加到歌单"));
                            }
                            cx.notify();
                        }
                    });
                },
            );
            items.push(item);
        }
        popup::open(at, items, self.i.menu(), w, cx);
    }
    pub(super) fn create_playlist(&self, paths: Vec<PathBuf>, w: &mut Window, cx: &mut Cx) {
        let owner = cx.weak_entity();
        let input = cx.new(|cx| InputState::new(w, cx).placeholder(tr("歌单名称")));
        let paths = Rc::new(paths);
        w.open_alert_dialog(cx, move |dialog, _, _| {
            let owner = owner.clone();
            let paths = paths.clone();
            let input = input.clone();
            dialog
                .confirm()
                .title(tr("新建歌单"))
                .description(crate::ui::popup::field(&input).aria_label(tr("歌单名称")))
                .ok_text(tr("创建"))
                .cancel_text(tr("取消"))
                .on_ok(move |_, _, cx| {
                    let name = input.read(cx).value().to_string();
                    owner
                        .update(cx, |s, cx| {
                            let mut cfg = s.c.clone();
                            match cfg.catalog.create(&name, (*paths).clone()) {
                                Ok(_) if s.commit(cfg) => {
                                    s.report(Ok(()), tr("已创建歌单"));
                                    s.selection.reset();
                                    cx.notify();
                                    true
                                }
                                Ok(_) => {
                                    cx.notify();
                                    false
                                }
                                Err(e) => {
                                    s.report(Err(e), "");
                                    cx.notify();
                                    false
                                }
                            }
                        })
                        .unwrap_or(false)
                })
        });
    }
    pub(super) fn remove_playlist(&self, k: usize, w: &mut Window, cx: &mut Cx) {
        let Some(p) = self.c.catalog.playlists.get(k) else {
            return;
        };
        let name = p.name.clone();
        ask(
            tr("删除歌单"),
            tf("删除歌单「{0}」？音乐文件将保留。", &[&name]),
            w,
            cx,
            move |s, w, cx| {
                let mut cfg = s.c.clone();
                if cfg.catalog.playlists.get(k).is_none_or(|p| p.name != name) {
                    return;
                }
                let list = cfg.catalog.playlists.remove(k);
                cfg.catalog.orders.remove(&list.key());
                cfg.catalog.rules.remove(&list.key());
                if s.commit(cfg) {
                    s.select_scope(Scope::All, w, cx);
                }
            },
        );
    }
    fn ordered_selection(&self) -> Vec<usize> {
        self.library
            .visible
            .iter()
            .filter(|n| self.selection.selected.contains(n))
            .copied()
            .collect()
    }
    pub(super) fn batch_toolbar(&self, cx: &mut Cx) -> Div {
        let i = self.i;
        let n = self.selection.selected.len();
        let all = n == self.library.visible.len();
        let mut bar = row()
            .h(px(38.))
            .gap(px(6.))
            .w_full()
            .flex_shrink_0()
            .child(
                action(
                    "batch-all",
                    if all {
                        tr("取消全选")
                    } else {
                        tr("全选")
                    },
                    "check-check",
                    i.accent,
                    i.ink,
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    if all {
                        s.selection.selected.clear();
                    } else {
                        s.selection.selected = s.library.visible.iter().copied().collect();
                    }
                    cx.notify();
                })),
            )
            .child(text(tf("已选 {0} 首", &[&n]), 13., i.sub))
            .child(grow());
        for cmd in [
            MediaAction::Play,
            MediaAction::Append,
            MediaAction::Save,
            MediaAction::Copy,
            MediaAction::Move,
            MediaAction::Remove,
            MediaAction::Delete,
        ] {
            let (id, icon, label) = cmd.fields();
            let mut control = icon_button(
                format!("batch-{id}"),
                icon,
                16.,
                label,
                i.sub,
                if matches!(cmd, MediaAction::Delete) {
                    i.red
                } else {
                    i.accent
                },
            );
            if n == 0 || self.selection.working() {
                control = control.opacity(0.38).cursor_default();
            } else {
                control = control.on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
                    let ids = s.ordered_selection();
                    s.apply_action(cmd, &ids, e.position(), w, cx);
                }));
            }
            bar = bar.child(control);
        }
        bar.child(div().w(px(1.)).h(px(16.)).bg(rgb(i.border)).mx(px(4.)))
            .child(
                icon_button("batch-exit", "x", 16., tr("退出批量操作"), i.ink, i.accent).on_click(
                    cx.listener(|s, _, _, cx| {
                        s.selection.reset();
                        cx.notify();
                    }),
                ),
            )
    }
}
