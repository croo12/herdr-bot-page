CREATE TABLE IF NOT EXISTS automations (
    id TEXT PRIMARY KEY,
    chat TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    bot TEXT NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    prompt TEXT NOT NULL,
    next_at INTEGER,
    interval_minutes INTEGER,
    paused INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS automations_due ON automations(next_at) WHERE paused = 0;
CREATE TABLE IF NOT EXISTS automation_runs (
    automation TEXT NOT NULL REFERENCES automations(id) ON DELETE CASCADE,
    started INTEGER NOT NULL,
    entry TEXT,
    error TEXT
);
