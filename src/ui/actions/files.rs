use super::*;
use crate::domain::catalog::remap;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
pub(in crate::ui) struct Progress {
    total: usize,
    done: usize,
    cancel: Arc<AtomicBool>,
}
enum Update {
    Progress(usize),
    Complete(operations::Outcome),
}

impl Center {
    pub(in crate::ui) fn file_progress(&self, cx: &Cx) -> Div {
        let Some(job) = &self.selection.progress else {
            return div();
        };
        let i = self.i;
        let pending = job.cancel.load(Ordering::Acquire);
        let cancel = job.cancel.clone();
        let mut bar = row()
            .h(px(40.))
            .px(px(18.))
            .gap(px(12.))
            .flex_shrink_0()
            .bg(rgb(i.tint))
            .child(glyph("files", 15., i.accent))
            .child(text(
                if pending {
                    tr("完成当前文件后停止")
                } else {
                    tr("正在处理音乐文件…")
                },
                13.,
                i.ink,
            ))
            .child(
                div()
                    .flex_1()
                    .bg(rgb(i.border))
                    .h(px(4.))
                    .rounded_full()
                    .child(
                        div()
                            .bg(rgb(i.accent))
                            .h_full()
                            .w(relative(job.done as f32 / job.total as f32))
                            .rounded_full(),
                    ),
            )
            .child(text(format!("{} / {}", job.done, job.total), 13., i.sub));
        if !pending {
            bar = bar.child(
                action("stop-batch", tr("取消"), "x", i.sub, i.red).on_click(cx.listener(
                    move |_, _, _, cx| {
                        cancel.store(true, Ordering::Release);
                        cx.notify()
                    },
                )),
            );
        }
        bar
    }
    pub(in crate::ui) fn defer_during_batch(&mut self, cx: &mut Cx) -> bool {
        if !self.selection.working() {
            return false;
        }
        self.report(Ok(()), tr("请等待文件操作完成，或先取消任务"));
        cx.notify();
        true
    }
    pub(super) fn remove_items(&self, ids: &[usize], w: &mut Window, cx: &mut Cx) {
        let scope = self.library.scope;
        let paths: HashSet<_> = self.item_paths(ids).into_iter().collect();
        let count = paths.len();
        let message = match scope {
            Scope::Favorites | Scope::Recent | Scope::Playlist(_) => {
                tf("从当前列表移除 {0} 首歌曲？音乐文件将保留。", &[&count])
            }
            _ => tf(
                "从音乐库隐藏 {0} 首歌曲？文件保留，可在存储与迁移中恢复。",
                &[&count],
            ),
        };
        ask(tr("从列表移除"), message, w, cx, move |s, _, cx| {
            let mut next = s.c.clone();
            match scope {
                Scope::Favorites => next.favorites.retain(|p| !paths.contains(p)),
                Scope::Recent => next.recent.retain(|p| !paths.contains(p)),
                Scope::Playlist(k) => {
                    if let Some(p) = next.catalog.playlists.get_mut(k) {
                        p.tracks.retain(|p| !paths.contains(p));
                    }
                }
                _ => next.catalog.excluded.extend(paths.iter().cloned()),
            }
            if s.commit(next) {
                s.selection.reset();
                s.library.rebuild_collections(&s.c);
                s.library.filter(&s.c, false);
                s.report(Ok(()), tr("已从列表移除，音乐文件保留"));
                cx.notify();
            }
        });
    }
    pub(super) fn file_action(
        &mut self,
        action: MediaAction,
        ids: &[usize],
        w: &mut Window,
        cx: &mut Cx,
    ) {
        if self.selection.working() || self.library.busy {
            return;
        }
        let sources: Vec<_> = ids
            .iter()
            .filter_map(|&id| self.library.tracks.get(id).map(Source::from))
            .collect();
        if sources.is_empty() {
            return;
        }
        if matches!(action, MediaAction::Move | MediaAction::Copy) {
            crate::ui::picker::Picker::folder(action.fields().2).pick(
                w,
                cx,
                move |s, folder, w, cx| s.confirm_files(action, sources, Some(folder), w, cx),
            );
        } else {
            self.confirm_files(action, sources, None, w, cx);
        }
    }
    fn confirm_files(
        &mut self,
        action: MediaAction,
        sources: Vec<Source>,
        folder: Option<std::path::PathBuf>,
        w: &mut Window,
        cx: &mut Cx,
    ) {
        let (_, _, label) = action.fields();
        let files = sources
            .iter()
            .take(3)
            .map(|s| s.path.file_name().unwrap_or_default().to_string_lossy())
            .collect::<Vec<_>>()
            .join("\n");
        let n = sources.len();
        let (operation, prompt) = match action {
            MediaAction::Copy | MediaAction::Move => {
                let Some(folder) = folder else {
                    return;
                };
                let folder = match storage::normal_path(&folder) {
                    Ok(p) if p.is_dir() && p.to_str().is_some() => p,
                    _ => {
                        self.problem("请选择可访问的音乐文件夹");
                        cx.notify();
                        return;
                    }
                };
                let mut prompt = tf(
                    "将 {0} 个音频文件放入 {1}，跳过同名文件。",
                    &[&n, &folder.display()],
                );
                let op = if matches!(action, MediaAction::Move) {
                    if !self.c.roots.iter().any(|p| folder.starts_with(p)) {
                        prompt.push('\n');
                        prompt.push_str(tr("将目标文件夹加入音乐库。"));
                    }
                    prompt.push('\n');
                    prompt.push_str(tr("移动成功后移除源音频文件，单独的歌词和封面保留在原处。"));
                    Operation::Move(folder)
                } else {
                    Operation::Copy(folder)
                };
                (op, prompt)
            }
            MediaAction::Delete => (
                Operation::Recycle,
                tf(
                    "将 {0} 个音频文件移到系统回收站？此操作会影响磁盘上的文件。",
                    &[&n],
                ),
            ),
            _ => return,
        };
        ask(
            label,
            format!("{prompt}\n\n{files}{}", if n > 3 { "\n…" } else { "" }),
            w,
            cx,
            move |s, _, cx| {
                s.start_batch(operation.clone(), sources.clone(), cx);
            },
        );
    }
    fn start_batch(&mut self, operation: Operation, sources: Vec<Source>, cx: &mut Cx) {
        if self.selection.working() || self.library.busy {
            return;
        }
        let roots = self.c.roots.clone();
        let (tx, rx) = async_channel::bounded(2);
        let total = sources.len();
        let cancel = Arc::new(AtomicBool::new(false));
        let requested = cancel.clone();
        // The system recycle service needs a dedicated COM apartment on Windows.
        if let Err(e) = std::thread::Builder::new()
            .name("library-files".into())
            .spawn(move || {
                let mut last = Instant::now();
                let outcome = operations::run(operation, sources, roots, |done| {
                    if last.elapsed() >= Duration::from_millis(90) {
                        let _ = tx.try_send(Update::Progress(done));
                        last = Instant::now();
                    }
                    !tx.is_closed() && !requested.load(Ordering::Acquire)
                });
                let _ = tx.send_blocking(Update::Complete(outcome));
            })
        {
            self.report(Err(e.into()), "");
            cx.notify();
            return;
        }
        self.selection.reset();
        self.selection.progress = Some(Progress {
            total,
            done: 0,
            cancel,
        });
        self.notice = None;
        cx.notify();
        cx.spawn(async move |view, cx| {
            loop {
                let update = rx.recv().await;
                let more = matches!(update, Ok(Update::Progress(_)));
                let changed = view.update(cx, |s, cx| {
                    match update {
                        Ok(Update::Progress(n)) => {
                            if let Some(progress) = &mut s.selection.progress {
                                progress.done = n
                            }
                        }
                        Ok(Update::Complete(outcome)) => {
                            s.selection.progress = None;
                            s.complete_batch(outcome, cx);
                        }
                        Err(_) => {
                            s.selection.progress = None;
                            s.scan(cx);
                            s.failed(
                                storage::diagnostics::Event::Error,
                                tr("操作未完成，请重试").into(),
                            );
                        }
                    }
                    cx.notify();
                });
                if !more || changed.is_err() {
                    break;
                }
            }
        })
        .detach();
    }
    fn complete_batch(&mut self, result: operations::Outcome, cx: &mut Cx) {
        let count = result.done();
        if count > 0 {
            let mut next = self.c.clone();
            let deleted = &result.deleted;
            let moved = &result.moved;
            next.catalog.forget(deleted);
            next.catalog.relocate(moved);
            next.recent.retain(|p| !deleted.contains(p));
            remap(&mut next.recent, moved);
            next.favorites = next
                .favorites
                .into_iter()
                .filter(|p| !deleted.contains(p))
                .map(|p| moved.get(&p).cloned().unwrap_or(p))
                .collect();
            if !moved.is_empty() {
                Arc::make_mut(&mut next.listening).move_tracks(moved);
                if let Some(parent) = moved.values().next().and_then(|p| p.parent())
                    && !next.roots.iter().any(|r| parent.starts_with(r))
                {
                    next.roots.push(parent.to_owned());
                }
            }
            self.transport.queue.retain(|p| !deleted.contains(p));
            self.transport.queue.move_paths(moved);
            if let Some(idx) = self.transport.current
                && let Some(t) = self.library.tracks.get_mut(idx)
            {
                if deleted.contains(&t.path) {
                    let remaining = std::mem::take(&mut self.transport.queue);
                    self.transport.reset();
                    self.transport.current = remaining
                        .current()
                        .and_then(|p| self.library.positions.get(p).copied());
                    self.transport.queue = remaining;
                } else if let Some(new) = moved.get(&t.path) {
                    t.path.clone_from(new);
                }
            }
            // The filesystem has already changed. Keep reference updates in
            // memory even if saving needs to be retried on the next commit.
            let saved = self.db.save(&next);
            self.c = next;
            self.scan(cx);
            if let Err(error) = saved {
                self.report(Err(error), "");
                return;
            }
        }
        let failures = result.errors.len();
        let mut message = tf("完成 {0} 项", &[&count]);
        if result.skipped > 0 {
            message.push_str(&tf("，已取消 {0} 项", &[&result.skipped]));
        }
        if let Some((path, why)) = result.errors.first() {
            message.push_str(&tf(
                "，失败 {0} 项 · {1} · {2}",
                &[&failures, &path.display(), why],
            ));
        }
        if failures > 0 {
            self.failed(storage::diagnostics::Event::Error, message);
        } else {
            self.report(Ok(()), &message);
        }
    }
}
