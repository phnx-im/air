-- SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
--
-- SPDX-License-Identifier: AGPL-3.0-or-later
--
-- Lets the notification rebuild find a chat's newest reactions without
-- scanning all messages.
CREATE INDEX idx_reaction_chat_id_created_at ON reaction (chat_id, created_at);
