//! SQLite persistence. The only place that contains SQL.

mod library;
mod playlists;
mod settings;

use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;

use crate::error::{Error, Result};

pub use library::{NewWallpaper, Wallpaper};
pub use playlists::Playlist;
pub use settings::{Settings, Theme};

/// Applied in order; the index + 1 is stored in `PRAGMA user_version`. Never edit a released one.
const MIGRATIONS: &[&str] = &[include_str!("migrations/001_initial.sql")];

pub struct Db(Mutex<Connection>);

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn in_memory() -> Self {
        Self::init(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn init(mut c: Connection) -> Result<Self> {
        c.pragma_update(None, "journal_mode", "WAL")?;
        c.pragma_update(None, "synchronous", "NORMAL")?;
        c.pragma_update(None, "foreign_keys", true)?;
        migrate(&mut c, MIGRATIONS)?;
        Ok(Self(Mutex::new(c)))
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        // A panic while holding the lock cannot leave a transaction open: rusqlite rolls back.
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

fn migrate(c: &mut Connection, migrations: &[&str]) -> Result<()> {
    let version: usize = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version > migrations.len() {
        return Err(Error::msg("The database was created by a newer version of WPManager"));
    }
    for (i, sql) in migrations.iter().enumerate().skip(version) {
        let tx = c.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i + 1)?;
        tx.commit()?;
        tracing::info!("database migrated to version {}", i + 1);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_run_once_and_in_order() {
        let mut c = Connection::open_in_memory().unwrap();
        let steps = ["CREATE TABLE a (x)", "ALTER TABLE a ADD COLUMN y"];
        migrate(&mut c, &steps[..1]).unwrap();
        c.execute("INSERT INTO a VALUES (1)", []).unwrap();
        migrate(&mut c, &steps).unwrap();
        migrate(&mut c, &steps).unwrap();
        let n: i64 = c.query_row("SELECT count(*) FROM a WHERE y IS NULL", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn failed_migration_is_rolled_back() {
        let mut c = Connection::open_in_memory().unwrap();
        assert!(migrate(&mut c, &["CREATE TABLE a (x); NONSENSE"]).is_err());
        let v: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0)).unwrap();
        assert_eq!(v, 0);
        migrate(&mut c, &["CREATE TABLE a (x)"]).unwrap();
    }

    #[test]
    fn refuses_a_newer_database() {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "user_version", 9).unwrap();
        assert!(migrate(&mut c, MIGRATIONS).is_err());
    }
}
