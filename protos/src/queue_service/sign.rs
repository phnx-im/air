// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::crypto::signatures::keys::{QsClientVerifyingKeyType, QsUserVerifyingKeyType};

use crate::signed::signed_payloads;

use super::v1::*;

signed_payloads!(
    UpdateUserRequest = UpdateUserPayload("UpdateUserPayload", QsUserVerifyingKeyType),
    DeleteUserRequest = DeleteUserPayload("DeleteUserPayload", QsUserVerifyingKeyType),
    CreateClientRequest = CreateClientPayload("CreateClientPayload", QsUserVerifyingKeyType),
    UpdateClientRequest = UpdateClientPayload("UpdateClientPayload", QsClientVerifyingKeyType),
    DeleteClientRequest = DeleteClientPayload("DeleteClientPayload", QsClientVerifyingKeyType),
    StageKeyPackagesRequest =
        StageKeyPackagesPayload("StageKeyPackagesPayload", QsClientVerifyingKeyType),
    PublishKeyPackagesRequest =
        PublishKeyPackagesPayload("PublishKeyPackagesPayload", QsClientVerifyingKeyType),
    PublishApqKeyPackagesRequest =
        PublishApqKeyPackagesPayload("PublishApqKeyPackagesRequest", QsClientVerifyingKeyType),
    InitListenRequest = InitListenPayload("InitListenPayload", QsClientVerifyingKeyType),
);
