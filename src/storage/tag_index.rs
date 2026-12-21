//! Only metadata is disposable. Neither removing a library root nor flushing
//! the index changes a song's identity or original date of discovery.
use super::{
    database,
    library::{Cache, Tags, Track},
    profile::path_text,
};
use anyhow::{Result, ensure};
use rusqlite::params;
use std::path::{Path, PathBuf};

pub(super) fn read(path: &Path) -> Result<Option<Cache>> {
    let Some(db) = database::open(path)? else {
        return Ok(None);
    };
    let mut stmt=db.prepare("SELECT s.path,s.added,m.size,m.modified,m.title,m.artist,m.album,
        m.album_artist,m.year,m.disc,m.track,m.channels,m.encoding,m.unreadable,m.partial,
        m.millis,m.rate,m.bits,m.kbps FROM songs s LEFT JOIN metadata m ON m.song=s.id WHERE s.present=1")?;
    let mut result = Cache::new();
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let p = PathBuf::from(row.get::<_, String>(0)?);
        let added = row.get(1)?;
        let item = if let Some(size) = row.get::<_, Option<u64>>(2)? {
            let tags = Tags {
                added,
                title: row.get(4)?,
                artist: row.get(5)?,
                album: row.get(6)?,
                album_artist: row.get(7)?,
                year: row.get(8)?,
                disc: row.get(9)?,
                number: row.get(10)?,
                channels: row.get(11)?,
                encoding: serde_json::from_str(&row.get::<_, String>(12)?)?,
                unreadable: row.get(13)?,
                partial: row.get(14)?,
                millis: row.get(15)?,
                rate: row.get(16)?,
                bits: row.get(17)?,
                kbps: row.get(18)?,
            };
            (size, row.get(3)?, tags)
        } else {
            (
                0,
                0,
                Tags {
                    added,
                    ..Default::default()
                },
            )
        };
        ensure!(p.is_absolute() && result.insert(p, item).is_none());
    }
    Ok(Some(result))
}

#[cfg(test)]
pub(super) fn store(path: &Path, tracks: &[Track], cancelled: impl Fn() -> bool) -> Result<()> {
    publish(path, tracks, false, cancelled)
}
pub(super) fn publish(
    path: &Path,
    tracks: &[Track],
    force: bool,
    cancelled: impl Fn() -> bool,
) -> Result<()> {
    database::write(path, false, |tx| {
        ensure!(!cancelled());
        tx.execute_batch("CREATE TEMP TABLE seen(id INTEGER PRIMARY KEY);")?;
        let mut put_song=tx.prepare("INSERT INTO songs(path,added,present) VALUES(?,?,1)
            ON CONFLICT(path) DO UPDATE SET present=1,added=CASE WHEN added=0 THEN excluded.added ELSE added END RETURNING id")?;
        if force {
            tx.execute("DELETE FROM metadata", [])?;
        }
        let mut unchanged=tx.prepare("SELECT 1 FROM metadata WHERE song=? AND size=? AND modified=? AND modified>0 AND unreadable=0 AND millis>0")?;
        let mut mark = tx.prepare("INSERT INTO seen VALUES(?)")?;
        let mut put=tx.prepare("INSERT OR REPLACE INTO metadata
            (song,size,modified,title,artist,album,album_artist,year,disc,track,channels,encoding,unreadable,partial,millis,rate,bits,kbps)
            VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)")?;
        for track in tracks {
            ensure!(!cancelled());
            let tags = &track.tags;
            let id: i64 =
                put_song.query_row(params![path_text(&track.path)?, tags.added], |r| r.get(0))?;
            mark.execute([id])?;
            if unchanged.exists(params![id, track.size, track.modified])? {
                continue;
            }
            put.execute(params![
                id,
                track.size,
                track.modified,
                tags.title,
                tags.artist,
                tags.album,
                tags.album_artist,
                tags.year,
                tags.disc,
                tags.number,
                tags.channels,
                serde_json::to_string(&tags.encoding)?,
                tags.unreadable,
                tags.partial,
                tags.millis,
                tags.rate,
                tags.bits,
                tags.kbps
            ])?;
        }
        tx.execute_batch(
            "UPDATE songs SET present=0 WHERE present=1 AND id NOT IN (SELECT id FROM seen);
            DELETE FROM metadata WHERE song NOT IN (SELECT id FROM seen);",
        )?;
        ensure!(!cancelled());
        Ok(())
    })
}

pub(super) fn dates(path: &Path) -> Result<std::collections::HashMap<PathBuf, u64>> {
    let Some(db) = database::open(path)? else {
        return Ok(Default::default());
    };
    Ok(db
        .prepare("SELECT path,added FROM songs WHERE present=0 AND added>0")?
        .query_map([], |r| {
            Ok((PathBuf::from(r.get::<_, String>(0)?), r.get(1)?))
        })?
        .collect::<rusqlite::Result<_>>()?)
}
