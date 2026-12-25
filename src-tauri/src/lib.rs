use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit, Nonce};
use chrono::{DateTime, Utc};
use keyring::Entry;
use notify::{Event, RecursiveMode, Watcher};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::UNIX_EPOCH,
};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use thiserror::Error;
use uuid::Uuid;

const KEY_SERVICE: &str = "com.jiazi.marklite";
const KEY_ACCOUNT: &str = "local-database-key-v1";

#[derive(Debug, Error)]
enum AppError {
    #[error("本地数据存储初始化失败")]
    Storage,
    #[error("文件不存在或无法读取")]
    File,
    #[error("链接文件不存在或位于当前文档目录外")]
    LinkedFile,
    #[error("HTML 文件无法写入")]
    Export,
    #[error("文件编码暂不支持，请另存为 UTF-8 后重试")]
    Encoding,
    #[error("本地图片路径超出当前文档目录")]
    AssetPath,
    #[error("本地数据库操作失败")]
    Database,
    #[error("系统凭据库不可用")]
    Keyring,
    #[error("数据加密或解密失败")]
    Crypto,
    #[error("文件监听启动失败")]
    Watch,
}

impl From<rusqlite::Error> for AppError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}

#[derive(Clone)]
struct AppState {
    db_path: PathBuf,
    key: [u8; 32],
    selected_paths: Arc<Mutex<Vec<PathBuf>>>,
    watcher: Arc<Mutex<Option<notify::RecommendedWatcher>>>,
    startup_path: Arc<Mutex<Option<PathBuf>>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MarkdownDocument {
    path: String,
    name: String,
    content: String,
    modified_at: String,
    encoding: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecentDocument {
    id: String,
    path: String,
    name: String,
    modified_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RecentSummary {
    id: String,
    name: String,
    folder: String,
    modified_at: String,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ReaderSettings {
    theme: String,
    font_size: u8,
    content_width: u16,
    #[serde(default = "default_sidebar_width")]
    sidebar_width: u16,
    show_toc: bool,
    show_info: bool,
}

fn default_sidebar_width() -> u16 {
    288
}

fn db_connection(state: &AppState) -> Result<Connection, AppError> {
    let connection = Connection::open(&state.db_path)?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    Ok(connection)
}

fn encrypt(key: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>, AppError> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| AppError::Crypto)?;
    let nonce_bytes = *Uuid::new_v4().as_bytes();
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce_bytes[..12]), plaintext)
        .map_err(|_| AppError::Crypto)?;
    let mut payload = Vec::with_capacity(12 + ciphertext.len());
    payload.extend_from_slice(&nonce_bytes[..12]);
    payload.extend_from_slice(&ciphertext);
    Ok(payload)
}

fn decrypt(key: &[u8; 32], payload: &[u8]) -> Result<Vec<u8>, AppError> {
    if payload.len() < 13 {
        return Err(AppError::Crypto);
    }
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| AppError::Crypto)?;
    cipher
        .decrypt(Nonce::from_slice(&payload[..12]), &payload[12..])
        .map_err(|_| AppError::Crypto)
}

fn canonical_selected(state: &AppState, path: &str) -> Result<PathBuf, AppError> {
    let canonical = fs::canonicalize(path).map_err(|_| AppError::File)?;
    let selected = state.selected_paths.lock().map_err(|_| AppError::File)?;
    if selected.iter().any(|allowed| allowed == &canonical) {
        return Ok(canonical);
    }
    Err(AppError::File)
}

fn is_markdown_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "md" | "markdown" | "mdown" | "mkd"
            )
        })
}

fn linked_document_path(current: &Path, relative: &Path) -> Result<PathBuf, AppError> {
    let root = current.parent().ok_or(AppError::LinkedFile)?;
    if relative.is_absolute() {
        return Err(AppError::LinkedFile);
    }
    let candidate = fs::canonicalize(root.join(relative)).map_err(|_| AppError::LinkedFile)?;
    if !candidate.starts_with(root) || !is_markdown_path(&candidate) {
        return Err(AppError::LinkedFile);
    }
    Ok(candidate)
}

fn document_from_path(path: &Path) -> Result<MarkdownDocument, AppError> {
    let bytes = fs::read(path).map_err(|_| AppError::File)?;
    let content = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8(bytes[3..].to_vec()).map_err(|_| AppError::Encoding)?
    } else {
        String::from_utf8(bytes).map_err(|_| AppError::Encoding)?
    };
    let modified_at = fs::metadata(path)
        .ok()
        .and_then(|meta| meta.modified().ok())
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| DateTime::<Utc>::from(UNIX_EPOCH + duration).to_rfc3339())
        .unwrap_or_else(|| Utc::now().to_rfc3339());
    Ok(MarkdownDocument {
        path: path.to_string_lossy().into_owned(),
        name: path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Markdown")
            .to_owned(),
        content,
        modified_at,
        encoding: "UTF-8".into(),
    })
}

fn remember_path(
    state: &AppState,
    path: &Path,
    name: &str,
    modified_at: &str,
) -> Result<String, AppError> {
    let connection = db_connection(state)?;
    let id = Uuid::new_v5(&Uuid::NAMESPACE_URL, path.to_string_lossy().as_bytes()).to_string();
    let encrypted = encrypt(
        &state.key,
        &serde_json::to_vec(&RecentDocument {
            id: id.clone(),
            path: path.to_string_lossy().into_owned(),
            name: name.to_owned(),
            modified_at: modified_at.to_owned(),
        })
        .map_err(|_| AppError::Storage)?,
    )?;
    connection.execute(
        "INSERT INTO biz_recent_document(id, encrypted_data, update_time) VALUES(?1, ?2, CURRENT_TIMESTAMP)
         ON CONFLICT(id) DO UPDATE SET encrypted_data = excluded.encrypted_data, update_time = CURRENT_TIMESTAMP, deleted = 0",
        params![id, encrypted],
    )?;
    connection.execute("DELETE FROM biz_recent_document WHERE id IN (SELECT id FROM biz_recent_document WHERE deleted = 0 ORDER BY update_time DESC LIMIT -1 OFFSET 40)", [])?;
    Ok(id)
}

#[tauri::command]
fn open_document_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<MarkdownDocument>, String> {
    let Some(file) = app
        .dialog()
        .file()
        .add_filter("Markdown", &["md", "markdown", "mdown", "mkd"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = file.into_path().map_err(|_| AppError::File.to_string())?;
    let canonical = fs::canonicalize(path).map_err(|_| AppError::File.to_string())?;
    if !is_markdown_path(&canonical) {
        return Err(AppError::File.to_string());
    }
    state
        .selected_paths
        .lock()
        .map_err(|_| AppError::File.to_string())?
        .push(canonical.clone());
    let document = document_from_path(&canonical).map_err(|error| error.to_string())?;
    remember_path(&state, &canonical, &document.name, &document.modified_at)
        .map_err(|error| error.to_string())?;
    Ok(Some(document))
}

#[tauri::command]
fn open_dropped_document(
    path: String,
    state: State<'_, AppState>,
) -> Result<MarkdownDocument, String> {
    let canonical = fs::canonicalize(path).map_err(|_| AppError::File.to_string())?;
    if !is_markdown_path(&canonical) {
        return Err(AppError::File.to_string());
    }
    state
        .selected_paths
        .lock()
        .map_err(|_| AppError::File.to_string())?
        .push(canonical.clone());
    let document = document_from_path(&canonical).map_err(|error| error.to_string())?;
    remember_path(&state, &canonical, &document.name, &document.modified_at)
        .map_err(|error| error.to_string())?;
    Ok(document)
}

#[tauri::command]
fn open_linked_document(
    current_path: String,
    relative_path: String,
    state: State<'_, AppState>,
) -> Result<MarkdownDocument, String> {
    let current = canonical_selected(&state, &current_path).map_err(|error| error.to_string())?;
    let candidate = linked_document_path(&current, Path::new(&relative_path))
        .map_err(|error| error.to_string())?;
    state
        .selected_paths
        .lock()
        .map_err(|_| AppError::File.to_string())?
        .push(candidate.clone());
    let document = document_from_path(&candidate).map_err(|error| error.to_string())?;
    remember_path(&state, &candidate, &document.name, &document.modified_at)
        .map_err(|error| error.to_string())?;
    Ok(document)
}

#[tauri::command]
fn export_html(app: AppHandle, suggested_name: String, html: String) -> Result<bool, String> {
    let Some(file) = app
        .dialog()
        .file()
        .add_filter("HTML", &["html"])
        .set_file_name(suggested_name)
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = file.into_path().map_err(|_| AppError::Export.to_string())?;
    fs::write(path, html).map_err(|_| AppError::Export.to_string())?;
    Ok(true)
}

#[tauri::command]
fn take_startup_document(state: State<'_, AppState>) -> Result<Option<MarkdownDocument>, String> {
    let path = state
        .startup_path
        .lock()
        .map_err(|_| AppError::File.to_string())?
        .take();
    let Some(path) = path else {
        return Ok(None);
    };
    state
        .selected_paths
        .lock()
        .map_err(|_| AppError::File.to_string())?
        .push(path.clone());
    let document = document_from_path(&path).map_err(|error| error.to_string())?;
    remember_path(&state, &path, &document.name, &document.modified_at)
        .map_err(|error| error.to_string())?;
    Ok(Some(document))
}

#[tauri::command]
fn read_document(path: String, state: State<'_, AppState>) -> Result<MarkdownDocument, String> {
    let selected = canonical_selected(&state, &path).map_err(|error| error.to_string())?;
    document_from_path(&selected).map_err(|error| error.to_string())
}

#[tauri::command]
fn save_document(
    path: String,
    content: String,
    state: State<'_, AppState>,
) -> Result<MarkdownDocument, String> {
    let selected = canonical_selected(&state, &path).map_err(|error| error.to_string())?;
    fs::write(&selected, content).map_err(|_| AppError::File.to_string())?;
    document_from_path(&selected).map_err(|error| error.to_string())
}

#[tauri::command]
fn remember_document(
    path: String,
    name: String,
    modified_at: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let selected = canonical_selected(&state, &path).map_err(|error| error.to_string())?;
    remember_path(&state, &selected, &name, &modified_at)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn list_recent_documents(state: State<'_, AppState>) -> Result<Vec<RecentSummary>, String> {
    let connection = db_connection(&state).map_err(|error| error.to_string())?;
    let mut statement = connection.prepare("SELECT encrypted_data FROM biz_recent_document WHERE deleted = 0 ORDER BY update_time DESC LIMIT 40").map_err(|_| AppError::Database.to_string())?;
    let encrypted_rows = statement
        .query_map([], |row| row.get::<_, Vec<u8>>(0))
        .map_err(|_| AppError::Database.to_string())?;
    encrypted_rows
        .map(|row| {
            let payload = row.map_err(|_| AppError::Database.to_string())?;
            let data = decrypt(&state.key, &payload).map_err(|error| error.to_string())?;
            serde_json::from_slice::<RecentDocument>(&data)
                .map_err(|_| AppError::Storage.to_string())
        })
        .map(|entry| {
            entry.map(|recent| RecentSummary {
                id: recent.id,
                name: recent.name,
                folder: Path::new(&recent.path)
                    .parent()
                    .unwrap_or_else(|| Path::new(""))
                    .to_string_lossy()
                    .into_owned(),
                modified_at: recent.modified_at,
            })
        })
        .collect::<Result<Vec<_>, _>>()
}

#[tauri::command]
fn read_recent_document(
    id: String,
    state: State<'_, AppState>,
) -> Result<MarkdownDocument, String> {
    let connection = db_connection(&state).map_err(|error| error.to_string())?;
    let encrypted = connection
        .query_row(
            "SELECT encrypted_data FROM biz_recent_document WHERE id = ?1 AND deleted = 0",
            [id],
            |row| row.get::<_, Vec<u8>>(0),
        )
        .map_err(|_| AppError::File.to_string())?;
    let recent: RecentDocument = serde_json::from_slice(
        &decrypt(&state.key, &encrypted).map_err(|error| error.to_string())?,
    )
    .map_err(|_| AppError::Storage.to_string())?;
    let canonical = fs::canonicalize(recent.path).map_err(|_| AppError::File.to_string())?;
    state
        .selected_paths
        .lock()
        .map_err(|_| AppError::File.to_string())?
        .push(canonical.clone());
    document_from_path(&canonical).map_err(|error| error.to_string())
}

#[tauri::command]
fn clear_recent_documents(state: State<'_, AppState>) -> Result<(), String> {
    db_connection(&state)
        .and_then(|connection| {
            connection
                .execute(
                    "UPDATE biz_recent_document SET deleted = 1, update_time = CURRENT_TIMESTAMP",
                    [],
                )
                .map(|_| ())
                .map_err(Into::into)
        })
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn save_reading_position(
    path: String,
    position: f64,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let selected = canonical_selected(&state, &path).map_err(|error| error.to_string())?;
    let id = Uuid::new_v5(&Uuid::NAMESPACE_URL, selected.to_string_lossy().as_bytes()).to_string();
    let payload =
        encrypt(&state.key, &position.max(0.0).to_le_bytes()).map_err(|error| error.to_string())?;
    let connection = db_connection(&state).map_err(|error| error.to_string())?;
    connection.execute(
        "INSERT INTO biz_reading_state(document_id, encrypted_data) VALUES(?1, ?2)
         ON CONFLICT(document_id) DO UPDATE SET encrypted_data = excluded.encrypted_data, update_time = CURRENT_TIMESTAMP, deleted = 0",
        params![id, payload],
    ).map(|_| ()).map_err(|_| AppError::Database.to_string())
}

#[tauri::command]
fn load_reading_position(path: String, state: State<'_, AppState>) -> Result<Option<f64>, String> {
    let selected = canonical_selected(&state, &path).map_err(|error| error.to_string())?;
    let id = Uuid::new_v5(&Uuid::NAMESPACE_URL, selected.to_string_lossy().as_bytes()).to_string();
    let connection = db_connection(&state).map_err(|error| error.to_string())?;
    let encrypted = connection
        .query_row(
            "SELECT encrypted_data FROM biz_reading_state WHERE document_id = ?1 AND deleted = 0",
            [id],
            |row| row.get::<_, Vec<u8>>(0),
        )
        .optional()
        .map_err(|_| AppError::Database.to_string())?;
    encrypted
        .map(|data| {
            let bytes = decrypt(&state.key, &data).map_err(|error| error.to_string())?;
            let position: [u8; 8] = bytes.try_into().map_err(|_| AppError::Crypto.to_string())?;
            Ok(f64::from_le_bytes(position))
        })
        .transpose()
}

#[tauri::command]
fn save_settings(settings: ReaderSettings, state: State<'_, AppState>) -> Result<(), String> {
    let encrypted = encrypt(
        &state.key,
        &serde_json::to_vec(&settings).map_err(|_| AppError::Storage.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    db_connection(&state).and_then(|connection| connection.execute(
        "INSERT INTO sys_app_setting(setting_key, setting_value) VALUES('reader', ?1)
         ON CONFLICT(setting_key) DO UPDATE SET setting_value = excluded.setting_value, update_time = CURRENT_TIMESTAMP, deleted = 0",
        [encrypted],
    ).map(|_| ()).map_err(Into::into)).map_err(|error| error.to_string())
}

#[tauri::command]
fn load_settings(state: State<'_, AppState>) -> Result<ReaderSettings, String> {
    let connection = db_connection(&state).map_err(|error| error.to_string())?;
    let value = connection.query_row("SELECT setting_value FROM sys_app_setting WHERE setting_key = 'reader' AND deleted = 0", [], |row| row.get::<_, Vec<u8>>(0)).optional().map_err(|_| AppError::Database.to_string())?;
    let Some(value) = value else {
        return Ok(ReaderSettings {
            theme: "light".into(),
            font_size: 17,
            content_width: 860,
            sidebar_width: default_sidebar_width(),
            show_toc: true,
            show_info: true,
        });
    };
    serde_json::from_slice(&decrypt(&state.key, &value).map_err(|error| error.to_string())?)
        .map_err(|_| AppError::Storage.to_string())
}

#[tauri::command]
fn read_local_image(
    document_path: String,
    asset_path: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let document = canonical_selected(&state, &document_path).map_err(|error| error.to_string())?;
    let root = document
        .parent()
        .ok_or_else(|| AppError::AssetPath.to_string())?;
    let requested = PathBuf::from(asset_path);
    let requested = if requested.is_absolute() {
        requested
    } else {
        root.join(requested)
    };
    let candidate = fs::canonicalize(requested).map_err(|_| AppError::File.to_string())?;
    let allowed_root = root.parent().unwrap_or(root);
    if !candidate.starts_with(allowed_root) {
        return Err(AppError::AssetPath.to_string());
    }
    let bytes = fs::read(&candidate).map_err(|_| AppError::File.to_string())?;
    if bytes.len() > 20 * 1024 * 1024 {
        return Err(AppError::File.to_string());
    }
    let mime = match candidate
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => return Err(AppError::File.to_string()),
    };
    Ok(format!(
        "data:{mime};base64,{}",
        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes)
    ))
}

#[tauri::command]
fn watch_document(path: String, app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let selected = canonical_selected(&state, &path).map_err(|error| error.to_string())?;
    let watched_path = selected.clone();
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<Event>| {
        if let Ok(event) = result {
            if event
                .paths
                .iter()
                .any(|event_path| event_path == &watched_path)
            {
                let _ = app.emit(
                    "document-changed",
                    watched_path.to_string_lossy().to_string(),
                );
            }
        }
    })
    .map_err(|_| AppError::Watch.to_string())?;
    watcher
        .watch(&selected, RecursiveMode::NonRecursive)
        .map_err(|_| AppError::Watch.to_string())?;
    *state
        .watcher
        .lock()
        .map_err(|_| AppError::Watch.to_string())? = Some(watcher);
    Ok(())
}

#[tauri::command]
fn stop_watching(state: State<'_, AppState>) -> Result<(), String> {
    *state
        .watcher
        .lock()
        .map_err(|_| AppError::Watch.to_string())? = None;
    Ok(())
}

fn database_key(app: &AppHandle) -> Result<[u8; 32], AppError> {
    let entry = Entry::new(KEY_SERVICE, KEY_ACCOUNT).map_err(|_| AppError::Keyring)?;
    let encoded = match entry.get_password() {
        Ok(key) => key,
        Err(keyring::Error::NoEntry) => {
            let mut key_bytes = [0u8; 32];
            key_bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
            key_bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
            let key = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, key_bytes);
            entry.set_password(&key).map_err(|_| AppError::Keyring)?;
            key
        }
        Err(_) => return Err(AppError::Keyring),
    };
    let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, encoded)
        .map_err(|_| AppError::Keyring)?;
    let mut key = [0u8; 32];
    key.copy_from_slice(bytes.get(..32).ok_or(AppError::Keyring)?);
    let _ = app;
    Ok(key)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(path) = args
                .iter()
                .skip(1)
                .find(|value| is_markdown_path(Path::new(value)))
            {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
                let _ = app.emit("document-open-request", path);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let app_dir = app.path().app_data_dir()?;
            fs::create_dir_all(&app_dir)?;
            let db_path = app_dir.join("marklite.db");
            let key = database_key(app.handle()).map_err(std::io::Error::other)?;
            let db = Connection::open(&db_path)?;
            let migration = include_str!("../migrations/0001_init.sql");
            db.execute_batch(migration)?;
            app.manage(AppState {
                db_path,
                key,
                selected_paths: Arc::new(Mutex::new(Vec::new())),
                watcher: Arc::new(Mutex::new(None)),
                startup_path: Arc::new(Mutex::new(
                    std::env::args_os()
                        .skip(1)
                        .filter_map(|arg| arg.into_string().ok())
                        .find(|value| {
                            let path = Path::new(value);
                            is_markdown_path(path) && path.is_file()
                        })
                        .and_then(|value| fs::canonicalize(value).ok()),
                )),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_document_dialog,
            open_dropped_document,
            open_linked_document,
            export_html,
            take_startup_document,
            read_document,
            save_document,
            remember_document,
            list_recent_documents,
            read_recent_document,
            clear_recent_documents,
            save_reading_position,
            load_reading_position,
            save_settings,
            load_settings,
            read_local_image,
            watch_document,
            stop_watching
        ])
        .run(tauri::generate_context!())
        .expect("MarkLite desktop runtime failed");
}

#[cfg(test)]
mod tests {
    use super::{decrypt, encrypt, linked_document_path, ReaderSettings};
    use rusqlite::Connection;
    use std::{env, fs, path::Path};
    use uuid::Uuid;

    #[test]
    fn existing_reader_settings_get_the_default_sidebar_width() {
        let settings: ReaderSettings = serde_json::from_str(
            r#"{"theme":"dark","fontSize":19,"contentWidth":920,"showToc":true,"showInfo":false}"#,
        )
        .unwrap();
        assert_eq!(settings.sidebar_width, 288);
        assert_eq!(settings.theme, "dark");
        assert!(!settings.show_info);
    }

    #[test]
    fn linked_documents_stay_inside_the_current_folder() {
        let temporary = env::temp_dir().join(format!("marklite-links-{}", Uuid::new_v4()));
        let folder = temporary.join("docs");
        fs::create_dir_all(folder.join("nested")).expect("document folders are created");
        fs::write(folder.join("current.md"), "# Current").expect("current document is created");
        fs::write(folder.join("nested/next.markdown"), "# Next")
            .expect("linked document is created");
        fs::write(temporary.join("outside.md"), "# Outside").expect("outside document is created");
        fs::write(folder.join("notes.txt"), "plain text").expect("text file is created");

        let current = fs::canonicalize(folder.join("current.md")).expect("current path resolves");
        assert!(linked_document_path(&current, Path::new("nested/next.markdown")).is_ok());
        assert!(linked_document_path(&current, Path::new("../outside.md")).is_err());
        assert!(linked_document_path(&current, Path::new("notes.txt")).is_err());
        assert!(linked_document_path(&current, &temporary.join("outside.md")).is_err());

        fs::remove_dir_all(temporary).expect("temporary documents are removed");
    }

    #[test]
    fn encrypted_payload_round_trips_and_rejects_tampering() {
        let key = [42u8; 32];
        let secret = b"C:\\Users\\Reader\\notes.md";
        let mut encrypted = encrypt(&key, secret).expect("encryption succeeds");

        assert!(!encrypted
            .windows(secret.len())
            .any(|window| window == secret));
        assert_eq!(
            decrypt(&key, &encrypted).expect("decryption succeeds"),
            secret
        );

        encrypted[12] ^= 1;
        assert!(decrypt(&key, &encrypted).is_err());
    }

    #[test]
    fn sqlite_schema_keeps_sensitive_values_in_blob_columns() {
        let connection = Connection::open_in_memory().expect("in-memory database opens");
        connection
            .execute_batch(include_str!("../migrations/0001_init.sql"))
            .expect("schema applies");

        let recent_type: String = connection.query_row(
            "SELECT type FROM pragma_table_info('biz_recent_document') WHERE name = 'encrypted_data'",
            [],
            |row| row.get(0),
        ).expect("recent document encrypted column exists");
        let settings_type: String = connection.query_row(
            "SELECT type FROM pragma_table_info('sys_app_setting') WHERE name = 'setting_value'",
            [],
            |row| row.get(0),
        ).expect("settings encrypted column exists");

        assert_eq!(recent_type, "BLOB");
        assert_eq!(settings_type, "BLOB");
    }
}
