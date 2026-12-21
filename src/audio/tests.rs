use super::*;
use anyhow::{Result, ensure};
use std::time::Instant;

pub fn wav(frames: u32) -> Vec<u8> {
    let mut out = vec![];
    let bytes = frames * 2;
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(16000u32.to_le_bytes());
    out.extend(32000u32.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    for n in 0..frames {
        let sample = if n % 40 < 20 { 2000i16 } else { -2000i16 };
        out.extend(sample.to_le_bytes());
    }
    out
}

#[test]
fn file_status_uses_error_kind_even_if_driver_messages_are_identical() {
    assert!(LoadFailure::Open.is_file() && LoadFailure::Decode.is_file());
    assert!(!LoadFailure::Output(LoadFailure::Open.message()).is_file());
    assert!(!LoadFailure::Seek.is_file());
}

#[test]
fn decoder_seek_and_offline_mixer() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("test.wav");
    std::fs::write(&path, wav(16000))?;
    let decoder = source(&path, 250).unwrap();
    assert_eq!(decoder.total_duration(), Some(Duration::from_secs(1)));
    let (player, mut output) = Sink::new();
    player.append(decoder);
    assert!(output.by_ref().take(1000).any(|s| s.abs() > 0.01));
    player.pause();
    let silent = output.by_ref().take(1200).skip(1000).all(|s| s == 0.);
    assert!(silent);
    player.play();
    assert!(output.by_ref().take(500).any(|s| s.abs() > 0.01));
    output.take(20000).for_each(drop);
    assert!(player.empty());
    assert_eq!(gain(0), 0.);
    assert_eq!(gain(100), 1.);
    Ok(())
}
#[test]
fn failed_seek_keeps_position_and_cannot_play_without_an_output() {
    let (player, _offline_mixer) = Sink::new();
    let mut active = Active {
        id: 1,
        base: 2600,
        path: PathBuf::from("local.wav"),
        player,
    };
    assert!(matches!(
        active.failed_seek(2, true, "bad offset"),
        State::SeekFailed {
            position: 2600,
            paused: false
        }
    ));
    assert_eq!(active.id, 2);
    assert!(!active.player.is_paused());
    assert!(matches!(
        active.failed_seek(3, false, "unplugged"),
        State::Interrupted {
            position: 2600,
            message: "unplugged"
        }
    ));
    assert_eq!(active.id, 3);
    assert!(active.player.is_paused());
    assert!(matches!(
        active.failed_seek(4, true, "bad offset"),
        State::SeekFailed {
            position: 2600,
            paused: true
        }
    ));
}

#[test]
fn broken_sources_fail_without_a_device() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("broken.mp3");
    let (audio, events) = Audio::new(String::new());
    for i in 0..2 {
        if i == 1 {
            std::fs::write(&path, b"corrupt")?;
        }
        let id = audio.load(path.clone(), 0, false, 0);
        let event = events.recv_blocking()?;
        assert_eq!(event.id, id);
        assert!(matches!(event.state, State::Error(_)));
    }
    Ok(())
}

#[cfg(windows)]
#[test]
#[ignore = "Plays a quiet synthetic signal and checks only this process' WASAPI meter"]
fn output_level() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("tone.wav");
    let mut bytes = wav(16000);
    for (n, sample) in bytes[44..].as_chunks_mut::<2>().0.iter_mut().enumerate() {
        let envelope = n.min(15999 - n).min(800) as f32 / 800.;
        let level = (std::f32::consts::TAU * 440. * n as f32 / 16000.).sin() * envelope;
        sample.copy_from_slice(&((level * 360.) as i16).to_le_bytes());
    }
    std::fs::write(&file, bytes)?;
    let (audio, rx) = Audio::new(String::new());
    let id = audio.load(file, 0, false, 65);
    await_state(&rx, id, |s| matches!(s, State::Ready { paused: false, .. }))?;
    let mut max = 0.0f32;
    let mut mute = None;
    let mut worker_mute = None;
    let now = Instant::now();
    while now.elapsed() < Duration::from_millis(850) {
        while let Ok(event) = rx.try_recv() {
            if let State::Route {
                muted: Some(on), ..
            } = event.state
            {
                worker_mute = Some(on);
            }
        }
        if let Some(level) = meter::current()? {
            mute = Some(level.muted);
            max = max.max(level.peak);
        }
        std::thread::sleep(Duration::from_millis(38));
    }
    audio.stop();
    println!("Waveleaf WASAPI peak {max:.6}, muted {mute:?}, playback worker {worker_mute:?}");
    ensure!(
        worker_mute.is_some() && mute == worker_mute,
        "worker did not observe the active audio session"
    );
    ensure!(mute.is_some(), "no active application audio session");
    ensure!(
        max > 0.0001,
        "no signal delivered to the application session"
    );
    Ok(())
}

fn await_state(rx: &Receiver<Event>, id: u64, accept: impl Fn(&State) -> bool) -> Result<()> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        if let Ok(event) = rx.try_recv() {
            if event.id != id {
                continue;
            }
            if let State::Error(msg) = &event.state {
                anyhow::bail!(msg.message())
            }
            if accept(&event.state) {
                return Ok(());
            }
        } else {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    anyhow::bail!("audio event timed out")
}
#[test]
#[ignore = "Uses the system default output device at zero application gain"]
fn switch_output_preserves_track_pause_and_gain() -> Result<()> {
    let devices = output::Routes::default().devices("");
    ensure!(!devices.default.is_empty() && devices.list.contains(&devices.default));
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("muted.wav");
    std::fs::write(&file, wav(16000 * 10))?;
    let (audio, rx) = Audio::new(String::new());
    let id = audio.load(file, 2000, true, 0);
    await_state(&rx, id, |s| matches!(s, State::Ready { paused: true, .. }))?;
    audio.devices();
    await_state(&rx, 0, |s| matches!(s, State::Devices(_)))?;
    audio.select(devices.default.clone());
    await_state(
        &rx,
        id,
        |s| matches!(s, State::Route {name,..} if name == &devices.default),
    )?;
    audio.pause(false);
    await_state(&rx, id, |s| matches!(s,State::Position(n) if *n >= 2150))?;
    audio.select(String::new());
    await_state(
        &rx,
        id,
        |s| matches!(s, State::Route {name,..} if name == &devices.default),
    )?;
    await_state(&rx, id, |s| matches!(s,State::Position(n) if *n >= 2350))?;
    audio.pause(true);
    await_state(&rx, id, |s| matches!(s, State::Paused { on: true, .. }))?;
    std::thread::sleep(Duration::from_millis(1400));
    ensure!(rx.is_empty(), "paused mixer sent progress");
    audio.pause(false);
    await_state(&rx, id, |s| matches!(s, State::Route { .. }))?;
    await_state(
        &rx,
        id,
        |s| matches!(s,State::Position(n) if (2500..4700).contains(n)),
    )?;
    audio.select("Waveleaf unavailable output (test)".to_owned());
    await_state(&rx, 0, |s| matches!(s, State::Selected(Err(_))))?;
    // A rejected selection keeps the original decoder, clock and audio route.
    await_state(&rx, id, |s| matches!(s,State::Position(n) if *n > 2650))?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(500) {
        audio.volume(0);
        std::thread::sleep(Duration::from_millis(10));
    }
    ensure!(
        std::iter::from_fn(|| rx.try_recv().ok())
            .any(|e| e.id == id && matches!(e.state, State::Position(_))),
        "volume commands starved playback events"
    );
    audio.stop();
    Ok(())
}

#[test]
#[ignore = "Run with WAVELEAF_TEST_MUSIC and a real default output device"]
fn real_output() -> Result<()> {
    let folder = PathBuf::from(std::env::var_os("WAVELEAF_TEST_MUSIC").unwrap());
    let (audio, rx) = Audio::new(String::new());
    for ext in ["flac", "mp3"] {
        let file = walkdir::WalkDir::new(&folder)
            .into_iter()
            .filter_map(Result::ok)
            .find(|e| {
                e.path()
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case(ext))
            })
            .unwrap()
            .into_path();
        let mut decoded = source(&file, 0).unwrap();
        let count = decoded.sample_rate() as usize * decoded.channels() as usize;
        let max = decoded
            .by_ref()
            .take(10 * count)
            .map(f32::abs)
            .fold(0.0, f32::max);
        ensure!(max > 0.001, "no non-silent samples");
        let id = audio.load(file.clone(), 0, false, 0);
        await_state(&rx, id, |s| matches!(s, State::Ready { paused: false, .. }))?;
        await_state(&rx, id, |s| matches!(s,State::Position(p) if *p>180))?;
        audio.pause(true);
        await_state(&rx, id, |s| matches!(s, State::Paused { on: true, .. }))?;
        std::thread::sleep(Duration::from_millis(1250));
        ensure!(rx.is_empty(), "unexpected progress during pause");
        audio.pause(false);
        await_state(&rx, id, |s| matches!(s, State::Route { .. }))?;
        await_state(&rx, id, |s| matches!(s,State::Position(p) if *p>360))?;
        let id = audio.load(file, 5000, true, 0);
        await_state(&rx, id, |s| matches!(s, State::Ready { paused: true, .. }))?;
        audio.pause(false);
        await_state(&rx, id, |s| matches!(s,State::Position(p) if *p>5160))?;
        audio.stop();
        println!(
            "{ext} peak {max:.3} • play, pause, paused seek, resume and stop verified at silent application volume"
        );
    }
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("short.wav");
    std::fs::write(&path, wav(3000))?;
    let id = audio.load(path, 0, false, 0);
    await_state(&rx, id, |s| matches!(s, State::Ended))?;
    Ok(())
}

#[test]
#[ignore = "Read-only decoder smoke test for a caller-supplied library"]
fn decode_library() -> Result<()> {
    let root = PathBuf::from(std::env::var_os("WAVELEAF_TEST_MUSIC").unwrap());
    let mut totals = std::collections::BTreeMap::new();
    let mut invalid = 0;
    for file in walkdir::WalkDir::new(&root)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
    {
        let path = file.path();
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if !crate::storage::library::EXTENSIONS.contains(&ext.as_str()) {
            continue;
        }
        let playable =
            source(path, 0).is_ok_and(|d| d.take(1024).filter(|v| v.is_finite()).count() == 1024);
        if playable {
            *totals.entry(ext).or_insert(0u64) += 1;
        } else {
            invalid += 1;
            println!("Unreadable {ext} • {} bytes", file.metadata()?.len());
        }
    }
    println!("Decoded 1024 finite samples per track • {totals:?} • {invalid} unreadable");
    ensure!(!totals.is_empty(), "No playable songs");
    Ok(())
}

#[test]
#[ignore = "Read-only midpoint and end seeks on a caller-supplied library"]
fn seek_matrix() -> Result<()> {
    let root = PathBuf::from(std::env::var_os("WAVELEAF_TEST_MUSIC").unwrap());
    let mut totals = std::collections::BTreeMap::new();
    let mut bad = 0;
    let mut partial = 0;
    let mut failed = 0;
    for file in walkdir::WalkDir::new(&root)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
    {
        let path = file.path();
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if !crate::storage::library::EXTENSIONS.contains(&ext.as_str()) {
            continue;
        }
        let Some((total, rate)) = source(path, 0)
            .ok()
            .and_then(|d| Some((d.total_duration()?.as_millis() as u64, d.sample_rate())))
        else {
            bad += 1;
            continue;
        };
        let size = file.metadata()?.len();
        let ms = length::available_ms(path, size, rate)
            .unwrap_or(total)
            .min(total);
        if ms < total {
            partial += 1;
        }
        let mut ok = true;
        if ms < 1000 {
            continue;
        }
        for pos in [ms / 2, ms * 95 / 100] {
            if !source(path, pos).is_ok_and(|d| d.take(64).filter(|x| x.is_finite()).count() == 64)
            {
                println!("Failed {ext} {size} bytes seek {pos}/{ms} ms, declared {total} ms");
                ok = false;
            }
        }
        if ok {
            *totals.entry(ext).or_insert(0u64) += 1;
        } else {
            failed += 1;
        }
    }
    println!(
        "Verified 50% and 95% seeks • {totals:?} • {partial} partial tracks • {bad} unreadable or no duration • {failed} seek failures"
    );
    ensure!(!totals.is_empty() && failed == 0);
    Ok(())
}
