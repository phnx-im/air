-- SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
--
-- SPDX-License-Identifier: AGPL-3.0-or-later
ALTER TABLE qs_user_record
DROP COLUMN friendship_token_id,
DROP COLUMN key_package_public_key,
ALTER COLUMN friendship_token
SET
    NOT NULL;

ALTER TABLE qs_staged_key_package
DROP COLUMN key_package_hash;
