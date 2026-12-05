CREATE TABLE IF NOT EXISTS replay_config (
    id                  INTEGER PRIMARY KEY CHECK (id = 1),
    vast_api_key        TEXT,
    replay_api_url      TEXT,
    docker_image        TEXT,
    max_cost_usd        REAL,
    default_ttl_minutes INTEGER
);