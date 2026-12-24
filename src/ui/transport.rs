use super::*;
use crate::{
    audio::{Audio, Event, State},
    domain::queue::Queue,
    storage::{diagnostics, library::Track},
};
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Phase {
    Idle,
    Loading { paused: bool },
    Playing,
    Paused,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Drag {
    Seek,
    Volume,
}

// Only the chosen level is saved. Mute and the last audible level are session state.
struct Volume {
    last_nonzero: u8,
    muted: bool,
}
impl Default for Volume {
    fn default() -> Self {
        Self {
            last_nonzero: Config::DEFAULT_VOLUME,
            muted: false,
        }
    }
}
impl Volume {
    fn audible(&self, level: u8) -> u8 {
        if self.muted { 0 } else { level }
    }
    fn set(&mut self, level: &mut u8, next: u8) {
        if *level > 0 {
            self.last_nonzero = *level;
        }
        *level = next.min(100);
        self.muted = false;
    }
    fn toggle(&mut self, level: &mut u8) {
        if *level == 0 {
            *level = self.last_nonzero;
            self.muted = false;
        } else {
            self.muted = !self.muted;
        }
    }
}

impl Phase {
    fn wants_playback(self) -> bool {
        matches!(self, Self::Playing | Self::Loading { paused: false })
    }
}

pub(super) struct Transport {
    // Cancel reception before dropping the command sender. A detached
    // receiver could be woken by the worker after the last window closed.
    _events: Task<()>,
    pub(super) audio: Audio,
    pub(super) device_unique: bool,
    pub devices: Option<crate::audio::Devices>,
    pub device_name: String,
    pub output_rate: u32,
    pub output_channels: u16,
    pub output_format: Option<rodio::cpal::SampleFormat>,
    pub system_muted: bool,
    pub(super) request: u64,
    pub queue: Queue,
    pub current: Option<usize>,
    pub phase: Phase,
    pub position: u64,
    duration: u64,
    pub drag: Option<Drag>,
    pub target: u64,
    pub seek_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub volume_bounds: Rc<Cell<Bounds<Pixels>>>,
    volume: Volume,
    remember: bool,
    count_next: bool,
    pub unsaved: u64,
}
impl Transport {
    pub fn new(output: String, cx: &mut Cx) -> Self {
        let (audio, rx) = Audio::new(output);
        let events = cx.spawn(async move |view, cx| {
            while let Ok(event) = rx.recv().await {
                if view.update(cx, |s, cx| s.on_audio(event, cx)).is_err() {
                    break;
                }
            }
        });
        Self {
            _events: events,
            audio,
            devices: None,
            device_name: String::new(),
            device_unique: false,
            output_rate: 0,
            output_channels: 0,
            output_format: None,
            system_muted: false,
            request: 0,
            queue: Queue::default(),
            current: None,
            phase: Phase::Idle,
            position: 0,
            duration: 0,
            drag: None,
            target: 0,
            seek_bounds: Default::default(),
            volume_bounds: Default::default(),
            volume: Volume::default(),
            remember: false,
            count_next: false,
            unsaved: 0,
        }
    }
    pub fn refresh_devices(&self) {
        self.audio.devices();
    }
    pub fn select_device(&self, name: String) {
        self.audio.select(name);
    }
    pub fn idle(&self) -> bool {
        self.phase == Phase::Idle
    }
    pub fn reset(&mut self) {
        self.request = self.audio.stop();
        self.current = None;
        self.device_name.clear();
        self.system_muted = false;
        self.queue = Queue::default();
        self.count_next = false;
        self.remember = false;
        self.phase = Phase::Idle;
        self.position = 0;
        self.duration = 0;
        self.drag = None;
    }
    pub fn playing(&self) -> bool {
        self.phase.wants_playback()
    }
}
impl Center {
    pub(super) fn now(&self) -> Option<&Track> {
        self.transport
            .current
            .and_then(|idx| self.library.tracks.get(idx))
    }
    pub(super) fn duration(&self) -> u64 {
        if let Some(track) = self.now().filter(|t| t.tags.partial) {
            track.tags.millis
        } else if self.transport.duration > 0 {
            self.transport.duration
        } else {
            self.now().map_or(0, |t| t.tags.millis)
        }
    }
    pub(super) fn first_playable(&self) -> Option<usize> {
        self.library
            .visible
            .iter()
            .copied()
            .find(|&idx| !self.library.tracks[idx].tags.unreadable)
    }
    fn make_queue(&mut self, index: usize) {
        let lib = &self.library;
        let path = &lib.tracks[index].path;
        let list = if lib.visible.contains(&index) {
            lib.visible
                .iter()
                .map(|&idx| lib.tracks[idx].path.clone())
                .collect()
        } else {
            lib.tracks.iter().map(|t| t.path.clone()).collect()
        };
        self.transport.queue = Queue::new(list, path, self.c.play_mode.shuffled());
    }
    pub(super) fn play_in_view(&mut self, index: usize, cx: &mut Cx) {
        // A direct click retries the actual decoder, even after a failed scan.
        if index >= self.library.tracks.len() {
            return;
        }
        self.make_queue(index);
        self.start_track(index, 0, false, true, cx);
    }
    pub(super) fn start_track(
        &mut self,
        index: usize,
        offset: u64,
        paused: bool,
        remember: bool,
        cx: &mut Cx,
    ) {
        self.notice = None;
        let volume = self.volume();
        let t = &mut self.transport;
        let continuing = t.current == Some(index) && !t.idle();
        t.current = Some(index);
        t.position = offset;
        if !continuing {
            t.duration = 0;
        }
        t.phase = Phase::Loading { paused };
        t.drag = None;
        t.remember = remember || continuing && t.remember;
        t.count_next = remember || continuing && t.count_next;
        t.request = t.audio.load(
            self.library.tracks[index].path.clone(),
            offset,
            paused,
            volume,
        );
        cx.notify();
    }
    pub(super) fn toggle_play(&mut self, cx: &mut Cx) {
        let Some(index) = self.transport.current else {
            return;
        };
        match self.transport.phase {
            Phase::Idle
                if self.transport.queue.current() == Some(&self.library.tracks[index].path) =>
            {
                self.start_track(index, 0, false, true, cx)
            }
            Phase::Idle => self.play_in_view(index, cx),
            Phase::Loading { paused: false } | Phase::Playing => {
                self.transport.audio.pause(true);
                self.transport.phase = Phase::Paused;
            }
            Phase::Loading { paused: true } | Phase::Paused => {
                self.transport.audio.pause(false);
                self.transport.phase = Phase::Playing;
            }
        }
        cx.notify();
    }
    pub(super) fn skip(&mut self, back: bool, automatic: bool, cx: &mut Cx) {
        let Some(index) = self.transport.current else {
            return;
        };
        if self.transport.queue.current().is_none() {
            self.make_queue(index);
        }
        use crate::domain::queue::PlayMode;
        let mode = if automatic {
            self.c.play_mode
        } else {
            PlayMode::RepeatAll
        };
        let lib = &self.library;
        let next = self
            .transport
            .queue
            .advance(back, mode, |p| {
                lib.positions
                    .get(p)
                    .is_some_and(|&idx| !lib.tracks[idx].tags.unreadable)
            })
            .and_then(|p| lib.positions.get(p))
            .copied();
        if let Some(idx) = next {
            self.start_track(idx, 0, false, true, cx);
            if let Some(row) = self.library.visible.iter().position(|&n| n == idx) {
                self.library
                    .scroll
                    .scroll_to_item(row, ScrollStrategy::Nearest);
            }
        } else {
            self.transport.phase = Phase::Idle;
            if mode == PlayMode::Sequential {
                self.transport.position = self.duration();
            } else {
                self.problem("没有可播放的歌曲");
            }
            cx.notify();
        }
    }
    fn listened(&mut self, delta: u64) {
        let t = &mut self.transport;
        if delta == 0 {
            return;
        }
        if let Some(track) = t.current.and_then(|idx| self.library.tracks.get(idx)) {
            let first = std::mem::take(&mut t.count_next);
            std::sync::Arc::make_mut(&mut self.c.listening).add(&track.path, delta, first);
            t.unsaved = t.unsaved.saturating_add(delta);
            if t.unsaved >= 20000 {
                t.unsaved = 0;
                self.save();
            }
        }
    }
    pub(super) fn output_key(&self) -> (&str, bool) {
        let t = &self.transport;
        if !t.device_name.is_empty() {
            return (&t.device_name, t.device_unique);
        }
        if let Some(devices) = &t.devices {
            let name = if self.c.output.is_empty() {
                &devices.default
            } else {
                &self.c.output
            };
            return (name, devices.unique.contains(name));
        }
        (&self.c.output, false)
    }
    pub(super) fn follow_output(&mut self, changed: bool) {
        let (name, unique) = self.output_key();
        if name.is_empty() {
            return;
        }
        let key = unique.then(|| name.to_owned());
        if key != self.c.eq.session.device || (changed && key.is_none()) {
            std::sync::Arc::make_mut(&mut self.c.eq).route(key, changed);
            self.transport.audio.equalize(self.c.eq.clone(), false);
            self.save();
        }
    }
    fn on_audio(&mut self, event: Event, cx: &mut Cx) {
        if event.id != self.transport.request
            && !matches!(&event.state, State::Devices(_) | State::Selected(_))
        {
            return;
        }
        let t = &mut self.transport;
        match event.state {
            State::Devices(devices) => {
                t.devices = Some(devices);
                if t.device_name.is_empty() {
                    self.follow_output(false);
                }
            }
            State::Selected(Ok(name)) => {
                if name != self.c.output {
                    let mut next = self.c.clone();
                    next.output = name;
                    if !self.commit(next) {
                        self.transport.select_device(self.c.output.clone());
                    } else if self.transport.device_name.is_empty() {
                        self.follow_output(true);
                    }
                }
            }
            State::Selected(Err(msg)) => {
                self.failed(diagnostics::Event::OutputFailed, tr(msg).to_owned())
            }
            State::Interrupted { position, message } => {
                let previous = std::mem::replace(&mut t.position, position);
                let playing = t.phase == Phase::Playing;
                t.phase = Phase::Paused;
                t.device_name.clear();
                t.system_muted = false;
                if playing {
                    self.listened(position.saturating_sub(previous));
                }
                self.failed(diagnostics::Event::OutputFailed, tr(message).to_owned());
            }
            State::Route {
                name,
                unique,
                muted,
                rate,
                channels,
                format,
            } => {
                t.output_format = Some(format);
                t.output_rate = rate;
                t.output_channels = channels;
                let changed = !t.device_name.is_empty() && t.device_name != name;
                t.device_unique = unique;
                t.device_name = name;
                t.system_muted = muted.unwrap_or(false);
                self.follow_output(changed);
            }
            State::Ready { duration, paused } => {
                if let Some(idx) = t.current
                    && self.library.tracks[idx].tags.unreadable
                {
                    let tags = &mut self.library.tracks[idx].tags;
                    tags.unreadable = false;
                    if tags.millis == 0 {
                        tags.millis = duration;
                    }
                    self.library.recount_invalid();
                }
                t.duration = duration;
                t.phase = if paused {
                    Phase::Paused
                } else {
                    Phase::Playing
                };
                if t.remember
                    && let Some(idx) = t.current
                {
                    t.remember = false;
                    let path = &self.library.tracks[idx].path;
                    if self.c.recent.first() != Some(path) {
                        self.c.remember(path);
                        self.save();
                        if self.library.scope == Scope::Recent {
                            self.library.filter(&self.c, false);
                        }
                    }
                }
            }
            State::Position(ms) => {
                let previous = std::mem::replace(&mut t.position, ms);
                if t.phase == Phase::Playing {
                    self.listened(ms.saturating_sub(previous));
                }
                let t = &self.transport;
                if t.drag != Some(Drag::Seek) {
                    self.refresh_position(previous, cx);
                }
                return;
            }
            State::Paused { on, position } => {
                // Pause is reflected in the controls optimistically, before
                // the mixer reports its final position. Only count this tail.
                let previous = std::mem::replace(&mut t.position, position);
                t.phase = if on { Phase::Paused } else { Phase::Playing };
                if on {
                    self.listened(position.saturating_sub(previous));
                    self.save();
                }
            }
            State::Ended => {
                let remaining = self.duration().saturating_sub(self.transport.position);
                if remaining <= 10 && self.transport.phase == Phase::Playing {
                    self.listened(remaining);
                }
                self.save();
                self.skip(false, true, cx)
            }
            State::SeekFailed { position, paused } => {
                t.position = position;
                t.phase = if paused {
                    Phase::Paused
                } else {
                    Phase::Playing
                };
                self.failed(
                    diagnostics::Event::SeekFailed,
                    tr("这首歌无法跳转到指定位置").to_owned(),
                );
            }
            State::Error(msg) => {
                use crate::audio::LoadFailure;
                let event = match msg {
                    LoadFailure::Open => diagnostics::Event::FileOpenFailed,
                    LoadFailure::Decode => diagnostics::Event::DecodeFailed,
                    LoadFailure::Output(_) => diagnostics::Event::OutputFailed,
                    LoadFailure::Seek => diagnostics::Event::SeekFailed,
                };
                if let Some(idx) = t.current
                    && msg.is_file()
                {
                    self.library.tracks[idx].tags.unreadable = true;
                    self.library.recount_invalid();
                }
                t.device_name.clear();
                t.system_muted = false;
                t.phase = Phase::Idle;
                t.position = 0;
                t.duration = 0;
                self.failed(event, tr(msg.message()).to_owned());
            }
        }
        cx.notify();
    }
    pub(super) fn set_play_mode(&mut self, mode: crate::domain::queue::PlayMode, cx: &mut Cx) {
        if self.c.play_mode != mode {
            if self.c.play_mode.shuffled() != mode.shuffled() {
                self.transport.queue.shuffle(mode.shuffled());
            }
            self.c.play_mode = mode;
            self.save();
            cx.notify();
        }
    }
    pub(super) fn volume(&self) -> u8 {
        self.transport.volume.audible(self.c.volume)
    }
    pub(super) fn apply_player_settings(&mut self) {
        self.transport.queue.shuffle(self.c.play_mode.shuffled());
        self.transport.audio.volume(self.volume());
    }
    pub(super) fn adjust_volume(&mut self, delta: i16, cx: &mut Cx) {
        let current = self.volume();
        let next = (i16::from(current) + delta).clamp(0, 100) as u8;
        if next != current {
            self.change_volume(next, cx);
        }
    }
    fn set_volume(&mut self, volume: u8) {
        if volume != self.c.volume || self.transport.volume.muted {
            self.transport.volume.set(&mut self.c.volume, volume);
            self.transport.audio.volume(self.volume());
        }
    }
    pub(super) fn change_volume(&mut self, volume: u8, cx: &mut Cx) {
        self.set_volume(volume);
        self.save();
        cx.notify();
    }
    pub(super) fn mute(&mut self, cx: &mut Cx) {
        let before = self.c.volume;
        self.transport.volume.toggle(&mut self.c.volume);
        if self.c.volume != before {
            self.save();
        }
        self.transport.audio.volume(self.volume());
        cx.notify();
    }
    pub(super) fn update_slider(&mut self, kind: Drag, at: Point<Pixels>, cx: &mut Cx) {
        let bounds = match kind {
            Drag::Volume => self.transport.volume_bounds.get(),
            Drag::Seek => self.transport.seek_bounds.get(),
        };
        if bounds.size.width <= px(0.) || bounds.size.height <= px(0.) {
            return;
        }
        let fraction = match kind {
            Drag::Seek => (at.x - bounds.left()) / bounds.size.width,
            Drag::Volume => (bounds.bottom() - at.y) / bounds.size.height,
        }
        .clamp(0., 1.);
        match kind {
            Drag::Seek => {
                if self.duration() == 0 || self.transport.current.is_none() {
                    return;
                }
                let previous = self.displayed_position();
                self.transport.target = (self.duration() as f32 * fraction).round() as u64;
                self.transport.drag = Some(kind);
                self.refresh_position(previous, cx);
                return;
            }
            Drag::Volume => self.set_volume((fraction * 100.).round() as u8),
        }
        self.transport.drag = Some(kind);
        cx.notify();
    }
    pub(super) fn seek(&mut self, ms: u64, cx: &mut Cx) {
        if let Some(idx) = self.transport.current
            && self.duration() > 0
        {
            let idle = self.transport.idle();
            if idle {
                self.make_queue(idx);
            }
            let end = self.duration().saturating_sub(50);
            self.start_track(idx, ms.min(end), !self.transport.playing(), idle, cx);
        }
    }
    pub(super) fn finish_slider(&mut self, cx: &mut Cx) {
        match self.transport.drag.take() {
            Some(Drag::Seek) => self.seek(self.transport.target, cx),
            Some(Drag::Volume) => {
                self.save();
                cx.notify();
            }
            None => {}
        }
    }
}

pub(super) fn clock(ms: u64) -> String {
    let secs = ms / 1000;
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs % 3600 / 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::{Center, Config, Cx, Drag, Event, Phase, State, Store, Track, Volume, clock};
    use crate::storage::library::Tags;
    use gpui_kit::{
        App, AppContext, MouseButton, TestAppContext, WindowVisibility, base::Root, px, size,
    };

    #[gpui_kit::test]
    async fn wheel_browses_then_recenters_and_time_entry_validates_without_losing_focus(
        cx: &mut TestAppContext,
    ) {
        use gpui_kit::{ScrollDelta, ScrollEvent, point};
        let temp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
        let (db, config) = Store::open(temp.path().to_owned()).unwrap();
        let lrc = (0..25)
            .map(|i| format!("[00:{i:02}.00]Line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(temp.path().join("sample.lrc"), lrc).unwrap();
        cx.update(gpui_kit::init);
        let mut subject = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| {
                let mut s = Center::new(db, config, w, cx);
                let path = temp.path().join("sample.mp3");
                s.library.positions.insert(path.clone(), 0);
                s.library.tracks.push(Track {
                    path,
                    size: 1,
                    modified: 1,
                    tags: Tags {
                        title: "Example".into(),
                        millis: 60000,
                        ..Default::default()
                    },
                    search: String::new(),
                });
                s.library.filter(&s.c, true);
                s.transport.current = Some(0);
                s.transport.position = 10_000;
                s.transport.phase = Phase::Paused;
                s.detail.open = true;
                s
            });
            subject = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = subject.unwrap();
        cx.update(|w, _| w.activate_window());
        cx.simulate_resize(size(px(920.), px(590.)));
        cx.simulate_scale_factor_change(1.25);
        cx.executor().allow_parking();
        cx.condition(&view, |s, _| s.detail.line_at(10000) == 11)
            .await;
        cx.executor().forbid_parking();
        cx.run_until_parked();
        let lyrics = cx.debug_bounds("timed-lyrics").unwrap();
        let center = lyrics.center();
        assert!((center.y - px(265.)).abs() < px(2.), "{center:?}");
        assert!((cx.debug_bounds("lyric-10").unwrap().center().y - center.y).abs() < px(1.5));
        cx.simulate_mouse_move(center, None, Default::default());
        cx.simulate_event(ScrollEvent {
            position: center,
            delta: ScrollDelta::Pixels(point(px(0.), px(-120.))),
            ..Default::default()
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("lyric-10").unwrap().center().y < center.y - px(60.));
        assert_eq!(view.read_with(cx, |s, _| s.displayed_position()), 10000);
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(3100));
        cx.run_until_parked();
        assert!((cx.debug_bounds("lyric-10").unwrap().center().y - center.y).abs() < px(1.5));
        let time = cx.debug_bounds("time-entry").unwrap().center();
        cx.simulate_click(time, Default::default());
        cx.run_until_parked();
        cx.update(|w, cx| {
            assert!(
                view.read(cx).editing_time(w, cx),
                "time field did not receive focus"
            )
        });
        cx.simulate_input("2:01");
        cx.update(|w, cx| assert!(view.read(cx).editing_time(w, cx), "time field lost focus"));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.update(|w, cx| {
            assert!(
                view.read(cx).editing_time(w, cx),
                "invalid input lost focus"
            )
        });
        assert!(cx.debug_bounds("time-error").is_some());
        assert_eq!(view.read_with(cx, |s, _| s.transport.request), 0);
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(cx.debug_bounds("time-entry").is_some());
        cx.simulate_click(time, Default::default());
        cx.run_until_parked();
        cx.simulate_input("0:34");
        cx.executor().allow_parking();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(cx.debug_bounds("time-entry").is_some());
        // No audio hardware is used. The placeholder file fails before opening a stream.
        assert_eq!(view.read_with(cx, |s, _| s.transport.request), 1);
        cx.condition(&view, |s, _| s.transport.idle()).await;
        cx.executor().forbid_parking();
    }

    #[gpui_kit::test]
    async fn position_refreshes_only_the_timeline_and_changed_lyrics(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
        let (db, config) = Store::open(temp.path().to_owned()).unwrap();
        std::fs::write(temp.path().join("0.lrc"), "[00:00]First\n[00:01.4]Second").unwrap();
        cx.update(gpui_kit::init);
        let mut subject = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| {
                let mut s = Center::new(db, config, w, cx);
                for id in 0..5000 {
                    s.library.tracks.push(Track {
                        path: temp.path().join(format!("{id}.mp3")),
                        size: 0,
                        modified: 1,
                        tags: Tags {
                            title: format!("Track {id}"),
                            millis: 60_000,
                            ..Default::default()
                        },
                        search: String::new(),
                    });
                }
                s.library.filter(&s.c, true);
                s.transport.current = Some(0);
                s.transport.phase = Phase::Playing;
                s.transport.count_next = true;
                s
            });
            subject = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = subject.unwrap();
        cx.update(|w, _| w.activate_window());
        cx.simulate_resize(size(px(920.), px(590.)));
        cx.simulate_scale_factor_change(1.25);
        cx.run_until_parked();
        let draws = |s: &Center, cx: &App| {
            let r = &s.regions;
            [&r.library, &r.controls, &r.cover, &r.timeline, &r.details].map(|v| v.read(cx).renders)
        };
        let tick = |ms| {
            move |s: &mut Center, cx: &mut Cx| {
                s.on_audio(
                    Event {
                        id: s.transport.request,
                        state: State::Position(ms),
                    },
                    cx,
                );
            }
        };
        // Settle the pending library layout after resize before measuring ticks.
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let mut expected = view.read_with(cx, draws);
        assert!(expected[..4].iter().all(|&count| count > 0));
        for ms in [200, 400, 600, 800, 1000] {
            view.update(cx, tick(ms));
            cx.run_until_parked();
            expected[3] += 1;
            assert_eq!(view.read_with(cx, draws), expected);
        }

        let cover = cx.debug_bounds("now-cover").unwrap();
        cx.simulate_click(cover.center(), Default::default());
        view.update(cx, |s, cx| {
            assert!(s.detail.open);
            // Jump to the settled state without waiting for a real animation clock.
            s.detail = Default::default();
            s.detail.open = true;
            cx.notify();
        });
        cx.run_until_parked();
        view.read_with(cx, |s, _| assert!(s.lyric_changed(1399, 1400, false)));
        let mut expected = view.read_with(cx, draws);
        for ms in [1200, 1400, 1600] {
            view.update(cx, tick(ms));
            cx.run_until_parked();
            expected[3] += 1;
            expected[4] +=
                usize::from(view.read_with(cx, |s, _| s.lyric_changed(ms - 200, ms, true)));
            assert_eq!(view.read_with(cx, draws), expected);
        }

        cx.simulate_visibility_change(WindowVisibility::Hidden);
        cx.run_until_parked();
        let hidden = view.read_with(cx, draws);
        view.update(cx, tick(2000));
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, draws), hidden);
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let offscreen = view.read_with(cx, draws);
        assert!(offscreen[3] > hidden[3] && offscreen[4] > hidden[4]);
        cx.simulate_visibility_change(WindowVisibility::Visible);
        cx.run_until_parked();
        assert!(view.read_with(cx, draws)[3] > offscreen[3]);
        view.read_with(cx, |s, _| assert_eq!(s.displayed_position(), 2000));

        view.update(cx, tick(2200));
        cx.run_until_parked();
        let area = cx.debug_bounds("timeline").unwrap();
        let left = MouseButton::Left;
        cx.simulate_mouse_down(area.center(), left, Default::default());
        let expected = view.read_with(cx, draws);
        view.update(cx, tick(2400));
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, draws), expected);
        view.read_with(cx, |s, _| {
            assert!(s.transport.drag == Some(Drag::Seek));
            assert_eq!(s.transport.position, 2400);
            assert_eq!(s.displayed_position(), 30_000);
        });
        // The synthetic path does not exist. The load fails before opening a device.
        cx.executor().allow_parking();
        cx.simulate_mouse_up(area.center(), left, Default::default());
        cx.condition(&view, |s, _| s.transport.idle()).await;
        cx.executor().forbid_parking();
        view.read_with(cx, |s, _| {
            assert!(s.transport.drag.is_none());
            assert_eq!(s.transport.request, 1);
            assert_eq!(s.library.invalid, 1);
            assert!(s.library.tracks[0].tags.unreadable);
        });
        view.update(cx, |s, cx| {
            let current = s.transport.request;
            let fire =
                |s: &mut Center, cx: &mut Cx, state| s.on_audio(Event { id: current, state }, cx);
            let path = s.library.tracks[0].path.clone();
            // Neither a failed seek nor a late message from the old decoder
            // should add the skipped part to listening time.
            s.on_audio(
                Event {
                    id: current - 1,
                    state: State::Position(40_000),
                },
                cx,
            );
            s.transport.position = 30_000;
            fire(
                s,
                cx,
                State::Ready {
                    duration: 60_000,
                    paused: false,
                },
            );
            assert_eq!(s.library.invalid, 0);
            assert!(!s.library.tracks[0].tags.unreadable);
            fire(s, cx, State::Position(30_200));
            s.transport.phase = Phase::Paused;
            fire(
                s,
                cx,
                State::Paused {
                    on: true,
                    position: 30_250,
                },
            );
            assert_eq!(
                s.c.listening.snapshot(Default::default()).tracks[path.as_path()].millis,
                2_650
            );
            fire(
                s,
                cx,
                State::Paused {
                    on: false,
                    position: 30_250,
                },
            );
            fire(s, cx, State::Position(30_450));
            fire(
                s,
                cx,
                State::Error(crate::audio::LoadFailure::Output("output")),
            );
            assert_eq!(s.library.invalid, 0);
            assert_eq!(
                s.c.listening.snapshot(Default::default()).tracks[path.as_path()].millis,
                2_850
            );
            assert_eq!(
                s.c.listening.snapshot(Default::default()).tracks[path.as_path()].plays,
                1
            );
        });
    }

    #[test]
    fn repeated_seeks_preserve_the_requested_pause_state() {
        for paused in [true, false] {
            let mut phase = if paused {
                Phase::Paused
            } else {
                Phase::Playing
            };
            for _ in 0..8 {
                phase = Phase::Loading {
                    paused: !phase.wants_playback(),
                };
                assert_eq!(phase.wants_playback(), !paused);
            }
        }
        assert!(!Phase::Idle.wants_playback());
    }
    #[test]
    fn mute_restores_nonzero_volume_and_respects_manual_adjustments() {
        let mut control = Volume::default();
        let mut level = 0;
        control.toggle(&mut level);
        assert_eq!(control.audible(level), Config::DEFAULT_VOLUME);
        control.set(&mut level, 43);
        control.toggle(&mut level);
        assert_eq!((level, control.audible(level)), (43, 0));
        control.toggle(&mut level);
        assert_eq!(control.audible(level), 43);
        control.toggle(&mut level);
        control.set(&mut level, 27);
        assert_eq!(control.audible(level), 27);
        control.set(&mut level, 0);
        control.set(&mut level, 0);
        control.toggle(&mut level);
        assert_eq!(control.audible(level), 27);
    }

    #[test]
    fn elapsed_time_formats() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(60123), "1:00");
        assert_eq!(clock(3693000), "1:01:33");
    }
}
