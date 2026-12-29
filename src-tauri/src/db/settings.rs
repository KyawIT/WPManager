use rusqlite::{params, OptionalExtension};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{Map, Value};

use super::Db;
use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Dark,
    Light,
    System,
}

/// User preferences. Each field is one row in `settings`, stored as JSON.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub start_with_windows: bool,
    pub close_to_tray: bool,
    pub launch_minimized: bool,
    pub restore_on_launch: bool,
    pub pause_on_fullscreen: bool,
    pub pause_on_battery: bool,
    pub hardware_acceleration: bool,
    pub theme: Theme,
    /// `system` or `#rrggbb`.
    pub accent: String,
    pub loop_video: bool,
    pub muted: bool,
    /// 0 to 100.
    pub volume: u8,
    pub resume_after_sleep: bool,
    pub auto_update: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            start_with_windows: false,
            close_to_tray: true,
            launch_minimized: false,
            restore_on_launch: true,
            pause_on_fullscreen: true,
            pause_on_battery: true,
            hardware_acceleration: true,
            theme: Theme::Dark,
            accent: "system".into(),
            loop_video: true,
            muted: true,
            volume: 50,
            resume_after_sleep: true,
            auto_update: true,
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<()> {
        let hex = self.accent.strip_prefix('#');
        let ok = hex.is_some_and(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()));
        if self.accent != "system" && !ok {
            return Err(Error::msg("The accent colour is not valid"));
        }
        if self.volume > 100 {
            return Err(Error::msg("The volume has to be between 0 and 100"));
        }
        Ok(())
    }
}

const PREFIX: &str = "pref.";

impl Db {
    pub fn settings(&self) -> Result<Settings> {
        let c = self.conn();
        let mut q = c.prepare_cached("SELECT key, value FROM settings WHERE key LIKE 'pref.%'")?;
        let rows: Vec<(String, String)> =
            q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        let mut merged = to_map(&Settings::default())?;
        for (k, v) in rows {
            let name = k.trim_start_matches(PREFIX);
            let Ok(value) = serde_json::from_str::<Value>(&v) else {
                tracing::warn!("setting {name} is unreadable; using the default");
                continue;
            };
            // Try each value alone, so one bad row cannot reset the others.
            let mut candidate = merged.clone();
            candidate.insert(name.into(), value);
            match serde_json::from_value::<Settings>(Value::Object(candidate.clone())) {
                Ok(_) => merged = candidate,
                Err(e) => tracing::warn!("setting {name} is invalid ({e}); using the default"),
            }
        }
        serde_json::from_value(Value::Object(merged)).map_err(|e| Error::msg(e.to_string()))
    }

    pub fn save_settings(&self, s: &Settings) -> Result<()> {
        s.validate()?;
        let mut c = self.conn();
        let tx = c.transaction()?;
        for (k, v) in to_map(s)? {
            tx.execute(
                "INSERT OR REPLACE INTO settings VALUES (?1, ?2)",
                params![format!("{PREFIX}{k}"), v.to_string()],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Internal state such as the active mode; kept apart from user preferences.
    pub fn state<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let text: Option<String> = self
            .conn()
            .query_row("SELECT value FROM settings WHERE key = ?1", [format!("state.{key}")], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(text.and_then(|t| {
            serde_json::from_str(&t)
                .inspect_err(|e| tracing::warn!("state {key} is unreadable: {e}"))
                .ok()
        }))
    }

    pub fn set_state<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let text = serde_json::to_string(value).map_err(|e| Error::msg(e.to_string()))?;
        self.conn().execute(
            "INSERT OR REPLACE INTO settings VALUES (?1, ?2)",
            params![format!("state.{key}"), text],
        )?;
        Ok(())
    }
}

fn to_map(s: &Settings) -> Result<Map<String, Value>> {
    match serde_json::to_value(s) {
        Ok(Value::Object(m)) => Ok(m),
        Ok(_) => Err(Error::msg("Settings did not serialise to an object")),
        Err(e) => Err(Error::msg(e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let db = Db::in_memory();
        assert_eq!(db.settings().unwrap(), Settings::default());
        let s = Settings { volume: 7, theme: Theme::Light, accent: "#12abEF".into(), ..Default::default() };
        db.save_settings(&s).unwrap();
        assert_eq!(db.settings().unwrap(), s);
    }

    #[test]
    fn one_bad_row_does_not_reset_the_rest() {
        let db = Db::in_memory();
        db.save_settings(&Settings { volume: 7, ..Default::default() }).unwrap();
        db.conn().execute("UPDATE settings SET value = '\"purple\"' WHERE key = 'pref.theme'", []).unwrap();
        let s = db.settings().unwrap();
        assert_eq!((s.volume, s.theme), (7, Theme::Dark));
    }

    #[test]
    fn rejects_invalid_values() {
        let db = Db::in_memory();
        for bad in ["red", "#12", "#12345g", "#é12345"] {
            assert!(db.save_settings(&Settings { accent: bad.into(), ..Default::default() }).is_err());
        }
        assert!(db.save_settings(&Settings { volume: 101, ..Default::default() }).is_err());
    }

    #[test]
    fn state_is_separate_from_preferences() {
        let db = Db::in_memory();
        db.set_state("mode", &"span").unwrap();
        assert_eq!(db.state::<String>("mode").unwrap().as_deref(), Some("span"));
        assert_eq!(db.state::<String>("other").unwrap(), None);
        assert_eq!(db.settings().unwrap(), Settings::default());
    }
}
