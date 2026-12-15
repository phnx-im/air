-- SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
--
-- SPDX-License-Identifier: AGPL-3.0-or-later
CREATE TABLE as_token_allowance (
    user_uuid UUID NOT NULL,
    user_domain TEXT NOT NULL,
    operation_type SMALLINT NOT NULL,
    remaining SMALLINT NOT NULL,
    valid_until TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (user_uuid, user_domain, operation_type),
    FOREIGN KEY (user_uuid, user_domain) REFERENCES as_user_record (user_uuid, user_domain) ON DELETE CASCADE
);
