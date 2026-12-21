PRAGMA application_id = 0x57415645;
PRAGMA user_version = 1;

-- The preferences table contains individual settings, never library data.
CREATE TABLE preferences (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
-- Exclude correction profiles, listening curves and device bindings from
-- every tag reset. One row per named profile for independent updates.
CREATE TABLE eq_presets (name TEXT PRIMARY KEY, curve TEXT NOT NULL) STRICT;
CREATE TABLE eq_headphones (name TEXT PRIMARY KEY, curve TEXT NOT NULL) STRICT;
CREATE TABLE eq_devices (name TEXT PRIMARY KEY, chain TEXT NOT NULL) STRICT;
CREATE TABLE roots (position INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE) STRICT;
-- Paths can be offline, removed from a scan, or renamed. The key and the
-- first scan date are independent of the replaceable tag cache.
CREATE TABLE songs (
    id INTEGER PRIMARY KEY,
    path TEXT NOT NULL UNIQUE,
    added INTEGER NOT NULL DEFAULT 0,
    present INTEGER NOT NULL DEFAULT 0 CHECK(present IN (0,1))
) STRICT;
CREATE TABLE metadata (
    song INTEGER PRIMARY KEY REFERENCES songs ON DELETE CASCADE,
    size INTEGER NOT NULL, modified INTEGER NOT NULL, title TEXT NOT NULL,
    artist TEXT NOT NULL, album TEXT NOT NULL, album_artist TEXT NOT NULL,
    year INTEGER NOT NULL, disc INTEGER NOT NULL, track INTEGER NOT NULL,
    channels INTEGER NOT NULL, encoding TEXT NOT NULL, unreadable INTEGER NOT NULL,
    partial INTEGER NOT NULL, millis INTEGER NOT NULL, rate INTEGER NOT NULL,
    bits INTEGER NOT NULL, kbps INTEGER NOT NULL
) STRICT;
CREATE TABLE favorites (song INTEGER PRIMARY KEY REFERENCES songs ON DELETE CASCADE) STRICT;
CREATE TABLE recent (
    position INTEGER PRIMARY KEY, song INTEGER NOT NULL UNIQUE REFERENCES songs ON DELETE CASCADE
) STRICT;
CREATE TABLE playlists (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE) STRICT;
CREATE TABLE playlist_items (
    list INTEGER NOT NULL REFERENCES playlists ON DELETE CASCADE,
    position INTEGER NOT NULL, song INTEGER NOT NULL REFERENCES songs ON DELETE CASCADE,
    PRIMARY KEY (list,position), UNIQUE(list,song)
) STRICT;
CREATE TABLE sort_rules (context TEXT PRIMARY KEY, rule TEXT NOT NULL) STRICT;
CREATE TABLE song_order (
    context TEXT NOT NULL, position INTEGER NOT NULL,
    song INTEGER NOT NULL REFERENCES songs ON DELETE CASCADE,
    PRIMARY KEY (context,position), UNIQUE(context,song)
) STRICT;
CREATE TABLE group_order (
    category TEXT NOT NULL CHECK(category IN ('artist','album')), position INTEGER NOT NULL,
    name TEXT NOT NULL, PRIMARY KEY (category,position), UNIQUE(category,name)
) STRICT;

-- Keep lifetime counters even when detailed calendar rows expire.
CREATE TABLE listening (
    song INTEGER PRIMARY KEY REFERENCES songs ON DELETE CASCADE,
    plays INTEGER NOT NULL, millis INTEGER NOT NULL
) STRICT;
CREATE TABLE song_days (
    song INTEGER NOT NULL REFERENCES listening ON DELETE CASCADE, day INTEGER NOT NULL,
    plays INTEGER NOT NULL, millis INTEGER NOT NULL, PRIMARY KEY(song,day)
) STRICT;
CREATE TABLE hours (
    hour INTEGER PRIMARY KEY CHECK(hour BETWEEN 0 AND 23), millis INTEGER NOT NULL
) STRICT;
CREATE TABLE daily_hours (
    day INTEGER NOT NULL, hour INTEGER NOT NULL CHECK(hour BETWEEN 0 AND 23),
    millis INTEGER NOT NULL, PRIMARY KEY(day,hour)
) STRICT;
