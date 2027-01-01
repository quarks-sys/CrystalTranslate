use chrono::{Local, TimeZone};
use lru::LruCache;
use parking_lot::Mutex;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::num::NonZeroUsize;
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRecord {
    pub id: String,
    pub source_text: String,
    pub translated_text: String,
    pub detected_lang: String,
    pub target_lang: String,
    pub engine_label: String,
    pub source_app: String,
    pub is_favorite: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryItem {
    pub id: String,
    pub source_term: String,
    pub target_term: String,
    pub target_lang: String,
    pub note: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsSummary {
    pub today_count: usize,
    pub total_count: usize,
    pub favorite_count: usize,
    pub glossary_count: usize,
    pub cache_entries: usize,
    pub portable_mode: bool,
    pub data_dir: String,
}

#[derive(Debug, Clone)]
pub struct CachedTranslation {
    pub translated_text: String,
    pub engine_label: String,
    pub phonetic: Option<String>,
    pub dict_json: Option<String>,
}

/// Oldest entries are dropped beyond this many
const MAX_DISK_CACHE: usize = 5000;
/// Longer texts are rarely translated twice and would let the file grow past about 50 MB
const MAX_DISK_CACHE_CHARS: usize = 1000;

pub struct Storage {
    conn: Mutex<Connection>,
    cache: Mutex<LruCache<String, CachedTranslation>>,
    data_dir: String,
    portable_mode: bool,
}

#[derive(Debug)]
pub struct OpenError {
    /// The file itself is damaged, as opposed to locked or not writable
    damaged: bool,
    message: String,
}

impl From<rusqlite::Error> for OpenError {
    fn from(e: rusqlite::Error) -> Self {
        use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
        Self {
            damaged: matches!(e.sqlite_error_code(), Some(DatabaseCorrupt | NotADatabase)),
            message: e.to_string(),
        }
    }
}

impl Storage {
    /// The app must always start. A damaged database is set aside, never deleted, and when the
    /// file cannot be used at all, history lives in memory until the next start.
    pub fn open_or_recover(data_dir: &Path, portable_mode: bool) -> (Self, Option<String>) {
        let error = match Self::open(data_dir, portable_mode) {
            Ok(storage) => return (storage, None),
            Err(e) => e,
        };
        if error.damaged {
            let stamp = Local::now().format("%Y%m%d-%H%M%S");
            let kept = format!("crystal.broken-{stamp}.db");
            if std::fs::rename(data_dir.join("crystal.db"), data_dir.join(&kept)).is_ok() {
                for suffix in ["-wal", "-shm"] {
                    let _ = std::fs::rename(
                        data_dir.join(format!("crystal.db{suffix}")),
                        data_dir.join(format!("{kept}{suffix}")),
                    );
                }
                if let Ok(storage) = Self::open(data_dir, portable_mode) {
                    let message = format!("历史记录文件损坏，已新建一个。原文件存为 {kept}");
                    return (storage, Some(message));
                }
            }
        }
        let conn = Connection::open_in_memory().expect("in-memory database");
        let storage = Self::with_connection(conn, data_dir, portable_mode)
            .unwrap_or_else(|e| panic!("in-memory database: {}", e.message));
        let message = format!("历史记录暂时无法保存，翻译可以照常用。{}", error.message);
        (storage, Some(message))
    }

    pub fn open(data_dir: &Path, portable_mode: bool) -> Result<Self, OpenError> {
        let conn = Connection::open(data_dir.join("crystal.db"))?;
        conn.busy_timeout(std::time::Duration::from_secs(3))?;
        // Cheap check that also finds damage behind an intact header
        let state: String = conn.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        if state != "ok" {
            return Err(OpenError { damaged: true, message: state });
        }
        Self::with_connection(conn, data_dir, portable_mode)
    }

    fn with_connection(
        conn: Connection,
        data_dir: &Path,
        portable_mode: bool,
    ) -> Result<Self, OpenError> {
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            -- Overwrite deleted texts instead of leaving them readable in the file
            PRAGMA secure_delete = ON;
            CREATE TABLE IF NOT EXISTS history (
                id TEXT PRIMARY KEY,
                source_text TEXT NOT NULL,
                translated_text TEXT NOT NULL,
                detected_lang TEXT NOT NULL,
                target_lang TEXT NOT NULL,
                engine_label TEXT NOT NULL,
                source_app TEXT NOT NULL DEFAULT '',
                is_favorite INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_history_created ON history(created_at DESC);
            CREATE TABLE IF NOT EXISTS glossary (
                id TEXT PRIMARY KEY,
                source_term TEXT NOT NULL,
                target_term TEXT NOT NULL,
                target_lang TEXT NOT NULL DEFAULT 'all',
                note TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_glossary_term ON glossary(source_term);
            CREATE TABLE IF NOT EXISTS translation_cache (
                key TEXT PRIMARY KEY,
                source_text TEXT NOT NULL,
                translated_text TEXT NOT NULL,
                engine_label TEXT NOT NULL,
                phonetic TEXT,
                dict_json TEXT,
                used_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_cache_used ON translation_cache(used_at);
            CREATE INDEX IF NOT EXISTS idx_cache_source ON translation_cache(source_text);
            ",
        )?;

        Ok(Self {
            conn: Mutex::new(conn),
            cache: Mutex::new(LruCache::new(NonZeroUsize::new(512).unwrap())),
            data_dir: data_dir.to_string_lossy().to_string(),
            portable_mode,
        })
    }

    pub fn cache_get(&self, key: &str) -> Option<CachedTranslation> {
        if let Some(hit) = self.cache.lock().get(key) {
            return Some(hit.clone());
        }
        let hit = {
            let conn = self.conn.lock();
            let hit = conn
                .query_row(
                    "SELECT translated_text, engine_label, phonetic, dict_json
                     FROM translation_cache WHERE key = ?1",
                    params![key],
                    |r| {
                        Ok(CachedTranslation {
                            translated_text: r.get(0)?,
                            engine_label: r.get(1)?,
                            phonetic: r.get(2)?,
                            dict_json: r.get(3)?,
                        })
                    },
                )
                .ok()?;
            let now = chrono::Utc::now().timestamp_millis();
            let _ = conn.execute(
                "UPDATE translation_cache SET used_at = ?1 WHERE key = ?2",
                params![now, key],
            );
            hit
        };
        self.cache.lock().put(key.to_string(), hit.clone());
        Some(hit)
    }

    /// `on_disk` keeps the entry after a restart. It is off when the user does not save history.
    pub fn cache_put(&self, key: String, source: &str, val: CachedTranslation, on_disk: bool) {
        if on_disk && source.chars().count() <= MAX_DISK_CACHE_CHARS {
            let conn = self.conn.lock();
            let _ = conn.execute(
                "INSERT OR REPLACE INTO translation_cache VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    key,
                    source,
                    val.translated_text,
                    val.engine_label,
                    val.phonetic,
                    val.dict_json,
                    chrono::Utc::now().timestamp_millis()
                ],
            );
            let _ = conn.execute(
                "DELETE FROM translation_cache WHERE key IN (
                     SELECT key FROM translation_cache ORDER BY used_at DESC LIMIT -1 OFFSET ?1)",
                params![MAX_DISK_CACHE as i64],
            );
        }
        self.cache.lock().put(key, val);
    }

    pub fn clear_cache(&self) {
        self.cache.lock().clear();
        let conn = self.conn.lock();
        let _ = conn.execute("DELETE FROM translation_cache", []);
        Self::compact(&conn);
    }

    /// Give freed space back and empty the write-ahead log, which also holds deleted texts
    fn compact(conn: &Connection) {
        let _ = conn.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);");
    }

    pub fn insert_history(
        &self,
        source_text: &str,
        translated_text: &str,
        detected_lang: &str,
        target_lang: &str,
        engine_label: &str,
        source_app: &str,
        max_items: usize,
    ) -> Result<String, String> {
        let id = Uuid::new_v4().to_string();
        let now = chrono::Utc::now().timestamp_millis();
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO history (id, source_text, translated_text, detected_lang, target_lang, engine_label, source_app, is_favorite, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8)",
            params![
                id,
                source_text,
                translated_text,
                detected_lang,
                target_lang,
                engine_label,
                source_app,
                now
            ],
        )
        .map_err(|e| format!("写入历史失败: {e}"))?;

        // Prune non-favorite rows beyond max_items
        let _ = conn.execute(
            "DELETE FROM history WHERE is_favorite = 0 AND id NOT IN (
                SELECT id FROM history ORDER BY created_at DESC LIMIT ?1
            )",
            params![max_items as i64],
        );

        Ok(id)
    }

    pub fn list_history(
        &self,
        query: &str,
        favorites_only: bool,
        limit: usize,
    ) -> Result<Vec<HistoryRecord>, String> {
        let conn = self.conn.lock();
        // % and _ are wildcards in LIKE, but people type them as normal characters
        let plain = query.trim().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        let pattern = format!("%{plain}%");
        let sql = if favorites_only {
            "SELECT id, source_text, translated_text, detected_lang, target_lang, engine_label, source_app, is_favorite, created_at
             FROM history
             WHERE is_favorite = 1 AND (source_text LIKE ?1 ESCAPE '\\' OR translated_text LIKE ?1 ESCAPE '\\')
             ORDER BY created_at DESC LIMIT ?2"
        } else {
            "SELECT id, source_text, translated_text, detected_lang, target_lang, engine_label, source_app, is_favorite, created_at
             FROM history
             WHERE source_text LIKE ?1 ESCAPE '\\' OR translated_text LIKE ?1 ESCAPE '\\'
             ORDER BY created_at DESC LIMIT ?2"
        };

        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![pattern, limit as i64], |r| {
                Ok(HistoryRecord {
                    id: r.get(0)?,
                    source_text: r.get(1)?,
                    translated_text: r.get(2)?,
                    detected_lang: r.get(3)?,
                    target_lang: r.get(4)?,
                    engine_label: r.get(5)?,
                    source_app: r.get(6)?,
                    is_favorite: r.get::<_, i32>(7)? != 0,
                    created_at: r.get(8)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut out = Vec::new();
        for row in rows {
            if let Ok(item) = row {
                out.push(item);
            }
        }
        Ok(out)
    }

    pub fn toggle_favorite(&self, id: &str) -> Result<bool, String> {
        let conn = self.conn.lock();
        let current: i32 = conn
            .query_row(
                "SELECT is_favorite FROM history WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let next = if current == 0 { 1 } else { 0 };
        conn.execute(
            "UPDATE history SET is_favorite = ?1 WHERE id = ?2",
            params![next, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(next != 0)
    }

    pub fn delete_history(&self, id: &str) -> Result<(), String> {
        self.cache.lock().clear();
        let conn = self.conn.lock();
        conn.execute(
            "DELETE FROM translation_cache WHERE source_text =
                 (SELECT source_text FROM history WHERE id = ?1)",
            params![id],
        )
        .map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM history WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        Ok(())
    }

    pub fn clear_history(&self, keep_favorites: bool) -> Result<(), String> {
        self.clear_cache(); // it holds the same texts
        let conn = self.conn.lock();
        if keep_favorites {
            conn.execute("DELETE FROM history WHERE is_favorite = 0", [])
                .map_err(|e| e.to_string())?;
        } else {
            conn.execute("DELETE FROM history", [])
                .map_err(|e| e.to_string())?;
        }
        Self::compact(&conn);
        Ok(())
    }

    pub fn list_glossary(&self) -> Result<Vec<GlossaryItem>, String> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT id, source_term, target_term, target_lang, note, created_at
                 FROM glossary ORDER BY created_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(GlossaryItem {
                    id: r.get(0)?,
                    source_term: r.get(1)?,
                    target_term: r.get(2)?,
                    target_lang: r.get(3)?,
                    note: r.get(4)?,
                    created_at: r.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            if let Ok(item) = row {
                out.push(item);
            }
        }
        Ok(out)
    }

    pub fn upsert_glossary(
        &self,
        id: Option<String>,
        source_term: String,
        target_term: String,
        target_lang: String,
        note: String,
    ) -> Result<GlossaryItem, String> {
        let item_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
        let now = chrono::Utc::now().timestamp_millis();
        self.clear_cache(); // cached translations used the old terms
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO glossary (id, source_term, target_term, target_lang, note, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
               source_term = excluded.source_term,
               target_term = excluded.target_term,
               target_lang = excluded.target_lang,
               note = excluded.note",
            params![item_id, source_term, target_term, target_lang, note, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(GlossaryItem {
            id: item_id,
            source_term,
            target_term,
            target_lang,
            note,
            created_at: now,
        })
    }

    pub fn delete_glossary(&self, id: &str) -> Result<(), String> {
        self.clear_cache();
        let conn = self.conn.lock();
        conn.execute("DELETE FROM glossary WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn stats(&self) -> Result<StatsSummary, String> {
        let conn = self.conn.lock();
        let today = Local::now().date_naive();
        let start_of_day = Local
            .from_local_datetime(&today.and_hms_opt(0, 0, 0).unwrap())
            .single()
            .map(|dt| dt.timestamp_millis())
            .unwrap_or(0);

        let today_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM history WHERE created_at >= ?1",
                params![start_of_day],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let total_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM history", [], |r| r.get(0))
            .unwrap_or(0);
        let favorite_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM history WHERE is_favorite = 1",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let glossary_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM glossary", [], |r| r.get(0))
            .unwrap_or(0);

        let cache_entries = conn
            .query_row("SELECT COUNT(*) FROM translation_cache", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0)
            .max(0) as usize;

        Ok(StatsSummary {
            today_count: today_count.max(0) as usize,
            total_count: total_count.max(0) as usize,
            favorite_count: favorite_count.max(0) as usize,
            glossary_count: glossary_count.max(0) as usize,
            cache_entries,
            portable_mode: self.portable_mode,
            data_dir: self.data_dir.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(text: &str) -> CachedTranslation {
        CachedTranslation {
            translated_text: text.into(),
            engine_label: "test".into(),
            phonetic: None,
            dict_json: None,
        }
    }

    #[test]
    fn damaged_database_is_set_aside() {
        let dir = std::env::temp_dir().join(format!("crystal-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("crystal.db");

        // Not a database at all
        std::fs::write(&db, "这不是数据库".repeat(200)).unwrap();
        let (s, message) = Storage::open_or_recover(&dir, false);
        assert!(message.unwrap().contains("broken"));
        for i in 0..400 {
            let text = format!("句子{i} {}", "长".repeat(80));
            s.insert_history(&text, "x", "zh-Hans", "en", "test", "", 1000).unwrap();
        }
        drop(s);

        // Healthy file: nothing is touched
        let (s, message) = Storage::open_or_recover(&dir, false);
        assert!(message.is_none());
        assert_eq!(s.stats().unwrap().total_count, 400);
        drop(s);

        // Intact header, destroyed middle
        let mut bytes = std::fs::read(&db).unwrap();
        let len = bytes.len();
        bytes[len / 3..len / 3 * 2].fill(0xAB);
        std::fs::write(&db, bytes).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100)); // new name for the kept file
        let (s, message) = Storage::open_or_recover(&dir, false);
        assert!(message.is_some());
        s.insert_history("你好", "Hello", "zh-Hans", "en", "test", "", 500).unwrap();
        drop(s);
        let kept = std::fs::read_dir(&dir).unwrap().flatten();
        let kept = kept.filter(|f| {
            let name = f.file_name().to_string_lossy().into_owned();
            name.starts_with("crystal.broken-") && name.ends_with(".db")
        });
        assert_eq!(kept.count(), 2);
        std::fs::remove_dir_all(&dir).unwrap();

        // A path that cannot hold a file: history works in memory
        let (s, message) = Storage::open_or_recover(&dir.join("missing"), false);
        assert!(message.unwrap().contains("照常"));
        s.insert_history("你好", "Hello", "zh-Hans", "en", "test", "", 500).unwrap();
    }

    #[test]
    fn deleted_texts_leave_the_disk() {
        let dir = std::env::temp_dir().join(format!("crystal-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let s = Storage::open(&dir, false).unwrap();
        let on_disk = |needle: &str| {
            std::fs::read_dir(&dir).unwrap().flatten().any(|f| {
                let bytes = std::fs::read(f.path()).unwrap_or_default();
                bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
            })
        };
        let size = || std::fs::metadata(dir.join("crystal.db")).unwrap().len();
        let add = |text: &str| {
            s.cache_put(text.into(), text, entry("x"), true);
            s.insert_history(text, "x", "zh-Hans", "en", "test", "", 5000).unwrap()
        };

        let id = add("单条删除的秘密");
        assert!(on_disk("单条删除的秘密"));
        s.delete_history(&id).unwrap();
        assert!(!on_disk("单条删除的秘密"));

        for i in 0..300 {
            add(&format!("清空的秘密{i}{}", "长".repeat(300)));
        }
        s.clear_history(true).unwrap();
        assert!(!on_disk("清空的秘密"));
        assert!(size() < 100_000, "the file must shrink, it has {} bytes", size());

        let long = format!("很长的秘密{}", "长".repeat(MAX_DISK_CACHE_CHARS));
        s.cache_put("long".into(), &long, entry("x"), true);
        assert!(s.cache_get("long").is_some());
        assert!(!on_disk("很长的秘密"));
        drop(s);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn disk_cache_drops_the_oldest_entries() {
        let dir = std::env::temp_dir().join(format!("crystal-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let s = Storage::open(&dir, false).unwrap();
        s.conn.lock().execute_batch(&format!(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {MAX_DISK_CACHE})
             INSERT INTO translation_cache SELECT 'k' || i, 's', 't', 'e', NULL, NULL, i FROM n"
        )).unwrap();
        s.cache_get("k1").unwrap(); // used again, so no longer the oldest
        s.cache_put("new".into(), "s", entry("x"), true);
        assert_eq!(s.stats().unwrap().cache_entries, MAX_DISK_CACHE);
        let has = |key: &str| {
            let sql = "SELECT COUNT(*) FROM translation_cache WHERE key = ?1";
            s.conn.lock().query_row(sql, params![key], |r| r.get::<_, i64>(0)).unwrap() == 1
        };
        assert!(has("k1") && has("new") && !has("k2"));
        drop(s);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn search_takes_special_characters_literally() {
        let dir = std::env::temp_dir().join(format!("crystal-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let s = Storage::open(&dir, false).unwrap();
        for text in ["涨了100%", "涨了1000", "a_b", "axb", "c\\d"] {
            s.insert_history(text, "x", "zh-Hans", "en", "test", "", 500).unwrap();
        }
        let find = |q: &str| -> Vec<String> {
            s.list_history(q, false, 50).unwrap().into_iter().map(|r| r.source_text).collect()
        };
        assert_eq!(find("100%"), ["涨了100%"]);
        assert_eq!(find("a_b"), ["a_b"]);
        assert_eq!(find("c\\d"), ["c\\d"]);
        assert_eq!(find("").len(), 5);
        drop(s);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn cache_survives_restart_and_follows_deletions() {
        let dir = std::env::temp_dir().join(format!("crystal-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let open = || Storage::open(&dir, false).unwrap();
        let text = |s: &Storage, key: &str| s.cache_get(key).map(|c| c.translated_text);

        let s = open();
        s.cache_put("k1".into(), "你好", entry("Hello"), true);
        s.cache_put("k2".into(), "秘密", entry("Secret"), false);
        assert_eq!(text(&s, "k2").as_deref(), Some("Secret"));
        drop(s);

        let s = open();
        assert_eq!(text(&s, "k1").as_deref(), Some("Hello"));
        assert_eq!(text(&s, "k2"), None, "history is off, so nothing may reach the disk");
        let id = s.insert_history("你好", "Hello", "zh-Hans", "en", "test", "", 500).unwrap();
        s.cache_put("k3".into(), "再见", entry("Bye"), true);
        s.delete_history(&id).unwrap();
        assert_eq!(text(&s, "k1"), None);
        assert_eq!(text(&s, "k3").as_deref(), Some("Bye"));
        s.clear_history(true).unwrap();
        assert_eq!(text(&s, "k3"), None);
        drop(s);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
