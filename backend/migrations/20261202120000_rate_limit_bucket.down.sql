-- SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
--
-- SPDX-License-Identifier: AGPL-3.0-or-later
--
DROP TABLE IF EXISTS rate_limit_bucket;

CREATE UNLOGGED TABLE allowance_record (
    key_value bytea PRIMARY KEY,
    remaining bigint NOT NULL,
    valid_until timestamptz NOT NULL
);
