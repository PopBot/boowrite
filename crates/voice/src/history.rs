//! Every dictation, kept in one file on this computer.

use std::path::Path;

use anyhow::Result;
use rusqlite::{Connection, Row, params};
use serde::Serialize;

pub struct History {
    db: Connection,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub id: i64,
    /// Milliseconds since 1970.
    pub at: i64,
    /// The app you dictated into.
    pub app: String,
    /// What the speech engine heard.
    pub said: String,
    /// What was typed.
    pub written: String,
}

impl History {
    pub fn open(file: &Path) -> Result<Self> {
        Self::prepare(Connection::open(file)?)
    }

    fn prepare(db: Connection) -> Result<Self> {
        // Overwrite deleted text in the file, so deleting really removes it.
        db.execute_batch(
            "PRAGMA secure_delete = ON;
             CREATE TABLE IF NOT EXISTS dictation (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 at INTEGER NOT NULL,
                 app TEXT NOT NULL,
                 said TEXT NOT NULL,
                 written TEXT NOT NULL
             );",
        )?;
        Ok(Self { db })
    }

    pub fn add(&self, at: i64, app: &str, said: &str, written: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO dictation (at, app, said, written) VALUES (?1, ?2, ?3, ?4)",
            params![at, app, said, written],
        )?;
        Ok(())
    }

    /// Newest first. `before` continues after the last entry already shown.
    pub fn find(&self, search: &str, before: Option<i64>, count: u32) -> Result<Vec<Entry>> {
        let escaped = search.trim().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        let mut query = self.db.prepare_cached(
            "SELECT id, at, app, said, written FROM dictation
             WHERE id < ?1 AND (written LIKE ?2 ESCAPE '\\' OR said LIKE ?2 ESCAPE '\\' OR app LIKE ?2 ESCAPE '\\')
             ORDER BY id DESC LIMIT ?3",
        )?;
        let entry = |row: &Row| {
            Ok(Entry {
                id: row.get(0)?,
                at: row.get(1)?,
                app: row.get(2)?,
                said: row.get(3)?,
                written: row.get(4)?,
            })
        };
        let found = query
            .query_map(params![before.unwrap_or(i64::MAX), format!("%{escaped}%"), count], entry)?;
        Ok(found.collect::<rusqlite::Result<_>>()?)
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM dictation WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn delete_all(&self) -> Result<()> {
        self.db.execute("DELETE FROM dictation", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> History {
        let history = History::prepare(Connection::open_in_memory().unwrap()).unwrap();
        history.add(1, "Notes", "um buy milk", "Buy milk.").unwrap();
        history.add(2, "Mail", "it is 100% done", "It is 100% done.").unwrap();
        history.add(3, "Notes", "call sam", "Call Sam.").unwrap();
        history
    }

    fn texts(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|entry| entry.written.as_str()).collect()
    }

    #[test]
    fn newest_first_in_pages() {
        let history = sample();
        let first = history.find("", None, 2).unwrap();
        assert_eq!(texts(&first), ["Call Sam.", "It is 100% done."]);
        assert_eq!(texts(&history.find("", Some(first[1].id), 2).unwrap()), ["Buy milk."]);
    }

    #[test]
    fn searches_words_apps_and_symbols_literally() {
        let history = sample();
        assert_eq!(texts(&history.find("MILK", None, 9).unwrap()), ["Buy milk."]);
        assert_eq!(history.find("notes", None, 9).unwrap().len(), 2);
        assert_eq!(texts(&history.find("100%", None, 9).unwrap()), ["It is 100% done."]);
        assert!(history.find("_", None, 9).unwrap().is_empty());
        assert!(history.find("' OR 1=1 --", None, 9).unwrap().is_empty());
    }

    #[test]
    fn deletes_one_or_all() {
        let history = sample();
        let newest = history.find("", None, 1).unwrap()[0].id;
        history.delete(newest).unwrap();
        assert_eq!(history.find("", None, 9).unwrap().len(), 2);
        history.delete_all().unwrap();
        assert!(history.find("", None, 9).unwrap().is_empty());
    }
}
