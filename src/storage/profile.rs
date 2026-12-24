//! Translate the working set to relational rows. SQL transactions own the
//! profile, while the player uses paths and immutable snapshots in memory.
use super::{Config, Message, database};
use crate::domain::{
    catalog::Playlist,
    equalizer::Equalizer,
    listening::{Listening, Totals},
};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, Transaction, params};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

type Moves = HashMap<PathBuf, PathBuf>;

// Each saved profile must contain the same set of keys as the writer.
macro_rules! options {
    ($apply:ident) => {
        $apply!(
            plugins,
            index_mode,
            chart_mono,
            player_style,
            desktop,
            pinned,
            keys,
            language,
            login,
            login_owner,
            minimize_to_tray,
            single_click_open,
            motion_mode,
            output,
            mode,
            colors,
            volume,
            play_mode
        );
    };
}

fn save_options(tx: &Transaction<'_>, c: &Config) -> Result<()> {
    let mut put = tx.prepare_cached(
        "INSERT INTO preferences(key,value) VALUES(?1,?2)
        ON CONFLICT(key) DO UPDATE SET value=excluded.value WHERE value<>excluded.value",
    )?;
    let mut size = 0;
    macro_rules! write_keys {
        ($($k:ident),*) => {$({
            let json=serde_json::to_string(&c.$k)?;
            size+=json.len();
            put.execute(params![stringify!($k),json])?;
        })*}
    }
    options!(write_keys);
    write_keys!(typeface);
    ensure!(size < 16 * 1024 * 1024, Message::new("设置项过多"));
    Ok(())
}
fn read_options(db: &Connection, c: &mut Config) -> Result<()> {
    let size: u64 = db.query_row(
        "SELECT coalesce(sum(length(CAST(value AS BLOB))),0) FROM preferences",
        [],
        |r| r.get(0),
    )?;
    ensure!(
        size < 16 * 1024 * 1024,
        Message::new("设置文件过大，请先备份并检查设置")
    );
    let mut keys = HashMap::<String, String>::new();
    let mut s = db.prepare("SELECT key,value FROM preferences")?;
    let mut r = s.query([])?;
    while let Some(row) = r.next()? {
        keys.insert(row.get(0)?, row.get(1)?);
    }
    // Scanning may create the index before the very first settings save.
    if keys.is_empty() {
        return Ok(());
    }
    if let Some(value) = keys.remove("typeface") {
        c.typeface = serde_json::from_str(&value)?;
    }
    let mut take = |key: &str| keys.remove(key).context(Message::new("音乐库配置无效"));
    macro_rules! read_keys {
        ($($k:ident),*) => {$(c.$k = serde_json::from_str(&take(stringify!($k))?)?;)*}
    }
    options!(read_keys);
    let eq = std::sync::Arc::make_mut(&mut c.eq);
    eq.session = serde_json::from_str(&take("eq_session")?)?;
    ensure!(keys.is_empty());
    Ok(())
}
fn load_equalizer(db: &Connection, eq: &mut Equalizer) -> Result<()> {
    macro_rules! rows {
        ($table:literal, $column:literal, $out:ident, $limit:literal) => {{
            let mut s = db.prepare(concat!("SELECT name,", $column, " FROM ", $table))?;
            let mut r = s.query([])?;
            while let Some(row) = r.next()? {
                let name: String = row.get(0)?;
                let value: String = row.get(1)?;
                ensure!(name.len() <= 2048 && value.len() < 16384 && eq.$out.len() < $limit);
                eq.$out.insert(name, serde_json::from_str(&value)?);
            }
        }};
    }
    rows!("eq_presets", "curve", saved, 256);
    rows!("eq_headphones", "curve", headphones, 2048);
    rows!("eq_devices", "chain", bindings, 128);
    eq.validate()
}

fn save_equalizer(tx: &Transaction<'_>, eq: &Equalizer, last: Option<&Equalizer>) -> Result<()> {
    if last.is_none_or(|v| v.session != eq.session) {
        tx.execute(
            "INSERT INTO preferences(key,value) VALUES('eq_session',?)
        ON CONFLICT(key) DO UPDATE SET value=excluded.value WHERE value<>excluded.value",
            [serde_json::to_string(&eq.session)?],
        )?;
    }
    macro_rules! write_rows {
        ($table:literal,$column:literal,$items:ident) => {{
            if let Some(old) = last {
                for name in old
                    .$items
                    .keys()
                    .filter(|key| !eq.$items.contains_key(*key))
                {
                    tx.execute(concat!("DELETE FROM ", $table, " WHERE name=?"), [name])?;
                }
            } else {
                tx.execute(concat!("DELETE FROM ", $table), [])?;
            }
            let mut put = tx.prepare_cached(concat!(
                "INSERT INTO ",
                $table,
                "(name,",
                $column,
                ") VALUES(?,?) ON CONFLICT(name) DO UPDATE SET ",
                $column,
                "=excluded.",
                $column
            ))?;
            for (name, item) in &eq.$items {
                if last.is_none_or(|old| old.$items.get(name) != Some(item)) {
                    put.execute(params![name, serde_json::to_string(item)?])?;
                }
            }
        }};
    }
    write_rows!("eq_presets", "curve", saved);
    write_rows!("eq_headphones", "curve", headphones);
    write_rows!("eq_devices", "chain", bindings);
    Ok(())
}

pub(super) fn path_text(p: &Path) -> Result<&str> {
    ensure!(p.is_absolute());
    p.to_str().context("Non-Unicode path")
}
fn read_paths(db: &Connection, sql: &str) -> Result<Vec<PathBuf>> {
    Ok(db
        .prepare(sql)?
        .query_map([], |r| r.get::<_, String>(0).map(PathBuf::from))?
        .collect::<rusqlite::Result<_>>()?)
}
fn restore_counts(db: &Connection, data: &mut Listening) -> Result<()> {
    let mut s = db.prepare(
        "SELECT s.path,l.plays,l.millis,d.day,d.plays,d.millis
        FROM listening l JOIN songs s ON s.id=l.song LEFT JOIN song_days d ON d.song=l.song",
    )?;
    let mut rows = s.query([])?;
    while let Some(r) = rows.next()? {
        let path = PathBuf::from(r.get::<_, String>(0)?);
        let entry = data.tracks.entry(path).or_default();
        entry.total = Totals {
            plays: r.get(1)?,
            millis: r.get(2)?,
        };
        if let Some(day) = r.get::<_, Option<i32>>(3)? {
            entry.days.insert(
                day,
                Totals {
                    plays: r.get(4)?,
                    millis: r.get(5)?,
                },
            );
        }
    }
    let mut s = db.prepare(
        "SELECT NULL,hour,millis FROM hours UNION ALL SELECT day,hour,millis FROM daily_hours",
    )?;
    let mut rows = s.query([])?;
    while let Some(r) = rows.next()? {
        let h: usize = r.get(1)?;
        ensure!(h < 24);
        match r.get::<_, Option<i32>>(0)? {
            None => data.hours[h] = r.get(2)?,
            Some(day) => data.daily.entry(day).or_default()[h] = r.get(2)?,
        }
    }
    Ok(())
}

pub(crate) fn load(path: &Path) -> Result<Option<Config>> {
    let Some(db) = database::open(path)? else {
        return Ok(None);
    };
    let db = db.unchecked_transaction()?;
    let mut c = Config::default();
    read_options(&db, &mut c)?;
    load_equalizer(&db, std::sync::Arc::make_mut(&mut c.eq))?;
    c.roots = read_paths(&db, "SELECT path FROM roots ORDER BY position")?;
    c.favorites = read_paths(&db, "SELECT path FROM favorites f JOIN songs ON id=f.song")?
        .into_iter()
        .collect();
    c.recent = read_paths(
        &db,
        "SELECT path FROM recent r JOIN songs ON id=r.song ORDER BY position",
    )?;
    let catalog = &mut c.catalog;
    let mut stmt=db.prepare("SELECT p.id,p.name,s.path FROM playlists p
        LEFT JOIN playlist_items i ON p.id=i.list LEFT JOIN songs s ON i.song=s.id ORDER BY p.id,i.position")?;
    let mut rows = stmt.query([])?;
    let mut current = None;
    while let Some(row) = rows.next()? {
        let id = Some(row.get::<_, i64>(0)?);
        if current != id {
            current = id;
            catalog.playlists.push(Playlist {
                name: row.get(1)?,
                tracks: vec![],
            });
        }
        if let Some(p) = row.get::<_, Option<String>>(2)? {
            catalog.playlists.last_mut().unwrap().tracks.push(p.into());
        }
    }
    let mut stmt = db.prepare("SELECT context,rule FROM sort_rules")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        catalog.rules.insert(
            row.get(0)?,
            serde_json::from_str(&row.get::<_, String>(1)?)?,
        );
    }
    let mut stmt = db.prepare(
        "SELECT context,path FROM song_order JOIN songs ON id=song ORDER BY context,position",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        catalog
            .orders
            .entry(row.get(0)?)
            .or_default()
            .push(row.get::<_, String>(1)?.into());
    }
    let mut stmt =
        db.prepare("SELECT category,name FROM group_order ORDER BY category,position")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let group = match row.get::<_, String>(0)?.as_str() {
            "artist" => &mut catalog.artists,
            "album" => &mut catalog.albums,
            _ => anyhow::bail!("Unknown group"),
        };
        group.push(row.get(1)?);
    }
    restore_counts(&db, std::sync::Arc::make_mut(&mut c.listening))?;
    c.validate()?;
    Ok(Some(c))
}

fn song(tx: &Transaction<'_>, p: &Path) -> Result<i64> {
    let path = path_text(p)?;
    let mut get = tx.prepare_cached("SELECT id FROM songs WHERE path=?")?;
    if let Some(row) = get.query([path])?.next()? {
        return Ok(row.get(0)?);
    }
    tx.prepare_cached("INSERT INTO songs(path) VALUES(?)")?
        .execute([path])?;
    Ok(tx.last_insert_rowid())
}

fn move_paths(tx: &Transaction<'_>, moves: &Moves) -> Result<()> {
    if moves.is_empty() {
        return Ok(());
    }
    // Temporarily detach all sources. This also handles swaps and case-only renames.
    let mut pairs = Vec::new();
    let mut mark =
        tx.prepare("UPDATE songs SET path='@moving/' || id WHERE path=? RETURNING id")?;
    for (old, new) in moves {
        let name = path_text(new)?;
        if let Some(r) = mark.query([path_text(old)?])?.next()? {
            pairs.push((r.get::<_, i64>(0)?, name));
        }
    }
    for (id, name) in pairs {
        // A stale path can belong to a previously missing destination.
        // The in-memory playlists and listening totals have already been merged.
        tx.execute("DELETE FROM songs WHERE path=?", [name])?;
        tx.execute("UPDATE songs SET path=? WHERE id=?", params![name, id])?;
    }
    Ok(())
}

fn organization(tx: &Transaction<'_>, c: &Config) -> Result<()> {
    tx.execute_batch(
        "DELETE FROM roots; DELETE FROM playlists; DELETE FROM favorites;
        DELETE FROM song_order; DELETE FROM group_order; DELETE FROM sort_rules;",
    )?;
    for (pos, p) in c.roots.iter().enumerate() {
        tx.prepare_cached("INSERT INTO roots VALUES(?,?)")?
            .execute(params![pos, path_text(p)?])?;
    }
    let mut favorite = tx.prepare("INSERT INTO favorites VALUES(?)")?;
    for p in &c.favorites {
        favorite.execute([song(tx, p)?])?;
    }
    let mut items = tx.prepare("INSERT INTO playlist_items VALUES(?,?,?)")?;
    for (i, list) in c.catalog.playlists.iter().enumerate() {
        tx.prepare_cached("INSERT INTO playlists VALUES(?,?)")?
            .execute(params![i, list.name])?;
        for (pos, p) in list.tracks.iter().enumerate() {
            items.execute(params![i, pos, song(tx, p)?])?;
        }
    }
    for (key, rule) in &c.catalog.rules {
        tx.prepare_cached("INSERT INTO sort_rules VALUES(?,?)")?
            .execute(params![key, serde_json::to_string(rule)?])?;
    }
    let mut order = tx.prepare("INSERT INTO song_order VALUES(?,?,?)")?;
    for (key, paths) in &c.catalog.orders {
        for (pos, p) in paths.iter().enumerate() {
            order.execute(params![key, pos, song(tx, p)?])?;
        }
    }
    let mut groups = tx.prepare("INSERT INTO group_order VALUES(?,?,?)")?;
    for (key, names) in [("album", &c.catalog.albums), ("artist", &c.catalog.artists)] {
        for (pos, name) in names.iter().enumerate() {
            groups.execute(params![key, pos, name])?;
        }
    }
    Ok(())
}

fn save_recent(tx: &Transaction<'_>, c: &Config) -> Result<()> {
    tx.execute("DELETE FROM recent", [])?;
    let mut recent = tx.prepare("INSERT INTO recent VALUES(?,?)")?;
    for (pos, p) in c.recent.iter().enumerate() {
        recent.execute(params![pos, song(tx, p)?])?;
    }
    Ok(())
}

// A playback tick normally touches one song and one hour. Large playlists,
// unchanged daily counters and per-device settings need no writes here.
fn counts(tx: &Transaction<'_>, data: &Listening, previous: Option<&Listening>) -> Result<()> {
    if let Some(before) = previous {
        for p in before
            .tracks
            .keys()
            .filter(|p| !data.tracks.contains_key(*p))
        {
            tx.execute(
                "DELETE FROM listening WHERE song=(SELECT id FROM songs WHERE path=?)",
                [path_text(p)?],
            )?;
        }
        for day in before
            .daily
            .keys()
            .filter(|day| !data.daily.contains_key(*day))
        {
            tx.execute("DELETE FROM daily_hours WHERE day=?", [day])?;
        }
    } else {
        tx.execute_batch("DELETE FROM listening; DELETE FROM hours; DELETE FROM daily_hours;")?;
    }
    let mut totals = tx.prepare("INSERT OR REPLACE INTO listening VALUES(?,?,?)")?;
    let mut days = tx.prepare("INSERT INTO song_days VALUES(?,?,?,?)")?;
    for (p, t) in &data.tracks {
        if previous.and_then(|v| v.tracks.get(p)) == Some(t) {
            continue;
        }
        let id = song(tx, p)?;
        totals.execute(params![id, t.total.plays, t.total.millis])?;
        for (day, cell) in &t.days {
            days.execute(params![id, day, cell.plays, cell.millis])?;
        }
    }
    for (h, value) in data.hours.iter().enumerate() {
        if previous.map(|v| v.hours[h]) != Some(*value) {
            tx.prepare_cached("INSERT OR REPLACE INTO hours VALUES(?,?)")?
                .execute(params![h, value])?;
        }
    }
    let mut hours = tx.prepare("INSERT OR REPLACE INTO daily_hours VALUES(?,?,?)")?;
    for (day, row) in &data.daily {
        let old = previous.and_then(|v| v.daily.get(day));
        for (h, value) in row.iter().enumerate() {
            if old.map_or(*value != 0, |earlier| earlier[h] != *value) {
                hours.execute(params![day, h, value])?;
            }
        }
    }
    Ok(())
}

pub(crate) fn save(root: &Path, c: &Config, moves: &Moves, reset: bool) -> Result<()> {
    c.validate()?;
    database::write(&root.join(database::NAME), false, |tx| {
        if reset {
            tx.execute_batch("DELETE FROM songs; DELETE FROM preferences;")?;
        }
        move_paths(tx, moves)?;
        save_options(tx, c)?;
        save_equalizer(tx, &c.eq, None)?;
        organization(tx, c)?;
        save_recent(tx, c)?;
        counts(tx, &c.listening, None)
    })
}

pub(super) struct Playback {
    eq: std::sync::Arc<Equalizer>,
    counts: std::sync::Arc<Listening>,
    recent: Vec<PathBuf>,
}
impl Playback {
    pub fn new(c: &Config) -> Self {
        Self {
            eq: c.eq.clone(),
            counts: c.listening.clone(),
            recent: c.recent.clone(),
        }
    }
}
pub(super) fn playback(root: &Path, c: &Config, last: &Playback) -> Result<()> {
    ensure!(c.volume <= 100);
    database::write(&root.join(database::NAME), false, |tx| {
        let mut put = tx.prepare("UPDATE preferences SET value=? WHERE key=?")?;
        for (key, value) in [
            ("volume", c.volume.to_string()),
            ("play_mode", serde_json::to_string(&c.play_mode)?),
        ] {
            ensure!(put.execute(params![value, key])? == 1)
        }
        if !std::sync::Arc::ptr_eq(&last.eq, &c.eq) {
            c.eq.validate()?;
            save_equalizer(tx, &c.eq, Some(&last.eq))?;
        }
        if c.recent != last.recent {
            save_recent(tx, c)?
        }
        if !std::sync::Arc::ptr_eq(&last.counts, &c.listening) {
            counts(tx, &c.listening, Some(&last.counts))?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::catalog::{Playlist, Rule};
    use crate::storage::{Store, library::Track, tag_index};
    use std::{collections::HashMap, sync::Arc};

    /// Build a complete, muted test profile with the production serializer.
    #[test]
    fn native_profile_fixture() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join(database::NAME);
        let config = Config {
            volume: 0,
            minimize_to_tray: Some(false),
            ..Config::default()
        };
        save(dir.path(), &config, &Moves::new(), false)?;
        let stored = load(&file)?.unwrap();
        assert_eq!(stored.volume, 0);
        assert_eq!(stored.minimize_to_tray, Some(false));
        if std::env::var_os("WAVELEAF_PRINT_TEST_PREFS").is_some() {
            let db = database::open(&file)?.unwrap();
            let mut query = db.prepare("SELECT key,value FROM preferences ORDER BY key")?;
            let rows = query
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            println!("TEST_PREFS={}", serde_json::to_string(&rows)?);
        }
        Ok(())
    }

    fn identity(root: &Path, p: &Path) -> Result<(i64, u64)> {
        let db = database::open(&root.join(database::NAME))?.unwrap();
        Ok(db.query_row(
            "SELECT id,added FROM songs WHERE path=?",
            [path_text(p)?],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    }
    #[test]
    fn moves_remap_order_favorites_and_statistics_in_one_commit() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let (mut store, mut c) = Store::open(tmp.path().to_owned())?;
        let root = store.root.clone();
        let a = root.join("a.wav");
        let b = root.join("b.ogg");
        let track = |p: &Path, added: u64| Track {
            path: p.to_owned(),
            tags: crate::storage::library::Tags {
                added,
                ..Default::default()
            },
            modified: 10,
            size: 20,
            search: String::new(),
        };
        let file = root.join(database::NAME);
        tag_index::store(&file, &[track(&a, 132), track(&b, 457)], || false)?;
        assert!(tag_index::store(&file, &[], || true).is_err());
        let before = identity(&root, &a)?;
        assert_eq!(before.1, 132);
        c.catalog.playlists = vec![
            Playlist {
                name: "合集".into(),
                tracks: vec![a.clone(), b.clone()],
            },
            Playlist {
                name: "留白".into(),
                tracks: vec![],
            },
        ];
        c.catalog
            .orders
            .insert("all".into(), vec![b.clone(), a.clone()]);
        c.catalog.rules.insert(
            "artists".into(),
            Rule {
                descending: true,
                ..Default::default()
            },
        );
        c.catalog.artists.push("艺术家".into());
        c.catalog.albums.push("专辑".into());
        c.favorites.insert(a.clone());
        c.remember(&a);
        Arc::make_mut(&mut c.listening).add(&a, 1731, true);
        store.save(&c)?;
        let moves = HashMap::from([(a.clone(), b.clone()), (b.clone(), a.clone())]);
        c.catalog.relocate(&moves);
        c.favorites = std::collections::BTreeSet::from([b.clone()]);
        c.recent = vec![b.clone()];
        Arc::make_mut(&mut c.listening).move_tracks(&moves);
        store.save_moved(&c, &moves)?;
        assert_eq!(identity(&root, &b)?, before);
        assert_eq!(identity(&root, &a)?.1, 457);
        let (tx, _rx) = async_channel::unbounded();
        store.save_playback(&c, &tx)?;
        store.flush()?;
        Arc::make_mut(&mut c.listening).add(&b, 2413, false);
        c.volume = 81;
        store.save_playback(&c, &tx)?;
        store.flush()?;
        assert_eq!(
            serde_json::to_value(load(&file)?.unwrap())?,
            serde_json::to_value(&c)?
        );
        assert!(database::check(&root)?);
        assert_eq!(database::measure(&root)?.songs, 2);
        database::clear_metadata(&root)?;
        assert_eq!(database::measure(&root)?.songs, 0);
        assert_eq!(identity(&root, &b)?, before);
        assert_eq!(tag_index::read(&file)?.unwrap()[&b].2.added, 132);
        assert_eq!(
            serde_json::to_value(load(&file)?.unwrap())?,
            serde_json::to_value(c)?
        );
        Ok(())
    }

    #[test]
    fn changing_and_clearing_an_eq_curve_does_not_reset_device_profiles() -> Result<()> {
        use crate::domain::equalizer::Curve;
        let t = tempfile::tempdir()?;
        let (mut db, mut c) = crate::storage::Store::open(t.path().join("eq"))?;
        let root = db.root.clone();
        let (notify, _) = async_channel::unbounded();
        let e = std::sync::Arc::make_mut(&mut c.eq);
        e.saved.insert("Soft".into(), Curve::preset(3));
        e.headphones.insert("Set".into(), Curve::preset(7));
        e.route(Some("USB".into()), false);
        e.choose(Some("Set".into()));
        e.toggle_binding();
        db.save_playback(&c, &notify)?;
        db.flush()?;
        for g in 0..100 {
            let e = std::sync::Arc::make_mut(&mut c.eq);
            e.session.current.personal.bands[3].gain = g as f64 / 10.;
            e.remember();
            e.saved.clear();
            db.save_playback(&c, &notify)?;
        }
        db.flush()?;
        database::clear_metadata(&root)?;
        drop(db);
        let (_, actual) = crate::storage::Store::open(root)?;
        assert_eq!(actual.eq, c.eq);
        Ok(())
    }
    #[test]
    fn unknown_values_and_failed_changes_do_not_mutate_the_profile() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join(database::NAME);
        save(tmp.path(), &Default::default(), &Default::default(), false)?;
        let before = std::fs::read(&path)?;
        assert!(
            database::write(&path, false, |tx| {
                tx.execute("DELETE FROM preferences", [])?;
                anyhow::bail!("forced failure")
            })
            .is_err()
        );
        assert_eq!(std::fs::read(&path)?, before);
        database::write(&path, false, |tx| {
            tx.execute("UPDATE preferences SET value='110' WHERE key='volume'", [])?;
            Ok(())
        })?;
        assert!(load(&path).is_err());
        Ok(())
    }
}
