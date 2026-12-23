// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::crypto::signatures::keys::QsUserVerifyingKeyType;

use crate::signed::signed_payloads;

use super::v1::*;

signed_payloads!(
    LinkClientRequest =
        LinkClientRequestPayload("LinkClientRequestPayload", QsUserVerifyingKeyType),
);
