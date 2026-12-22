// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::credentials::keys::{ClientKeyType, UsernameKeyType};

use crate::signed::signed_payloads;

use super::v1::*;

signed_payloads!(
    DeleteUserRequest = DeleteUserPayload("DeleteUserPayload", ClientKeyType),
    PublishConnectionPackagesRequest =
        PublishConnectionPackagesPayload("PublishConnectionPackagesPayload", UsernameKeyType),
    StageUserProfileRequest = StageUserProfilePayload("StageUserProfilePayload", ClientKeyType),
    MergeUserProfileRequest = MergeUserProfilePayload("MergeUserProfilePayload", ClientKeyType),
    IssueTokenBatchRequest = IssueTokenBatchPayload("IssueTokenBatchPayload", ClientKeyType),
    ReportSpamRequest = ReportSpamPayload("ReportSpamPayload", ClientKeyType),
    CreateUsernameRequest = CreateUsernamePayload("CreateHandlePayload", UsernameKeyType),
    DeleteUsernameRequest = DeleteUsernamePayload("DeleteHandlePayload", UsernameKeyType),
    RefreshUsernameRequest = RefreshUsernamePayload("RefreshHandlePayload", UsernameKeyType),
    InitListenUsernameRequest =
        InitListenUsernamePayload("InitListenHandleRequest", UsernameKeyType),
);
