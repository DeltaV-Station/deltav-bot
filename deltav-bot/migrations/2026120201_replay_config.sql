CREATE TABLE IF NOT EXISTS replay_config (
    id             INTEGER PRIMARY KEY CHECK (id = 1),
    vast_api_key   TEXT,
    replay_api_url TEXT
);