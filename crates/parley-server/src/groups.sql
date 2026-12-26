CREATE TABLE IF NOT EXISTS homes (
    user_id TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    thread_id TEXT UNIQUE NOT NULL REFERENCES threads(id) ON DELETE CASCADE
);

CREATE VIEW IF NOT EXISTS active_homes AS
SELECT
    h.user_id,
    u.username,
    t.id AS thread_id,
    p.id AS project_id,
    p.slug AS project,
    t.slug AS thread,
    t.paused
FROM homes h
JOIN users u ON u.id = h.user_id
JOIN threads t ON t.id = h.thread_id
JOIN projects p ON p.id = t.project_id
WHERE p.owner_id = u.id AND p.deleted_at IS NULL AND t.deleted_at IS NULL;

CREATE TABLE IF NOT EXISTS boards (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NOT NULL,
    link TEXT NOT NULL,
    admin TEXT REFERENCES users(id) ON DELETE SET NULL
);

CREATE TABLE IF NOT EXISTS memberships (
    seniority INTEGER PRIMARY KEY AUTOINCREMENT,
    board TEXT NOT NULL REFERENCES boards(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    mode TEXT NOT NULL DEFAULT 'manual' CHECK (mode IN ('manual', 'mentions', 'all')),
    UNIQUE(board, user_id)
);

CREATE TRIGGER IF NOT EXISTS board_succession
AFTER DELETE ON memberships
BEGIN
    UPDATE boards
    SET admin = (
        SELECT user_id FROM memberships
        WHERE board = OLD.board
        ORDER BY seniority
        LIMIT 1
    )
    WHERE id = OLD.board AND (admin = OLD.user_id OR admin IS NULL);
    DELETE FROM boards WHERE id = OLD.board AND admin IS NULL;
END;

CREATE TABLE IF NOT EXISTS board_posts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    board TEXT NOT NULL REFERENCES boards(id) ON DELETE CASCADE,
    author TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    root INTEGER REFERENCES board_posts(id) ON DELETE CASCADE,
    body TEXT NOT NULL,
    created TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS board_history ON board_posts(board, id);

CREATE TABLE IF NOT EXISTS nudge_allowlist (
    host TEXT PRIMARY KEY,
    created_by TEXT REFERENCES users(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS user_nudge_privileges (
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    channel TEXT NOT NULL CHECK (channel IN ('email', 'dot', 'grokbot', 'claude', 'muse')),
    enabled INTEGER NOT NULL DEFAULT 1,
    PRIMARY KEY (user_id, channel)
);

CREATE TABLE IF NOT EXISTS user_nudge_destinations (
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    channel TEXT NOT NULL CHECK (channel IN ('email', 'dot', 'grokbot', 'claude', 'muse')),
    target TEXT NOT NULL,
    token TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL,
    PRIMARY KEY (user_id, channel)
);
