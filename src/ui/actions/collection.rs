//! Browse a collection without navigating the library or borrowing its scroll state.
use super::*;
use gpui_kit::component::dialog::DialogEntrance;

#[cfg(all(test, debug_assertions))]
mod tests;

const ROW_HEIGHT: f32 = 56.;

#[derive(Clone)]
enum Collection {
    Artist(String),
    Album(String),
}

impl Collection {
    fn resolve(&self, lib: &Library) -> Option<(Scope, usize)> {
        match self {
            Self::Artist(key) => Some((Scope::Artists, *lib.artist_ids.get(key)?)),
            Self::Album(key) => Some((Scope::Albums, *lib.album_ids.get(key)?)),
        }
    }

    fn open(&self, name: &str, w: &mut Window, cx: &mut Cx) {
        let owner = cx.entity();
        let panel = cx.new(|cx| {
            cx.observe(&owner, |_, _, cx| cx.notify()).detach();
            Panel {
                owner: owner.downgrade(),
                collection: self.clone(),
                name: name.to_owned(),
                revision: None,
                ids: Rc::default(),
                scroll: UniformListScrollHandle::new(),
            }
        });
        w.open_dialog(cx, move |d, w, _| {
            d.entrance(DialogEntrance::Fade)
                .centered()
                .width((w.viewport_size().width - px(48.)).min(px(670.)))
                .p_0()
                .close_button(false)
                .child(panel.clone())
        });
    }
}

pub(super) fn album(track: &Track, w: &mut Window, cx: &mut Cx) {
    let name = if track.tags.album.is_empty() {
        tr("未知专辑")
    } else {
        &track.tags.album
    };
    Collection::Album(library::collections::album_id(track)).open(name, w, cx);
}

pub(super) fn artist_menu(t: &Track, at: Point<Pixels>, w: &mut Window, cx: &mut Cx, i: Ink) {
    let names = library::collections::artists(t);
    let mut items = Vec::new();
    for &name in &names {
        let artist = Collection::Artist(name.to_lowercase());
        let label = if name.is_empty() {
            tr("未知艺术家")
        } else {
            name
        };
        if names.len() == 1 {
            return artist.open(label, w, cx);
        }
        let owner = cx.weak_entity();
        let label = label.to_owned();
        items.push(Item::new(
            format!("artist-{}", items.len()),
            "mic-vocal",
            label.clone(),
            move |w, cx| {
                let _ = owner.update(cx, |_, cx| artist.open(&label, w, cx));
            },
        ));
    }
    popup::open(at, items, i.menu(), w, cx);
}

struct Panel {
    owner: WeakEntity<Center>,
    collection: Collection,
    name: String,
    revision: Option<u64>,
    ids: Rc<Vec<usize>>,
    scroll: UniformListScrollHandle,
}

#[derive(Clone, Copy)]
enum Command {
    Play(usize),
    PlayAll,
    Append(usize),
    AppendAll,
}

fn queue_at(s: &Center, ids: &[usize], id: usize) -> Queue {
    Queue::new(
        s.item_paths(ids),
        &s.library.tracks[id].path,
        s.c.play_mode.shuffled(),
    )
}

impl Panel {
    fn refresh(&mut self, s: &mut Center) {
        // Metadata batches can change group membership without changing track
        // indices. Wait for rebuild_collections at the end of the scan.
        let revision = (!s.library.busy).then_some(s.selection.revision);
        if self.revision == revision {
            return;
        }
        self.revision = revision;
        self.ids = Rc::default();
        if revision.is_some()
            && let Some((parent, index)) = self.collection.resolve(&s.library)
        {
            // group_tracks reads its card type from scope. Limit the substitution
            // to this synchronous sort, before any layout, filter or notification.
            let previous = std::mem::replace(&mut s.library.scope, parent);
            let ids = s.library.group_tracks(index, &s.c);
            s.library.scope = previous;
            self.ids = Rc::new(ids);
        }
    }

    fn control(&self, command: Command) -> impl Fn(&ClickEvent, &mut Window, &mut App) + use<> {
        let ids = self.ids.clone();
        let revision = self.revision;
        let owner = self.owner.clone();
        move |_, _, cx| {
            let _ = owner.update(cx, |s, cx| {
                if s.library.busy || Some(s.selection.revision) != revision {
                    return;
                }
                match command {
                    Command::Play(id) => {
                        // A direct play retries an unreadable file and starts in
                        // this collection, even if the main search excludes it.
                        s.transport.queue = queue_at(s, &ids, id);
                        s.start_track(id, 0, false, true, cx);
                    }
                    Command::PlayAll => s.play_indices(&ids, false, cx),
                    Command::Append(id) => s.enqueue(&[id], false, cx),
                    Command::AppendAll => s.enqueue(&ids, false, cx),
                }
            });
        }
    }

    fn song(&self, s: &Center, position: usize) -> Div {
        let i = s.i;
        let id = self.ids[position];
        let tags = &s.library.tracks[id].tags;
        let current = s.transport.current == Some(id);
        let fg = if current { i.accent } else { i.ink };
        let subtitle: &str = match self.collection {
            Collection::Artist(_) if tags.album.is_empty() => tr("未知专辑"),
            Collection::Artist(_) => &tags.album,
            Collection::Album(_) if tags.artist.is_empty() => tr("未知艺术家"),
            Collection::Album(_) => &tags.artist,
        };
        let mut number = row().w(px(36.)).justify_center().flex_shrink_0();
        number = if tags.unreadable {
            number.child(glyph("circle-alert", 15., i.orange))
        } else if current && s.transport.playing() {
            number.child(glyph("audio-lines", 16., i.accent))
        } else {
            number.child(text((position + 1).to_string(), 12., i.sub))
        };
        row().h(px(ROW_HEIGHT)).w_full().child(
            row()
                .control(format!("related-song-{id}"))
                .size_full()
                .gap(px(8.))
                .rounded(px(8.))
                .px(px(6.))
                .bg(rgb(if current { i.tint } else { i.card }))
                .hover(move |v| v.bg(rgb(blend(i.card, i.accent, 8))))
                .child(number)
                .child(
                    col()
                        .min_w_0()
                        .flex_1()
                        .child(title(tags.title.clone(), 15., fg).truncate())
                        .child(text(subtitle.to_owned(), 13., i.sub).truncate()),
                )
                .child(text(
                    if tags.millis == 0 {
                        "–:––".to_owned()
                    } else {
                        clock(tags.millis)
                    },
                    13.,
                    i.sub,
                ))
                .child(
                    icon_button(
                        format!("related-play-{id}"),
                        "play",
                        16.,
                        tr("播放"),
                        fg,
                        i.accent,
                    )
                    .on_click(self.control(Command::Play(id))),
                )
                .child(
                    icon_button(
                        format!("related-append-{id}"),
                        "list-end",
                        16.,
                        tr("添加到队尾"),
                        i.sub,
                        i.accent,
                    )
                    .on_click(self.control(Command::Append(id))),
                ),
        )
    }
}

impl Render for Panel {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div();
        };
        owner.update(cx, |s, _| self.refresh(s));
        let s = owner.read(cx);
        let i = s.i;
        let count = self.ids.len();
        let songs = match count {
            1 => tr("1 首").to_owned(),
            _ => tf("{0} 首", &[&count]),
        };
        let (icon, subtitle) = match &self.collection {
            Collection::Album(key) => {
                let artist = s
                    .library
                    .album_ids
                    .get(key)
                    .and_then(|&id| s.library.albums.get(id))
                    .map(|group| group.artist.as_str())
                    .filter(|name| !name.is_empty());
                (
                    "disc-3",
                    artist.map_or_else(|| songs.clone(), |name| format!("{name} · {songs}")),
                )
            }
            Collection::Artist(_) => ("mic-vocal", songs),
        };
        let mut header = row()
            .w_full()
            .gap(px(10.))
            .child(
                row()
                    .size(px(46.))
                    .flex_shrink_0()
                    .bg(rgb(i.tint))
                    .rounded(px(10.))
                    .justify_center()
                    .child(glyph(icon, 23., i.accent)),
            )
            .child(
                col()
                    .min_w_0()
                    .flex_1()
                    .child(title(self.name.clone(), 18., i.ink).truncate())
                    .child(text(subtitle, 13., i.sub).truncate()),
            );
        if count > 0 {
            header = header
                .child(
                    action("related-play-all", tr("播放全部"), "play", i.accent, i.ink)
                        .on_click(self.control(Command::PlayAll)),
                )
                .child(
                    action(
                        "related-append-all",
                        tr("添加到播放队列"),
                        "list-end",
                        i.ink,
                        i.accent,
                    )
                    .on_click(self.control(Command::AppendAll)),
                );
        }
        let body = col()
            .w_full()
            .gap(px(12.))
            .p(px(18.))
            .child(
                header.child(
                    icon_button("related-close", "x", 17., tr("关闭窗口"), i.sub, i.ink)
                        .on_click(|_, w, cx| w.close_dialog(cx)),
                ),
            )
            .child(div().w_full().h(px(1.)).bg(rgb(i.border)));
        if count == 0 {
            let message = if s.library.busy {
                tr("扫描中…")
            } else {
                tr("没有匹配的歌曲")
            };
            return body.child(
                row()
                    .h(px(92.))
                    .justify_center()
                    .child(text(message, 14., i.sub)),
            );
        }
        let panel = cx.entity();
        let list = uniform_list("related-list", count, move |range, _, cx| {
            let p = panel.read(cx);
            let s = owner.read(cx);
            if s.library.busy || p.revision != Some(s.selection.revision) {
                return Vec::new();
            }
            range.map(|n| p.song(s, n)).collect::<Vec<_>>()
        })
        .track_scroll(&self.scroll)
        .size_full();
        let height = px(count as f32 * ROW_HEIGHT)
            .min((w.viewport_size().height - px(180.)).clamp(px(112.), px(504.)));
        body.child(with_bar(
            col()
                .relative()
                .w_full()
                .h(height)
                .overflow_hidden()
                .pr(px(RAIL))
                .child(list),
            "related-scroll",
            &self.scroll,
            i,
        ))
    }
}
