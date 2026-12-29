//! Wallpapers, monitors and assignments.

use rusqlite::{params, OptionalExtension, Row};
use serde::Serialize;

use super::{now, Db};
use crate::core::fit::FitMode;
use crate::core::modes::{Assignment, Assignments, MediaKind, WallpaperMode};
use crate::error::{Error, Result};
use crate::platform::monitors::Monitor;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wallpaper {
    pub id: i64,
    pub path: String,
    pub kind: MediaKind,
    pub file_name: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration: Option<f64>,
    pub file_size: i64,
    pub thumbnail: Option<String>,
    pub favorite: bool,
    pub imported_at: i64,
    pub last_used_at: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct NewWallpaper {
    pub path: String,
    pub kind: MediaKind,
    pub file_name: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration: Option<f64>,
    pub file_size: i64,
    pub thumbnail: Option<String>,
}

fn kind_str(k: MediaKind) -> &'static str {
    match k {
        MediaKind::Image => "image",
        MediaKind::Video => "video",
    }
}

fn read(r: &Row) -> rusqlite::Result<Wallpaper> {
    let kind: String = r.get("kind")?;
    Ok(Wallpaper {
        id: r.get("id")?,
        path: r.get("path")?,
        kind: if kind == "video" { MediaKind::Video } else { MediaKind::Image },
        file_name: r.get("file_name")?,
        width: r.get("width")?,
        height: r.get("height")?,
        duration: r.get("duration")?,
        file_size: r.get("file_size")?,
        thumbnail: r.get("thumbnail")?,
        favorite: r.get("favorite")?,
        imported_at: r.get("imported_at")?,
        last_used_at: r.get("last_used_at")?,
    })
}

impl Db {
    pub fn wallpapers(&self) -> Result<Vec<Wallpaper>> {
        let c = self.conn();
        let mut q = c.prepare_cached("SELECT * FROM wallpapers ORDER BY imported_at DESC, id DESC")?;
        let rows = q.query_map([], read)?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn wallpaper(&self, id: i64) -> Result<Wallpaper> {
        self.conn()
            .query_row("SELECT * FROM wallpapers WHERE id = ?1", [id], read)
            .optional()?
            .ok_or_else(|| Error::msg("This wallpaper is no longer in your library"))
    }

    pub fn has_path(&self, path: &str) -> Result<bool> {
        Ok(self.conn().query_row(
            "SELECT EXISTS (SELECT 1 FROM wallpapers WHERE path = ?1)", [path], |r| r.get(0),
        )?)
    }

    pub fn add_wallpaper(&self, w: &NewWallpaper) -> Result<i64> {
        let c = self.conn();
        c.execute(
            "INSERT INTO wallpapers
               (path, kind, file_name, width, height, duration, file_size, thumbnail, imported_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                w.path, kind_str(w.kind), w.file_name, w.width, w.height, w.duration, w.file_size,
                w.thumbnail, now()
            ],
        )?;
        Ok(c.last_insert_rowid())
    }

    /// Points an entry at another file (after the original was moved) and refreshes its metadata.
    pub fn relocate_wallpaper(&self, id: i64, w: &NewWallpaper) -> Result<()> {
        self.conn().execute(
            "UPDATE wallpapers SET path = ?2, file_name = ?3, width = ?4, height = ?5,
                    duration = ?6, file_size = ?7, thumbnail = ?8 WHERE id = ?1",
            params![
                id, w.path, w.file_name, w.width, w.height, w.duration, w.file_size, w.thumbnail
            ],
        )?;
        Ok(())
    }

    pub fn set_thumbnail(&self, id: i64, path: Option<&str>) -> Result<()> {
        self.conn().execute("UPDATE wallpapers SET thumbnail = ?2 WHERE id = ?1", params![id, path])?;
        Ok(())
    }

    pub fn set_favorite(&self, id: i64, on: bool) -> Result<()> {
        self.conn().execute("UPDATE wallpapers SET favorite = ?2 WHERE id = ?1", params![id, on])?;
        Ok(())
    }

    pub fn mark_used(&self, id: i64) -> Result<()> {
        self.conn()
            .execute("UPDATE wallpapers SET last_used_at = ?2 WHERE id = ?1", params![id, now()])?;
        Ok(())
    }

    /// Also removes its assignments and playlist entries.
    pub fn remove_wallpaper(&self, id: i64) -> Result<()> {
        self.conn().execute("DELETE FROM wallpapers WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn remember_monitors(&self, monitors: &[Monitor]) -> Result<()> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        for m in monitors {
            tx.execute(
                "INSERT INTO monitors VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT (id) DO UPDATE SET name = ?2, is_primary = ?3, x = ?4, y = ?5,
                     width = ?6, height = ?7, dpi = ?8, last_seen = ?9",
                params![
                    m.id, m.name, m.primary, m.rect.x, m.rect.y, m.rect.width, m.rect.height, m.dpi,
                    now()
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Names of monitors that have an independent assignment but are not in `connected`.
    pub fn disconnected_with_assignment(&self, connected: &[Monitor]) -> Result<Vec<(String, String)>> {
        let c = self.conn();
        let mut q = c.prepare_cached(
            "SELECT m.id, m.name FROM monitors m
             JOIN assignments a ON a.monitor_id = m.id AND a.mode = 'independent' ORDER BY m.name",
        )?;
        let all: Vec<(String, String)> =
            q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(all.into_iter().filter(|(id, _)| !connected.iter().any(|m| m.id == *id)).collect())
    }

    pub fn assignments(&self, mode: WallpaperMode) -> Result<Assignments> {
        let c = self.conn();
        let mut q = c.prepare_cached(
            "SELECT monitor_id, wallpaper_id, fit FROM assignments WHERE mode = ?1",
        )?;
        let rows = q
            .query_map([mode.as_str()], |r| {
                let fit: String = r.get(2)?;
                let fit = FitMode::parse(&fit).unwrap_or_default();
                Ok((r.get(0)?, Assignment { wallpaper_id: r.get(1)?, fit }))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn set_assignment(&self, mode: WallpaperMode, monitor: &str, a: Assignment) -> Result<()> {
        self.conn().execute(
            "INSERT OR REPLACE INTO assignments VALUES (?1, ?2, ?3, ?4)",
            params![mode.as_str(), monitor, a.wallpaper_id, a.fit.as_str()],
        )?;
        Ok(())
    }

    pub fn replace_assignments(&self, mode: WallpaperMode, all: &Assignments) -> Result<()> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        tx.execute("DELETE FROM assignments WHERE mode = ?1", [mode.as_str()])?;
        for (monitor, a) in all {
            tx.execute(
                "INSERT INTO assignments VALUES (?1, ?2, ?3, ?4)",
                params![mode.as_str(), monitor, a.wallpaper_id, a.fit.as_str()],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
pub(crate) fn sample(path: &str) -> NewWallpaper {
    NewWallpaper {
        path: path.into(),
        kind: MediaKind::Video,
        file_name: path.into(),
        width: Some(1920),
        height: Some(1080),
        duration: Some(4.2),
        file_size: 10,
        thumbnail: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_unique_ignoring_case() {
        let db = Db::in_memory();
        db.add_wallpaper(&sample(r"C:\A.mp4")).unwrap();
        assert!(db.has_path(r"c:\a.MP4").unwrap());
        assert!(db.add_wallpaper(&sample(r"c:\a.mp4")).is_err());
    }

    #[test]
    fn assignments_are_separate_per_mode_and_monitor() {
        let db = Db::in_memory();
        let a = db.add_wallpaper(&sample("a")).unwrap();
        let b = db.add_wallpaper(&sample("b")).unwrap();
        let of = |id| Assignment { wallpaper_id: id, fit: FitMode::Fit };
        let ind = WallpaperMode::Independent;
        db.set_assignment(ind, "M1", of(a)).unwrap();
        db.set_assignment(ind, "M2", of(a)).unwrap();
        db.set_assignment(ind, "M2", of(b)).unwrap();
        db.set_assignment(WallpaperMode::Span, "*", of(b)).unwrap();
        let got = db.assignments(ind).unwrap();
        assert_eq!((got["M1"], got["M2"]), (of(a), of(b)));
        db.remove_wallpaper(b).unwrap();
        assert_eq!(db.assignments(ind).unwrap().len(), 1);
        assert!(db.assignments(WallpaperMode::Span).unwrap().is_empty());
    }

    #[test]
    fn relocating_keeps_identity() {
        let db = Db::in_memory();
        let id = db.add_wallpaper(&sample("old")).unwrap();
        db.set_favorite(id, true).unwrap();
        db.relocate_wallpaper(id, &sample("new")).unwrap();
        let w = db.wallpaper(id).unwrap();
        assert_eq!((w.path.as_str(), w.favorite), ("new", true));
    }
}
