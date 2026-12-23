// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::credentials::keys::ClientKeyType;

use crate::signed::signed_payloads;

use super::v1::*;

signed_payloads!(
    SendMessageRequest = SendMessagePayload("SendMessagePayload", ClientKeyType),
    WelcomeInfoRequest = WelcomeInfoPayload("WelcomeInfoPayload", ClientKeyType),
    CreateGroupRequest = CreateGroupPayload("CreateGroupPayload", ClientKeyType),
    CreateApqGroupRequest = CreateApqGroupPayload("CreateApqGroupPayload", ClientKeyType),
    CreateGroupV2Prepare =
        CreateGroupV2PreparePayload("CreateGroupV2PreparePayload", ClientKeyType),
    GroupOperationRequest = GroupOperationPayload("GroupOperationPayload", ClientKeyType),
    ApqGroupOperationRequest = ApqGroupOperationPayload("ApqGroupOperationPayload", ClientKeyType),
    DeleteGroupRequest = DeleteGroupPayload("DeleteGroupPayload", ClientKeyType),
    ApqDeleteGroupRequest = ApqDeleteGroupPayload("ApqDeleteGroupPayload", ClientKeyType),
    TargetedMessageRequest = TargetedMessagePayload("TargetedMessagePayload", ClientKeyType),
    SelfRemoveRequest = SelfRemovePayload("SelfRemovePayload", ClientKeyType),
    ResyncRequest = ResyncPayload("ResyncPayload", ClientKeyType),
    ApqResyncRequest = ApqResyncPayload("ApqResyncPayload", ClientKeyType),
    UpdateProfileKeyRequest = UpdateProfileKeyPayload("UpdateProfileKeyPayload", ClientKeyType),
    ProvisionAttachmentRequest =
        ProvisionAttachmentPayload("ProvisionAttachmentPayload", ClientKeyType),
    GetAttachmentUrlRequest = GetAttachmentUrlPayload("GetAttachmentPayload", ClientKeyType),
    ApqSelfRemoveRequest = ApqSelfRemovePayload("ApqSelfRemovePayload", ClientKeyType),
);
