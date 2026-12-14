-- Sintonia Social — esquema inicial (SQLite).
--
-- Datas: TEXT em RFC 3339 / UTC, sempre gravadas pelo Rust (sem DEFAULT de
-- data no SQL, para o formato ser um só e a comparação por texto funcionar).
-- Chaves estrangeiras: ligadas na conexão (`foreign_keys = ON`, ver src/db.rs).
-- Regra do ecossistema Sintonia: coluna nova é sempre opcional ou com padrão
-- que mantém o comportamento antigo; migrações novas vão em 002_*.sql etc.

-- ---------------------------------------------------------------------------
-- Login salvo das plataformas
-- ---------------------------------------------------------------------------
CREATE TABLE oauth_tokens (
    platform              TEXT PRIMARY KEY CHECK (platform IN ('youtube', 'facebook')),
    -- YouTube: access_token do Google. Facebook: Page Access Token.
    access_token          TEXT NOT NULL,
    -- YouTube: refresh_token (renova o access_token sozinho).
    refresh_token         TEXT,
    token_type            TEXT NOT NULL DEFAULT 'Bearer',
    scope                 TEXT,
    -- NULL = não expira (Page Access Token derivado de token de longa duração).
    expires_at            TEXT,
    -- Facebook: User Access Token de longa duração (~60 dias) que gerou o da página.
    user_access_token     TEXT,
    user_token_expires_at TEXT,
    account_id            TEXT,   -- canal do YouTube / ID da página do Facebook
    account_name          TEXT,
    last_refresh_at       TEXT,
    last_error            TEXT,   -- preenchido quando precisa reconectar
    updated_at            TEXT NOT NULL
);

-- Parâmetro `state` do OAuth (anti-CSRF), vale por poucos minutos.
CREATE TABLE oauth_states (
    state      TEXT PRIMARY KEY,
    platform   TEXT NOT NULL CHECK (platform IN ('youtube', 'facebook')),
    created_at TEXT NOT NULL
);

-- ---------------------------------------------------------------------------
-- Destinos fixos
-- ---------------------------------------------------------------------------
-- liveStream reutilizável do YouTube: a mesma URL/chave em todas as lives.
CREATE TABLE youtube_stream (
    id                      INTEGER PRIMARY KEY CHECK (id = 1),
    stream_id               TEXT NOT NULL,
    title                   TEXT NOT NULL,
    ingestion_address       TEXT NOT NULL,  -- rtmp://a.rtmp.youtube.com/live2
    rtmps_ingestion_address TEXT,           -- rtmps://a.rtmps.youtube.com/live2
    stream_name             TEXT NOT NULL,  -- a Stream Key
    created_at              TEXT NOT NULL,
    updated_at              TEXT NOT NULL
);

-- Instagram: pré-requisito obrigatório = conta PROFISSIONAL (Criador de
-- Conteúdo ou Comercial) com a função de Live liberada (Instagram Live
-- Producer). Sem esta linha confirmada, nenhuma live aceita destino Instagram.
CREATE TABLE instagram_account (
    id           INTEGER PRIMARY KEY CHECK (id = 1),
    username     TEXT NOT NULL,
    account_type TEXT NOT NULL CHECK (account_type IN ('creator', 'business')),
    live_enabled INTEGER NOT NULL DEFAULT 0 CHECK (live_enabled IN (0, 1)),
    confirmed_at TEXT,
    updated_at   TEXT NOT NULL
);

-- ---------------------------------------------------------------------------
-- Lives (agendamentos) e destinos
-- ---------------------------------------------------------------------------
CREATE TABLE lives (
    id                  TEXT PRIMARY KEY,  -- UUID v4
    title               TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 100),
    description         TEXT NOT NULL DEFAULT '' CHECK (length(description) <= 5000),
    status              TEXT NOT NULL
                        CHECK (status IN ('scheduled', 'ready', 'starting', 'live', 'ended', 'error')),
    scheduled_at        TEXT,
    auto_publish        INTEGER NOT NULL DEFAULT 0 CHECK (auto_publish IN (0, 1)),
    privacy             TEXT NOT NULL DEFAULT 'public'
                        CHECK (privacy IN ('public', 'unlisted', 'private')),
    golive_requested_at TEXT,
    went_live_at        TEXT,
    ended_at            TEXT,
    last_error          TEXT,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);
CREATE INDEX idx_lives_status_agenda ON lives (status, scheduled_at);

CREATE TABLE live_targets (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    live_id     TEXT NOT NULL REFERENCES lives (id) ON DELETE CASCADE,
    platform    TEXT NOT NULL CHECK (platform IN ('youtube', 'facebook', 'instagram')),
    status      TEXT NOT NULL
                CHECK (status IN ('pending', 'ready', 'waiting_signal', 'live', 'manual', 'ended', 'error')),
    rtmp_url    TEXT,
    stream_key  TEXT,
    external_id TEXT,  -- liveBroadcast.id (YouTube) / live_video.id (Facebook)
    last_error  TEXT,
    attempts    INTEGER NOT NULL DEFAULT 0,
    updated_at  TEXT NOT NULL,
    UNIQUE (live_id, platform)
);

-- Histórico do que aconteceu com cada live (criação, liberação, erros...).
CREATE TABLE live_events (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    live_id TEXT NOT NULL REFERENCES lives (id) ON DELETE CASCADE,
    at      TEXT NOT NULL,
    kind    TEXT NOT NULL,
    detail  TEXT
);
CREATE INDEX idx_live_events_live ON live_events (live_id, at);

-- ---------------------------------------------------------------------------
-- Teste soak (só usado pelo modo soak; vazio em produção)
-- ---------------------------------------------------------------------------
CREATE TABLE soak_runs (
    id                TEXT PRIMARY KEY,
    started_at        TEXT NOT NULL,
    finished_at       TEXT,
    status            TEXT NOT NULL CHECK (status IN ('running', 'passed', 'failed', 'aborted')),
    config_json       TEXT NOT NULL,
    cycles            INTEGER NOT NULL DEFAULT 0,
    requests          INTEGER NOT NULL DEFAULT 0,
    ok                INTEGER NOT NULL DEFAULT 0,
    platform_errors   INTEGER NOT NULL DEFAULT 0,  -- falhas injetadas/esperadas
    unexpected_errors INTEGER NOT NULL DEFAULT 0,  -- o que reprova o soak
    report_json       TEXT
);

CREATE TABLE soak_metrics (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id            TEXT NOT NULL REFERENCES soak_runs (id) ON DELETE CASCADE,
    at                TEXT NOT NULL,
    elapsed_secs      INTEGER NOT NULL,
    cycles            INTEGER NOT NULL,
    requests          INTEGER NOT NULL,
    ok                INTEGER NOT NULL,
    platform_errors   INTEGER NOT NULL,
    unexpected_errors INTEGER NOT NULL,
    p50_ms            REAL,
    p95_ms            REAL,
    p99_ms            REAL,
    max_ms            REAL,
    rss_bytes         INTEGER,
    cpu_percent       REAL,
    mediamtx_ok       INTEGER,  -- 1 = API do MediaMTX respondeu nesta janela
    mediamtx_paths    INTEGER,
    token_refreshes   INTEGER
);
CREATE INDEX idx_soak_metrics_run ON soak_metrics (run_id, at);
