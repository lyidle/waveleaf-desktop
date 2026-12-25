use super::*;

#[test]
fn subscription_round_trip_and_source_isolation() -> Result<()> {
    let mut p = Portal::default();
    assert_eq!(p.request("load", registry::BUNDLED, "", 0)?, "1");
    let id = p.feed[0].id.clone();
    assert_eq!(p.request("subscribe", &id, "", 0)?, "1");
    assert_eq!(p.request("apply", &id, "", 0)?, "");
    assert_eq!(p.request("toggle", &id, "", 0)?, "1");
    let body = p.request("apply", &id, "2026-12-23 20:00", 0)?;
    assert!(!body.is_empty());
    let saved = p.request("snapshot", "", "", 0)?;
    let local = registry::BUNDLED.replace("\t1\t", "\t2\t");
    assert_eq!(p.request("load", &local, "", 1)?, "1");
    let discovery = p.request("list", "", "", 0)?;
    let row: Vec<_> = discovery.lines().next().unwrap().split('\t').collect();
    assert_eq!(&row[8..], &["0", "0", "0", "1"]);
    assert!(p.request("list", "", "", 1)?.ends_with("\t1\t1\t0\t0"));
    assert_eq!(p.request("subscribe", &id, "", 1)?, "0");
    assert_eq!(p.request("remove", &id, "", 0)?, "1");
    assert_eq!(p.request("restore", &saved, "", 0)?, "1");
    assert_eq!(p.request("apply", &id, "2026-12-23 20:00", 0)?, body);
    assert_eq!(p.request("list", "", "", 1)?.split('\t').count(), 12);
    Ok(())
}

#[test]
fn queue_selection_and_removal_keep_the_remaining_order() -> Result<()> {
    let mut p = Portal::default();
    assert_eq!(p.request("queue", "a\nb\nc\nd", "b", 0)?, "1");
    assert_eq!(p.request("select", "c", "", 0)?, "1");
    assert_eq!(p.request("select", "missing", "", 0)?, "0");
    assert_eq!(p.request("drop", "b", "", 0)?, "c");
    assert_eq!(p.request("next", "", "", 0)?, "a");
    assert_eq!(p.request("drop", "a", "", 0)?, "c");
    assert_eq!(p.request("drop", "c", "", 0)?, "d");
    assert_eq!(p.request("drop", "d", "", 0)?, "");
    assert_eq!(p.request("next", "", "", 1)?, "");
    Ok(())
}

#[test]
fn selecting_a_shuffled_song_does_not_reshuffle_the_queue() -> Result<()> {
    let mut p = Portal::default();
    p.request("mode", "shuffle", "", 0)?;
    p.request("queue", "a\nb\nc\nd", "b", 0)?;
    let next = p.request("next", "", "", 1)?;
    let following = p.request("next", "", "", 1)?;
    assert_eq!(p.request("select", &next, "", 0)?, "1");
    assert_eq!(p.request("next", "", "", 1)?, following);
    Ok(())
}

#[test]
fn ffi_owns_and_releases_results() {
    let ptr = unsafe { ffi::app_request(c"list".as_ptr(), c"".as_ptr(), c"".as_ptr(), 0) };
    assert!(!ptr.is_null());
    assert_eq!(unsafe { std::ffi::CStr::from_ptr(ptr) }.to_bytes(), b"");
    unsafe {
        ffi::app_release(ptr);
    }
}
