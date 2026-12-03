use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbUser {
    pub uuid: String,
    pub username: String,
    #[serde(skip_serializing)]
    pub password_hash: String,
    pub skin_hash: Option<String>,
    pub skin_model: String,
    pub cape_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GalleryItem {
    pub hash: String,
    pub owner_username: String,
    pub model: String,
    pub created_at: i64,
}

pub struct Database {
    conn: Mutex<Connection>,
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let conn = Connection::open(path).map_err(|e| format!("Error abriendo SQLite: {e}"))?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS users (
                uuid TEXT PRIMARY KEY,
                username TEXT UNIQUE NOT NULL COLLATE NOCASE,
                password_hash TEXT NOT NULL,
                skin_hash TEXT,
                skin_model TEXT NOT NULL DEFAULT 'classic',
                cape_hash TEXT,
                created_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS tokens (
                access_token TEXT PRIMARY KEY,
                client_token TEXT NOT NULL,
                user_uuid TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS server_joins (
                user_uuid TEXT PRIMARY KEY,
                server_id TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS gallery_skins (
                hash TEXT PRIMARY KEY,
                owner_username TEXT NOT NULL,
                model TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );
            ",
        )
        .map_err(|e| format!("Error inicializando esquema SQLite: {e}"))?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn create_user(&self, username: &str, password_hash: &str) -> Result<DbUser, String> {
        let uuid = Uuid::new_v4().simple().to_string();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO users (uuid, username, password_hash, skin_model, created_at) VALUES (?1, ?2, ?3, 'classic', ?4)",
            params![uuid, username, password_hash, now_unix()],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                "Ese nombre de jugador ya está registrado.".to_string()
            } else {
                format!("Error creando cuenta: {e}")
            }
        })?;
        Ok(DbUser {
            uuid,
            username: username.to_string(),
            password_hash: password_hash.to_string(),
            skin_hash: None,
            skin_model: "classic".to_string(),
            cape_hash: None,
        })
    }

    pub fn find_user_by_username(&self, username: &str) -> Option<DbUser> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT uuid, username, password_hash, skin_hash, skin_model, cape_hash FROM users WHERE username = ?1",
            params![username],
            |row| {
                Ok(DbUser {
                    uuid: row.get(0)?,
                    username: row.get(1)?,
                    password_hash: row.get(2)?,
                    skin_hash: row.get(3)?,
                    skin_model: row.get(4)?,
                    cape_hash: row.get(5)?,
                })
            },
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn find_user_by_uuid(&self, uuid: &str) -> Option<DbUser> {
        let clean = uuid.replace('-', "");
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT uuid, username, password_hash, skin_hash, skin_model, cape_hash FROM users WHERE uuid = ?1",
            params![clean],
            |row| {
                Ok(DbUser {
                    uuid: row.get(0)?,
                    username: row.get(1)?,
                    password_hash: row.get(2)?,
                    skin_hash: row.get(3)?,
                    skin_model: row.get(4)?,
                    cape_hash: row.get(5)?,
                })
            },
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn create_token(&self, user_uuid: &str, client_token: Option<String>) -> (String, String) {
        let access = Uuid::new_v4().simple().to_string();
        let client = client_token.unwrap_or_else(|| Uuid::new_v4().simple().to_string());
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO tokens (access_token, client_token, user_uuid, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![access, client, user_uuid, now_unix()],
        );
        (access, client)
    }

    pub fn find_user_by_token(&self, access_token: &str) -> Option<(DbUser, String)> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT u.uuid, u.username, u.password_hash, u.skin_hash, u.skin_model, u.cape_hash, t.client_token
             FROM tokens t JOIN users u ON u.uuid = t.user_uuid
             WHERE t.access_token = ?1",
            params![access_token],
            |row| {
                Ok((
                    DbUser {
                        uuid: row.get(0)?,
                        username: row.get(1)?,
                        password_hash: row.get(2)?,
                        skin_hash: row.get(3)?,
                        skin_model: row.get(4)?,
                        cape_hash: row.get(5)?,
                    },
                    row.get(6)?,
                ))
            },
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn delete_token(&self, access_token: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute("DELETE FROM tokens WHERE access_token = ?1", params![access_token]);
    }

    pub fn delete_all_user_tokens(&self, user_uuid: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute("DELETE FROM tokens WHERE user_uuid = ?1", params![user_uuid]);
    }

    pub fn record_server_join(&self, user_uuid: &str, server_id: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "INSERT OR REPLACE INTO server_joins (user_uuid, server_id, created_at) VALUES (?1, ?2, ?3)",
            params![user_uuid, server_id, now_unix()],
        );
    }

    pub fn verify_server_join(&self, username: &str, server_id: &str) -> Option<DbUser> {
        let user = self.find_user_by_username(username)?;
        let conn = self.conn.lock().unwrap();
        let found: Option<(String, i64)> = conn
            .query_row(
                "SELECT server_id, created_at FROM server_joins WHERE user_uuid = ?1",
                params![user.uuid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .ok()
            .flatten();

        if let Some((stored_server, ts)) = found {
            if stored_server == server_id && now_unix() - ts <= 120 {
                let _ = conn.execute("DELETE FROM server_joins WHERE user_uuid = ?1", params![user.uuid]);
                return Some(user);
            }
        }
        None
    }

    pub fn set_user_skin(&self, user_uuid: &str, hash: &str, model: &str, owner_username: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "UPDATE users SET skin_hash = ?1, skin_model = ?2 WHERE uuid = ?3",
            params![hash, model, user_uuid],
        );
        let _ = conn.execute(
            "INSERT OR IGNORE INTO gallery_skins (hash, owner_username, model, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![hash, owner_username, model, now_unix()],
        );
    }

    pub fn set_user_model(&self, user_uuid: &str, model: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "UPDATE users SET skin_model = ?1 WHERE uuid = ?2",
            params![model, user_uuid],
        );
    }

    pub fn set_user_cape(&self, user_uuid: &str, hash: Option<&str>) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "UPDATE users SET cape_hash = ?1 WHERE uuid = ?2",
            params![hash, user_uuid],
        );
    }

    pub fn list_gallery(&self) -> Vec<GalleryItem> {
        let conn = self.conn.lock().unwrap();
        let Ok(mut stmt) = conn.prepare(
            "SELECT hash, owner_username, model, created_at FROM gallery_skins ORDER BY created_at DESC LIMIT 80",
        ) else {
            return vec![];
        };
        stmt.query_map([], |row| {
            Ok(GalleryItem {
                hash: row.get(0)?,
                owner_username: row.get(1)?,
                model: row.get(2)?,
                created_at: row.get(3)?,
            })
        })
        .ok()
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn counts(&self) -> (i64, i64) {
        let conn = self.conn.lock().unwrap();
        let users: i64 = conn
            .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
            .unwrap_or(0);
        let textures: i64 = conn
            .query_row("SELECT COUNT(*) FROM gallery_skins", [], |r| r.get(0))
            .unwrap_or(0);
        (users, textures)
    }
}
