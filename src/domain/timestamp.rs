//! Parse an LRC time tag as milliseconds for both native hosts.
pub(crate) fn timestamp(label: &str) -> Option<u64> {
    let (minutes, tail) = label.split_once(':')?;
    let (seconds, fraction) = tail.split_once(['.', ':']).unwrap_or((tail, ""));
    if !fraction.as_bytes().iter().all(u8::is_ascii_digit) {
        return None;
    }
    let minutes = minutes.parse::<u32>().ok()? as u64;
    let seconds = seconds.parse::<u8>().ok()? as u64;
    let mut ms = 0;
    for (digit, weight) in fraction.bytes().take(3).zip([100, 10, 1]) {
        ms += (digit - b'0') as u64 * weight;
    }
    (seconds < 60).then_some((minutes * 60 + seconds) * 1000 + ms)
}
