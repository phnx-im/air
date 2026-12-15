-- SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
--
-- SPDX-License-Identifier: AGPL-3.0-or-later
--
-- One leaky bucket per rate-limited key.
--
-- tat = theoretical arrival time is the time when the bucket has drained
-- empty, so `tat - now` is its fill level. A charge adds its drain time and
-- fits while the level stays within one window. A row with passed `tat` is
-- empty and can be removed.
CREATE UNLOGGED TABLE rate_limit_bucket (
    key_value BYTEA PRIMARY KEY,
    tat TIMESTAMPTZ NOT NULL
);

DROP TABLE allowance_record;
