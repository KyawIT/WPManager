use rusqlite::params;
use serde::Serialize;

use super::{now, Db};
use crate::error::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    /// 0 means: change only when the user asks for the next wallpaper.
    pub interval_minutes: u32,
    pub shuffle: bool,
    pub items: Vec<i64>,
}

fn clean_name(name: &str) -> Result<&str> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 80 {
        return Err(Error::msg("A playlist name needs 1 to 80 characters"));
    }
    Ok(n)
}

impl Db {
    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        let c = self.conn();
        let mut q = c.prepare_cached(
            "SELECT id, name, interval_minutes, shuffle FROM playlists ORDER BY name COLLATE NOCASE",
        )?;
        let mut lists: Vec<Playlist> = q
            .query_map([], |r| {
                Ok(Playlist {
                    id: r.get(0)?, name: r.get(1)?, interval_minutes: r.get(2)?, shuffle: r.get(3)?,
                    items: vec![],
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut q = c.prepare_cached(
            "SELECT wallpaper_id FROM playlist_items WHERE playlist_id = ?1 ORDER BY position",
        )?;
        for l in &mut lists {
            l.items = q.query_map([l.id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        }
        Ok(lists)
    }

    pub fn create_playlist(&self, name: &str) -> Result<i64> {
        let c = self.conn();
        c.execute(
            "INSERT INTO playlists (name, created_at) VALUES (?1, ?2)",
            params![clean_name(name)?, now()],
        )?;
        Ok(c.last_insert_rowid())
    }

    pub fn update_playlist(&self, id: i64, name: &str, minutes: u32, shuffle: bool) -> Result<()> {
        self.conn().execute(
            "UPDATE playlists SET name = ?2, interval_minutes = ?3, shuffle = ?4 WHERE id = ?1",
            params![id, clean_name(name)?, minutes, shuffle],
        )?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: i64) -> Result<()> {
        self.conn().execute("DELETE FROM playlists WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Replaces the contents; used for adding, removing and reordering.
    pub fn set_playlist_items(&self, id: i64, items: &[i64]) -> Result<()> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        tx.execute("DELETE FROM playlist_items WHERE playlist_id = ?1", [id])?;
        for (i, w) in items.iter().enumerate() {
            tx.execute(
                "INSERT OR IGNORE INTO playlist_items VALUES (?1, ?2, ?3)",
                params![id, w, i as i64],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::library::sample;

    #[test]
    fn keeps_order_and_drops_removed_wallpapers() {
        let db = Db::in_memory();
        let ids: Vec<i64> =
            ["a", "b", "c"].map(|p| db.add_wallpaper(&sample(p)).unwrap()).to_vec();
        let list = db.create_playlist("  Evening ").unwrap();
        db.set_playlist_items(list, &[ids[2], ids[0], ids[1], ids[2]]).unwrap();
        let p = &db.playlists().unwrap()[0];
        assert_eq!((p.name.as_str(), p.items.clone()), ("Evening", vec![ids[2], ids[0], ids[1]]));
        db.remove_wallpaper(ids[0]).unwrap();
        assert_eq!(db.playlists().unwrap()[0].items, [ids[2], ids[1]]);
        db.delete_playlist(list).unwrap();
        assert!(db.playlists().unwrap().is_empty());
    }

    #[test]
    fn rejects_empty_names() {
        assert!(Db::in_memory().create_playlist("  ").is_err());
    }
}
