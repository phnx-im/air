-- SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
--
-- SPDX-License-Identifier: AGPL-3.0-or-later
--
-- friendship_token_id: identifier derived from the friendship token.
-- key_package_public_key: HPKE public key derived from the friendship token.
-- friendship_token: NULL once the derived columns are set.
ALTER TABLE qs_user_record
ADD COLUMN friendship_token_id BYTEA UNIQUE,
ADD COLUMN key_package_public_key BYTEA,
ALTER COLUMN friendship_token
DROP NOT NULL;

-- SHA-256 of the key package plaintext before encryption.
ALTER TABLE qs_staged_key_package
ADD COLUMN key_package_hash BYTEA;
