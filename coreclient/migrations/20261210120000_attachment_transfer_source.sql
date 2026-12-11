-- SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
--
-- SPDX-License-Identifier: AGPL-3.0-or-later
--
-- Records the owned source file of an upload until it is processed.
ALTER TABLE attachment_transfer
ADD COLUMN source_path TEXT;
