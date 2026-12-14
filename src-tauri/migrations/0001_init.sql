PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS biz_recent_document (
    id              TEXT NOT NULL PRIMARY KEY,
    encrypted_data  BLOB NOT NULL,
    encryption_ver  INTEGER NOT NULL DEFAULT 1,
    create_time     TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    update_time     TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    create_by       TEXT NOT NULL DEFAULT 'local',
    update_by       TEXT NOT NULL DEFAULT 'local',
    deleted         INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

CREATE INDEX IF NOT EXISTS idx_biz_recent_document_update_time
    ON biz_recent_document (update_time DESC)
    WHERE deleted = 0;

CREATE TABLE IF NOT EXISTS biz_reading_state (
    document_id     TEXT NOT NULL PRIMARY KEY,
    encrypted_data  BLOB NOT NULL,
    encryption_ver  INTEGER NOT NULL DEFAULT 1,
    create_time     TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    update_time     TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    create_by       TEXT NOT NULL DEFAULT 'local',
    update_by       TEXT NOT NULL DEFAULT 'local',
    deleted         INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
    FOREIGN KEY (document_id) REFERENCES biz_recent_document (id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS sys_app_setting (
    setting_key     TEXT NOT NULL PRIMARY KEY,
    setting_value  TEXT NOT NULL,
    create_time     TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    update_time     TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    create_by       TEXT NOT NULL DEFAULT 'local',
    update_by       TEXT NOT NULL DEFAULT 'local',
    deleted         INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
