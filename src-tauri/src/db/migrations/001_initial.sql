CREATE TABLE wallpapers (
    id             INTEGER PRIMARY KEY,
    path           TEXT    NOT NULL UNIQUE COLLATE NOCASE,
    kind           TEXT    NOT NULL CHECK (kind IN ('image', 'video')),
    file_name      TEXT    NOT NULL,
    width          INTEGER,
    height         INTEGER,
    duration       REAL,
    file_size      INTEGER NOT NULL,
    thumbnail      TEXT,
    favorite       INTEGER NOT NULL DEFAULT 0,
    imported_at    INTEGER NOT NULL,
    last_used_at   INTEGER
);

-- Every monitor ever seen, so assignments of disconnected displays stay understandable.
CREATE TABLE monitors (
    id          TEXT PRIMARY KEY,
    name        TEXT    NOT NULL,
    is_primary  INTEGER NOT NULL,
    x           INTEGER NOT NULL,
    y           INTEGER NOT NULL,
    width       INTEGER NOT NULL,
    height      INTEGER NOT NULL,
    dpi         INTEGER NOT NULL,
    last_seen   INTEGER NOT NULL
);

-- monitor_id is '*' for wallpapers shared by all displays, so it cannot be a foreign key.
CREATE TABLE assignments (
    mode          TEXT    NOT NULL CHECK (mode IN ('sync', 'independent', 'span')),
    monitor_id    TEXT    NOT NULL,
    wallpaper_id  INTEGER NOT NULL REFERENCES wallpapers (id) ON DELETE CASCADE,
    fit           TEXT    NOT NULL,
    PRIMARY KEY (mode, monitor_id)
);

CREATE TABLE settings (
    key    TEXT PRIMARY KEY,
    value  TEXT NOT NULL
);

CREATE TABLE playlists (
    id                INTEGER PRIMARY KEY,
    name              TEXT    NOT NULL,
    interval_minutes  INTEGER NOT NULL DEFAULT 30,
    shuffle           INTEGER NOT NULL DEFAULT 0,
    created_at        INTEGER NOT NULL
);

CREATE TABLE playlist_items (
    playlist_id   INTEGER NOT NULL REFERENCES playlists (id) ON DELETE CASCADE,
    wallpaper_id  INTEGER NOT NULL REFERENCES wallpapers (id) ON DELETE CASCADE,
    position      INTEGER NOT NULL,
    PRIMARY KEY (playlist_id, wallpaper_id)
);
CREATE INDEX playlist_items_order ON playlist_items (playlist_id, position);
