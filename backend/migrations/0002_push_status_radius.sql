-- Rain-ring radius for the "radius" alert, and per-endpoint abuse tracking:
-- `changes` counts subscribe calls inside the current 30 s window (starting at `window_start`);
-- a burst moves `status` ok -> warning -> bot, and bots get no pushes and no more updates.
ALTER TABLE push_subscriptions
    ADD COLUMN IF NOT EXISTS radius_km    SMALLINT    CHECK (radius_km IN (10, 25, 50)),
    ADD COLUMN IF NOT EXISTS status       TEXT        NOT NULL DEFAULT 'ok' CHECK (status IN ('ok', 'warning', 'bot')),
    ADD COLUMN IF NOT EXISTS status_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    ADD COLUMN IF NOT EXISTS changes      SMALLINT    NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS window_start TIMESTAMPTZ NOT NULL DEFAULT now();
