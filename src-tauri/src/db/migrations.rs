use rusqlite::Connection;
use std::fs;
use std::path::Path;

/// Table that tracks which migrations have been applied
const MIGRATIONS_TABLE: &str = "
CREATE TABLE IF NOT EXISTS _schema_migrations (
    version INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    applied_at TEXT NOT NULL DEFAULT (datetime('now'))
);
";

/// Embedded migrations — add new ones here as the app grows.
/// Each entry is (version_number, name, sql_content).
/// The version number must be unique and increasing.
fn embedded_migrations() -> Vec<(u32, &'static str, &'static str)> {
    vec![(
        1,
        "001_initial",
        include_str!("../../migrations/001_initial.sql"),
    )]
}

/// Run all pending migrations against the given connection.
/// Uses a `_schema_migrations` table to track applied versions.
pub fn run_migrations(conn: &Connection) -> Result<(), rusqlite::Error> {
    // Ensure the migrations tracking table exists
    conn.execute_batch(MIGRATIONS_TABLE)?;

    let applied = get_applied_versions(conn)?;
    let migrations = embedded_migrations();

    for (version, name, sql) in migrations {
        if applied.contains(&version) {
            continue;
        }

        // Execute the migration inside a transaction
        conn.execute_batch("BEGIN TRANSACTION;")?;
        match conn.execute_batch(sql) {
            Ok(_) => {
                conn.execute(
                    "INSERT INTO _schema_migrations (version, name) VALUES (?1, ?2)",
                    rusqlite::params![version, name],
                )?;
                conn.execute_batch("COMMIT;")?;
                println!("Applied migration {}: {}", version, name);
            }
            Err(e) => {
                conn.execute_batch("ROLLBACK;")?;
                eprintln!("Migration {} ({}) failed: {}", version, name, e);
                return Err(e);
            }
        }
    }

    Ok(())
}

/// Read SQL files from an external migrations directory and run them.
/// This is an alternative to embedded_migrations() for development scenarios.
pub fn run_migrations_from_dir(
    conn: &Connection,
    migrations_dir: &Path,
) -> Result<(), rusqlite::Error> {
    conn.execute_batch(MIGRATIONS_TABLE)?;
    let applied = get_applied_versions(conn)?;

    if !migrations_dir.exists() {
        return Ok(()); // No migrations directory — nothing to do
    }

    let mut entries: Vec<_> = fs::read_dir(migrations_dir)
        .map_err(|e| rusqlite::Error::InvalidParameterName(format!("Cannot read migrations dir: {}", e)))?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().map_or(false, |ext| ext == "sql"))
        .collect();

    // Sort by filename for deterministic order
    entries.sort_by_key(|e| e.path());

    for entry in entries {
        let path = entry.path();
        let filename = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown");

        // Parse version number from filename prefix (e.g., "001_initial" -> 1)
        let version = match parse_version_from_filename(filename) {
            Some(v) => v,
            None => {
                eprintln!("Skipping migration file with unparseable name: {}", filename);
                continue;
            }
        };

        if applied.contains(&version) {
            continue;
        }

        let sql = fs::read_to_string(&path).map_err(|e| {
            rusqlite::Error::InvalidParameterName(format!("Cannot read {}: {}", path.display(), e))
        })?;

        conn.execute_batch("BEGIN TRANSACTION;")?;
        match conn.execute_batch(&sql) {
            Ok(_) => {
                conn.execute(
                    "INSERT INTO _schema_migrations (version, name) VALUES (?1, ?2)",
                    rusqlite::params![version, filename],
                )?;
                conn.execute_batch("COMMIT;")?;
                println!("Applied migration {}: {}", version, filename);
            }
            Err(e) => {
                conn.execute_batch("ROLLBACK;")?;
                eprintln!("Migration {} ({}) failed: {}", version, filename, e);
                return Err(e);
            }
        }
    }

    Ok(())
}

/// Get all migration versions that have already been applied
fn get_applied_versions(conn: &Connection) -> Result<Vec<u32>, rusqlite::Error> {
    let mut stmt = conn.prepare("SELECT version FROM _schema_migrations ORDER BY version")?;
    let versions = stmt
        .query_map([], |row| row.get::<_, u32>(0))?
        .filter_map(|r| r.ok())
        .collect();
    Ok(versions)
}

/// Parse version number from migration filename.
/// Expects format like "001_name" or "001-name" — extracts leading digits.
fn parse_version_from_filename(filename: &str) -> Option<u32> {
    let digits: String = filename.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse().ok()
    }
}
