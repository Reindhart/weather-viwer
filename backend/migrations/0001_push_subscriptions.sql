-- One row per device that wants push notifications. No accounts: the push endpoint is the identity.
-- Location is a coarse cell (rounded to 0.25°, ~25 km), never the exact position.
CREATE TABLE IF NOT EXISTS push_subscriptions (
    id         BIGSERIAL PRIMARY KEY,
    platform   TEXT        NOT NULL CHECK (platform IN ('web', 'android')),
    endpoint   TEXT        NOT NULL UNIQUE CHECK (length(endpoint) <= 1024), -- Web Push URL or Android token
    p256dh     TEXT        CHECK (length(p256dh) <= 256),                    -- Web Push encryption keys (web only)
    auth       TEXT        CHECK (length(auth) <= 64),
    cell_lat   REAL        NOT NULL CHECK (cell_lat BETWEEN -90 AND 90),
    cell_lon   REAL        NOT NULL CHECK (cell_lon BETWEEN -180 AND 180),
    kinds      TEXT[]      NOT NULL CHECK (cardinality(kinds) BETWEEN 1 AND 16),  -- enabled alerts: air, uv, extreme…
    sent       JSONB       NOT NULL DEFAULT '{}',  -- alert key -> last sent (epoch ms), for the repeat TTL
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen  TIMESTAMPTZ NOT NULL DEFAULT now()  -- refreshed on every subscribe; stale rows get deleted
);

-- The periodic check walks subscriptions cell by cell.
CREATE INDEX IF NOT EXISTS push_subscriptions_cell ON push_subscriptions (cell_lat, cell_lon);
