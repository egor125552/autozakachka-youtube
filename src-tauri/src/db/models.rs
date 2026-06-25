use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Playlist
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: i64,
    pub youtube_id: String,
    pub title: String,
    pub description: Option<String>,
    pub channel_name: Option<String>,
    pub thumbnail_url: Option<String>,
    pub video_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewPlaylist {
    pub youtube_id: String,
    pub title: String,
    pub description: Option<String>,
    pub channel_name: Option<String>,
    pub thumbnail_url: Option<String>,
    pub video_count: i64,
}

impl Playlist {
    pub fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            youtube_id: row.get("youtube_id")?,
            title: row.get("title")?,
            description: row.get("description")?,
            channel_name: row.get("channel_name")?,
            thumbnail_url: row.get("thumbnail_url")?,
            video_count: row.get("video_count")?,
            created_at: row.get("created_at")?,
            updated_at: row.get("updated_at")?,
        })
    }

    pub fn insert(conn: &Connection, new: &NewPlaylist) -> rusqlite::Result<i64> {
        conn.execute(
            "INSERT INTO playlists (youtube_id, title, description, channel_name, thumbnail_url, video_count)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                new.youtube_id,
                new.title,
                new.description,
                new.channel_name,
                new.thumbnail_url,
                new.video_count,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn get_by_id(conn: &Connection, id: i64) -> rusqlite::Result<Option<Self>> {
        let mut stmt =
            conn.prepare("SELECT * FROM playlists WHERE id = ?1")?;
        let mut rows = stmt.query_map(params![id], Self::from_row)?;
        match rows.next() {
            Some(r) => Ok(Some(r?)),
            None => Ok(None),
        }
    }

    pub fn get_by_youtube_id(conn: &Connection, yt_id: &str) -> rusqlite::Result<Option<Self>> {
        let mut stmt =
            conn.prepare("SELECT * FROM playlists WHERE youtube_id = ?1")?;
        let mut rows = stmt.query_map(params![yt_id], Self::from_row)?;
        match rows.next() {
            Some(r) => Ok(Some(r?)),
            None => Ok(None),
        }
    }

    pub fn list_all(conn: &Connection) -> rusqlite::Result<Vec<Self>> {
        let mut stmt = conn.prepare("SELECT * FROM playlists ORDER BY updated_at DESC")?;
        let rows = stmt.query_map([], Self::from_row)?;
        rows.collect::<Result<Vec<_>, _>>()
    }

    pub fn update(conn: &Connection, id: i64, title: &str, description: Option<&str>) -> rusqlite::Result<bool> {
        let affected = conn.execute(
            "UPDATE playlists SET title = ?1, description = ?2, updated_at = datetime('now') WHERE id = ?3",
            params![title, description, id],
        )?;
        Ok(affected > 0)
    }

    pub fn delete(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
        let affected = conn.execute("DELETE FROM playlists WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }

    /// Touch the updated_at timestamp to now.
    pub fn touch(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
        let affected = conn.execute(
            "UPDATE playlists SET updated_at = datetime('now') WHERE id = ?1",
            params![id],
        )?;
        Ok(affected > 0)
    }

    /// Update the video count and touch updated_at.
    pub fn update_video_count(conn: &Connection, id: i64, count: i64) -> rusqlite::Result<bool> {
        let affected = conn.execute(
            "UPDATE playlists SET video_count = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![count, id],
        )?;
        Ok(affected > 0)
    }
}

// ---------------------------------------------------------------------------
// Video
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Video {
    pub id: i64,
    pub youtube_id: String,
    pub playlist_id: Option<i64>,
    pub title: String,
    pub channel_name: Option<String>,
    pub duration_seconds: Option<i64>,
    pub thumbnail_url: Option<String>,
    pub page_url: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewVideo {
    pub youtube_id: String,
    pub playlist_id: Option<i64>,
    pub title: String,
    pub channel_name: Option<String>,
    pub duration_seconds: Option<i64>,
    pub thumbnail_url: Option<String>,
    pub page_url: String,
}

impl Video {
    pub fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            youtube_id: row.get("youtube_id")?,
            playlist_id: row.get("playlist_id")?,
            title: row.get("title")?,
            channel_name: row.get("channel_name")?,
            duration_seconds: row.get("duration_seconds")?,
            thumbnail_url: row.get("thumbnail_url")?,
            page_url: row.get("page_url")?,
            created_at: row.get("created_at")?,
            updated_at: row.get("updated_at")?,
        })
    }

    pub fn insert(conn: &Connection, new: &NewVideo) -> rusqlite::Result<i64> {
        conn.execute(
            "INSERT INTO videos (youtube_id, playlist_id, title, channel_name, duration_seconds, thumbnail_url, page_url)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                new.youtube_id,
                new.playlist_id,
                new.title,
                new.channel_name,
                new.duration_seconds,
                new.thumbnail_url,
                new.page_url,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn get_by_id(conn: &Connection, id: i64) -> rusqlite::Result<Option<Self>> {
        let mut stmt = conn.prepare("SELECT * FROM videos WHERE id = ?1")?;
        let mut rows = stmt.query_map(params![id], Self::from_row)?;
        match rows.next() {
            Some(r) => Ok(Some(r?)),
            None => Ok(None),
        }
    }

    pub fn get_by_youtube_id(conn: &Connection, yt_id: &str) -> rusqlite::Result<Option<Self>> {
        let mut stmt = conn.prepare("SELECT * FROM videos WHERE youtube_id = ?1")?;
        let mut rows = stmt.query_map(params![yt_id], Self::from_row)?;
        match rows.next() {
            Some(r) => Ok(Some(r?)),
            None => Ok(None),
        }
    }

    pub fn list_by_playlist(conn: &Connection, playlist_id: i64) -> rusqlite::Result<Vec<Self>> {
        let mut stmt =
            conn.prepare("SELECT * FROM videos WHERE playlist_id = ?1 ORDER BY created_at")?;
        let rows = stmt.query_map(params![playlist_id], Self::from_row)?;
        rows.collect::<Result<Vec<_>, _>>()
    }

    pub fn list_all(conn: &Connection) -> rusqlite::Result<Vec<Self>> {
        let mut stmt = conn.prepare("SELECT * FROM videos ORDER BY updated_at DESC")?;
        let rows = stmt.query_map([], Self::from_row)?;
        rows.collect::<Result<Vec<_>, _>>()
    }

    /// Get all youtube_id values for videos belonging to a playlist.
    pub fn list_youtube_ids_by_playlist(conn: &Connection, playlist_id: i64) -> rusqlite::Result<Vec<String>> {
        let mut stmt = conn.prepare(
            "SELECT youtube_id FROM videos WHERE playlist_id = ?1",
        )?;
        let rows = stmt.query_map(params![playlist_id], |row| row.get::<_, String>(0))?;
        rows.collect::<Result<Vec<_>, _>>()
    }

    pub fn delete(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
        let affected = conn.execute("DELETE FROM videos WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }
}

// ---------------------------------------------------------------------------
// Download
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Download {
    pub id: i64,
    pub video_id: i64,
    pub status: String,
    pub quality: String,
    pub format: String,
    pub file_path: Option<String>,
    pub file_size_bytes: Option<i64>,
    pub progress_percent: f64,
    pub error_message: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewDownload {
    pub video_id: i64,
    pub quality: String,
    pub format: String,
}

impl Download {
    pub fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            video_id: row.get("video_id")?,
            status: row.get("status")?,
            quality: row.get("quality")?,
            format: row.get("format")?,
            file_path: row.get("file_path")?,
            file_size_bytes: row.get("file_size_bytes")?,
            progress_percent: row.get("progress_percent")?,
            error_message: row.get("error_message")?,
            started_at: row.get("started_at")?,
            completed_at: row.get("completed_at")?,
            created_at: row.get("created_at")?,
        })
    }

    pub fn insert(conn: &Connection, new: &NewDownload) -> rusqlite::Result<i64> {
        conn.execute(
            "INSERT INTO downloads (video_id, quality, format) VALUES (?1, ?2, ?3)",
            params![new.video_id, new.quality, new.format],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn get_by_id(conn: &Connection, id: i64) -> rusqlite::Result<Option<Self>> {
        let mut stmt = conn.prepare("SELECT * FROM downloads WHERE id = ?1")?;
        let mut rows = stmt.query_map(params![id], Self::from_row)?;
        match rows.next() {
            Some(r) => Ok(Some(r?)),
            None => Ok(None),
        }
    }

    pub fn list_by_video(conn: &Connection, video_id: i64) -> rusqlite::Result<Vec<Self>> {
        let mut stmt =
            conn.prepare("SELECT * FROM downloads WHERE video_id = ?1 ORDER BY created_at DESC")?;
        let rows = stmt.query_map(params![video_id], Self::from_row)?;
        rows.collect::<Result<Vec<_>, _>>()
    }

    pub fn list_all(conn: &Connection) -> rusqlite::Result<Vec<Self>> {
        let mut stmt = conn.prepare(
            "SELECT * FROM downloads ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], Self::from_row)?;
        rows.collect::<Result<Vec<_>, _>>()
    }

    pub fn list_active(conn: &Connection) -> rusqlite::Result<Vec<Self>> {
        let mut stmt = conn.prepare(
            "SELECT * FROM downloads WHERE status IN ('pending', 'downloading') ORDER BY created_at",
        )?;
        let rows = stmt.query_map([], Self::from_row)?;
        rows.collect::<Result<Vec<_>, _>>()
    }

    /// Update download status. Also sets started_at / completed_at timestamps.
    pub fn set_status(conn: &Connection, id: i64, status: &str) -> rusqlite::Result<bool> {
        let affected = match status {
            "downloading" => conn.execute(
                "UPDATE downloads SET status = ?1, started_at = datetime('now') WHERE id = ?2",
                params![status, id],
            )?,
            "completed" => conn.execute(
                "UPDATE downloads SET status = ?1, completed_at = datetime('now'), progress_percent = 100.0 WHERE id = ?2",
                params![status, id],
            )?,
            _ => conn.execute(
                "UPDATE downloads SET status = ?1 WHERE id = ?2",
                params![status, id],
            )?,
        };
        Ok(affected > 0)
    }

    pub fn set_progress(conn: &Connection, id: i64, percent: f64) -> rusqlite::Result<bool> {
        let affected = conn.execute(
            "UPDATE downloads SET progress_percent = ?1 WHERE id = ?2",
            params![percent, id],
        )?;
        Ok(affected > 0)
    }

    pub fn set_result(
        conn: &Connection,
        id: i64,
        file_path: Option<&str>,
        file_size: Option<i64>,
        error: Option<&str>,
    ) -> rusqlite::Result<bool> {
        let affected = conn.execute(
            "UPDATE downloads SET file_path = ?1, file_size_bytes = ?2, error_message = ?3 WHERE id = ?4",
            params![file_path, file_size, error, id],
        )?;
        Ok(affected > 0)
    }

    pub fn delete(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
        let affected = conn.execute("DELETE FROM downloads WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Setting {
    pub key: String,
    pub value: String,
    pub updated_at: String,
}

impl Setting {
    pub fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            key: row.get("key")?,
            value: row.get("value")?,
            updated_at: row.get("updated_at")?,
        })
    }

    pub fn get(conn: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
        let mut stmt = conn.prepare("SELECT value FROM settings WHERE key = ?1")?;
        let mut rows = stmt.query_map(params![key], |row| row.get::<_, String>(0))?;
        match rows.next() {
            Some(r) => Ok(Some(r?)),
            None => Ok(None),
        }
    }

    pub fn set(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
        conn.execute(
            "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, datetime('now'))
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn list_all(conn: &Connection) -> rusqlite::Result<Vec<Self>> {
        let mut stmt = conn.prepare("SELECT * FROM settings ORDER BY key")?;
        let rows = stmt.query_map([], Self::from_row)?;
        rows.collect::<Result<Vec<_>, _>>()
    }

    pub fn delete(conn: &Connection, key: &str) -> rusqlite::Result<bool> {
        let affected = conn.execute("DELETE FROM settings WHERE key = ?1", params![key])?;
        Ok(affected > 0)
    }

    // Convenience typed getters

    pub fn get_bool(conn: &Connection, key: &str) -> rusqlite::Result<Option<bool>> {
        match Self::get(conn, key)? {
            Some(v) => match v.as_str() {
                "true" | "1" => Ok(Some(true)),
                "false" | "0" => Ok(Some(false)),
                _ => Ok(None),
            },
            None => Ok(None),
        }
    }

    pub fn get_i64(conn: &Connection, key: &str) -> rusqlite::Result<Option<i64>> {
        match Self::get(conn, key)? {
            Some(v) => v.parse().ok().map_or(Ok(None), |n| Ok(Some(n))),
            None => Ok(None),
        }
    }
}
