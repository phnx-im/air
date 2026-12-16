-- SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
--
-- SPDX-License-Identifier: AGPL-3.0-or-later
--
-- Removes duplicate messages and makes Mimi IDs unique.
--
-- Lookups by Mimi ID return the first inserted row. Later copies are
-- considered as stale and are deleted.
DELETE FROM message AS m
WHERE
    m.mimi_id IS NOT NULL
    AND EXISTS (
        SELECT
            1
        FROM
            message AS p
        WHERE
            p.mimi_id = m.mimi_id
            AND p.rowid < m.rowid
    );

DROP INDEX idx_message_mimi_id;

CREATE UNIQUE INDEX idx_message_mimi_id ON message (mimi_id);
