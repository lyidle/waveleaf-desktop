use super::*;
use crate::{
    audio::{Audio, Event, State},
    domain::queue::Queue,
    storage::library::Track,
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

impl Phase {
    fn wants_playback(self) -> bool {
        matches!(self, Self::Playing | Self::Loading { paused: false })
    }
}

pub(super) struct Transport {
    audio: Audio,
    pub devices: Option<crate::audio::Devices>,
    pub device_name: String,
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
    last_volume: u8,
    pub muted: bool,
    remember: bool,
}
impl Transport {
    pub fn new(output: String, cx: &mut Cx) -> Self {
        let (audio, rx) = Audio::new(output);
        cx.spawn(async move |view, cx| {
            while let Ok(event) = rx.recv().await {
                if view.update(cx, |s, cx| s.on_audio(event, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        Self {
            audio,
            devices: None,
            device_name: String::new(),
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
            last_volume: 65,
            muted: false,
            remember: false,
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
        self.transport.queue = Queue::new(list, path, self.c.shuffle);
    }
    pub(super) fn play_in_view(&mut self, index: usize, cx: &mut Cx) {
        if self.library.tracks[index].tags.unreadable {
            self.problem("无法解码这首歌，请检查文件格式或完整性");
            cx.notify();
            return;
        }
        self.make_queue(index);
        self.start_track(index, 0, false, true, cx);
    }
    fn start_track(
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
        let lib = &self.library;
        let next = self
            .transport
            .queue
            .advance(back, automatic && self.c.repeat_one, |p| {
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
            self.problem("没有可播放的歌曲");
            cx.notify();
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
            State::Devices(devices) => t.devices = Some(devices),
            State::Selected(Ok(name)) => {
                if name != self.c.output {
                    let mut next = self.c.clone();
                    next.output = name;
                    if !self.commit(next) {
                        self.transport.select_device(self.c.output.clone());
                    }
                }
            }
            State::Selected(Err(msg)) => self.problem(msg),
            State::Interrupted { position, message } => {
                t.phase = Phase::Paused;
                t.position = position;
                t.device_name.clear();
                t.system_muted = false;
                self.problem(message);
            }
            State::Route { name, muted } => {
                t.device_name = name;
                t.system_muted = muted.unwrap_or(false);
            }
            State::Ready { duration, paused } => {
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
                if t.drag != Some(Drag::Seek) {
                    self.refresh_position(previous, cx);
                }
                return;
            }
            State::Paused(on) => t.phase = if on { Phase::Paused } else { Phase::Playing },
            State::Ended => self.skip(false, true, cx),
            State::SeekFailed { position, paused } => {
                t.position = position;
                t.phase = if paused {
                    Phase::Paused
                } else {
                    Phase::Playing
                };
                self.problem("这首歌无法跳转到指定位置");
            }
            State::Error(msg) => {
                t.device_name.clear();
                t.system_muted = false;
                t.phase = Phase::Idle;
                t.position = 0;
                t.duration = 0;
                self.problem(msg);
            }
        }
        cx.notify();
    }
    pub(super) fn toggle_shuffle(&mut self, cx: &mut Cx) {
        self.c.shuffle = !self.c.shuffle;
        self.transport.queue.shuffle(self.c.shuffle);
        self.save();
        cx.notify();
    }
    pub(super) fn toggle_repeat(&mut self, cx: &mut Cx) {
        self.c.repeat_one = !self.c.repeat_one;
        self.save();
        cx.notify();
    }
    pub(super) fn volume(&self) -> u8 {
        if self.transport.muted {
            0
        } else {
            self.c.volume
        }
    }
    pub(super) fn mute(&mut self, cx: &mut Cx) {
        if self.c.volume == 0 {
            self.c.volume = self.transport.last_volume;
            self.transport.muted = false;
            self.save();
        } else {
            self.transport.muted = !self.transport.muted;
        }
        self.transport.audio.volume(self.volume());
        cx.notify();
    }
    pub(super) fn update_slider(&mut self, kind: Drag, x: Pixels, cx: &mut Cx) {
        let bounds = match kind {
            Drag::Volume => self.transport.volume_bounds.get(),
            Drag::Seek => self.transport.seek_bounds.get(),
        };
        if bounds.size.width <= px(0.) {
            return;
        }
        let fraction = ((x - bounds.origin.x) / bounds.size.width).clamp(0., 1.);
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
            Drag::Volume => {
                if self.c.volume != 0 && self.transport.drag.is_none() {
                    self.transport.last_volume = self.c.volume;
                }
                let volume = (fraction * 100.).round() as u8;
                if volume != self.c.volume || self.transport.muted {
                    self.c.volume = volume;
                    self.transport.muted = false;
                    self.transport.audio.volume(volume);
                }
            }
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
    use super::{Center, Cx, Drag, Event, Phase, State, Store, Track, clock};
    use crate::storage::library::Tags;
    use gpui_kit::{
        App, AppContext, MouseButton, TestAppContext, WindowVisibility, base::Root, px, size,
    };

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
            [
                &r.title,
                &r.library,
                &r.controls,
                &r.cover,
                &r.timeline,
                &r.details,
            ]
            .map(|v| v.read(cx).renders)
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
        assert!(expected[..5].iter().all(|&count| count > 0));
        for ms in [200, 400, 600, 800, 1000] {
            view.update(cx, tick(ms));
            cx.run_until_parked();
            expected[4] += 1;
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
        view.read_with(cx, |s, _| assert_eq!(s.detail.line_at(1400), 2));
        let mut expected = view.read_with(cx, draws);
        for ms in [1200, 1400, 1600] {
            view.update(cx, tick(ms));
            cx.run_until_parked();
            expected[4] += 1;
            expected[5] += usize::from(ms == 1400);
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
        assert!(offscreen[4] > hidden[4] && offscreen[5] > hidden[5]);
        cx.simulate_visibility_change(WindowVisibility::Visible);
        cx.run_until_parked();
        assert!(view.read_with(cx, draws)[4] > offscreen[4]);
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
    fn elapsed_time_formats() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(60123), "1:00");
        assert_eq!(clock(3693000), "1:01:33");
    }
}
