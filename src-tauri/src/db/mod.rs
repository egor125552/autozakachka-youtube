pub mod migrations;
pub mod models;

use rusqlite::Connection;
use std::path::Path;
use std::sync::Mutex;

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    /// Create a new Database instance. Opens (or creates) the SQLite file at `db_path`
    /// and enables WAL journal mode for better concurrent read performance.
    pub fn new(db_path: &Path) -> Result<Self, rusqlite::Error> {
        let conn = Connection::open(db_path)?;

        // Enable WAL mode for better concurrent access from Tauri command handlers
        conn.execute_batch("PRAGMA journal_mode=WAL;")?;
        // Foreign keys must be enabled explicitly in SQLite
        conn.execute_batch("PRAGMA foreign_keys=ON;")?;

        let db = Self {
            conn: Mutex::new(conn),
        };

        // Run any pending migrations
        db.run_migrations()?;

        Ok(db)
    }

    /// Create an in-memory database (useful for tests)
    #[cfg(test)]
    pub fn new_in_memory() -> Result<Self, rusqlite::Error> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys=ON;")?;

        let db = Self {
            conn: Mutex::new(conn),
        };

        db.run_migrations()?;

        Ok(db)
    }

    /// Get a reference to the underlying connection (holds the lock).
    /// Prefer using specific methods on Database rather than accessing conn directly.
    pub fn conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().expect("Database lock poisoned")
    }

    /// Run all pending SQL migrations
    fn run_migrations(&self) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().expect("Database lock poisoned");
        migrations::run_migrations(&conn)
    }
}
