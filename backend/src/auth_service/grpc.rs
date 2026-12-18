// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::fmt;

use airprotos::{
    auth_service::v1::{auth_service_server, *},
    client::signed_connection_package::SignedConnectionPackageIn,
    common::v1::{ClientMetadata, UserId},
    signed::{SignedNestedRequest, SignedRequest, VerifiableRequest},
    validation::MissingFieldExt,
};
use chrono::Utc;
use displaydoc::Display;
use futures_util::stream::BoxStream;
use metrics::counter;

use aircommon::{
    credentials::keys,
    crypto::{
        indexed_aead::keys::UserProfileKeyIndex,
        signatures::{
            private_keys::{SignatureVerificationError, VerifyingKeyBehaviour},
            signable::{Verifiable, VerifiedStruct},
        },
    },
    identifiers,
    limits::{MAX_CONNECTION_PACKAGE_BYTES, MAX_CONNECTION_PACKAGES_PER_REQUEST},
    messages::{
        client_as::AsCredentialsParams,
        client_as_out::{
            GetUserProfileParams, MergeUserProfileParamsTbs, RegisterUserParamsIn,
            StageUserProfileParamsTbs,
        },
        push_token::{PushToken, PushTokenOperator},
    },
};
use privacypass::{
    amortized_tokens::{AmortizedBatchTokenRequest, AmortizedToken},
    private_tokens::Ristretto255,
};
use semver::Version;
use sqlx::{PgConnection, Postgres, pool::PoolConnection};
use tls_codec::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_stream::StreamExt;
use tokio_util::task::TaskTracker;
use tonic::{Request, Response, Status, Streaming, async_trait};
use tracing::{error, warn};

use crate::{
    auth_service::{
        client_api::{privacy_pass::TokenBatchIssuance, user::RegistrationOutcome},
        invitation_code_record::{CODES_PER_DAY, InvitationCodeRecord},
        registration_gate::GateDecision,
        usernames::ConnectUsernameProtocol,
    },
    client_ip::ClientIp,
    errors::auth_service::RedeemTokenError,
    listen_session::{ListenRequestHandler, spawn_listen_session},
    rate_limiter::{Identity, RpcMethod, auth_failure, charge_identity},
    settings::IdentityRateLimitsSettings,
};

use super::{
    AuthService,
    client_record::ClientRecord,
    usernames::{UsernameQueues, UsernameRecord, UsernameRefresh},
};

async fn load_client_verifying_key(
    connection: &mut PgConnection,
    user_id: &identifiers::UserId,
) -> Result<keys::ClientVerifyingKey, Status> {
    ClientRecord::load(connection, user_id)
        .await
        .map_err(|error| {
            error!(%error, ?user_id, "failed to load client");
            Status::internal("database error")
        })?
        .map(|record| record.credential.verifying_key().clone())
        .ok_or_else(|| Status::not_found("unknown client"))
}

async fn load_username_verifying_key(
    connection: &mut PgConnection,
    hash: identifiers::UsernameHash,
) -> Result<keys::UsernameVerifyingKey, Status> {
    UsernameRecord::load_verifying_key(connection, &hash)
        .await
        .map_err(|error| {
            error!(%error, "failed to load verifying key");
            Status::internal("database error")
        })?
        .ok_or_else(|| Status::not_found("unknown username"))
}

/// Rejects a connection package upload that exceeds the shared limits.
///
/// Runs before the username is looked up and before any package is parsed.
fn check_connection_package_limits(packages: &[SignedConnectionPackage]) -> Result<(), Status> {
    if packages.len() > MAX_CONNECTION_PACKAGES_PER_REQUEST {
        return Err(Status::invalid_argument("too many connection packages"));
    }
    for package in packages {
        let signature_len = package
            .signature
            .as_ref()
            .map_or(0, |signature| signature.value.len());
        if package.payload.len() + signature_len > MAX_CONNECTION_PACKAGE_BYTES {
            return Err(Status::invalid_argument("connection package too large"));
        }
    }
    Ok(())
}

pub struct GrpcAs {
    inner: AuthService,
    tasks: TaskTracker,
    identity_limits: IdentityRateLimitsSettings,
}

impl GrpcAs {
    pub fn new(inner: AuthService, tasks: TaskTracker) -> Self {
        Self {
            inner,
            tasks,
            identity_limits: IdentityRateLimitsSettings::default(),
        }
    }

    /// Sets the limits per gRPC method and authenticated identity.
    pub fn with_identity_limits(mut self, limits: IdentityRateLimitsSettings) -> Self {
        self.identity_limits = limits;
        self
    }

    async fn verify_user_auth<R, P, const TAG: u32>(
        &self,
        method: RpcMethod,
        request: SignedRequest<R, TAG>,
    ) -> Result<(identifiers::UserId, P), Status>
    where
        R: WithUserId + VerifiableRequest,
        P: VerifiedStruct<SignedRequest<R, TAG>>,
    {
        let user_id = request.inner().user_id()?;
        let mut connection = self.acquire_connection().await?;
        let client_verifying_key = load_client_verifying_key(&mut connection, &user_id)
            .await
            .map_err(auth_failure)?;
        let payload = self
            .verify_request(request, &client_verifying_key)
            .map_err(auth_failure)?;
        charge_identity(
            &mut connection,
            &self.identity_limits,
            method,
            Identity::AsUser(&user_id),
        )
        .await?;
        Ok((user_id, payload))
    }

    async fn acquire_connection(&self) -> Result<PoolConnection<Postgres>, Status> {
        self.inner.db_pool.acquire().await.map_err(|error| {
            error!(%error, "failed to acquire connection");
            Status::internal("database error")
        })
    }

    async fn verify_username_auth<R, P, const TAG: u32>(
        &self,
        method: RpcMethod,
        request: SignedRequest<R, TAG>,
    ) -> Result<(identifiers::UsernameHash, P), Status>
    where
        R: WithUsernameHash + VerifiableRequest + fmt::Debug,
        P: VerifiedStruct<SignedRequest<R, TAG>>,
    {
        let hash = request.inner().username_hash()?;
        let mut connection = self.acquire_connection().await?;
        let verifying_key = load_username_verifying_key(&mut connection, hash)
            .await
            .map_err(auth_failure)?;
        let payload = self
            .verify_request(request, &verifying_key)
            .map_err(auth_failure)?;
        charge_identity(
            &mut connection,
            &self.identity_limits,
            method,
            Identity::AsUsername(&hash),
        )
        .await?;
        Ok((hash, payload))
    }

    fn verify_request<R, P>(
        &self,
        request: R,
        verifying_key: impl VerifyingKeyBehaviour,
    ) -> Result<P, Status>
    where
        R: Verifiable,
        P: VerifiedStruct<R>,
    {
        request.verify(verifying_key).map_err(|error| match error {
            SignatureVerificationError::VerificationFailure => {
                Status::unauthenticated("invalid signature")
            }
            SignatureVerificationError::LibraryError(_) => Status::internal("unrecoverable error"),
        })
    }

    fn verify_client_version(
        &self,
        client_metadata: Option<&ClientMetadata>,
    ) -> Result<Option<Version>, Status> {
        let verified = self
            .inner
            .version_policy
            .verify_client_version(client_metadata, Utc::now())?;
        Ok(verified.version)
    }

    /// The challenge kinds this server verifies, on the wire.
    fn challenge_types(&self) -> Vec<i32> {
        self.inner
            .accepted_challenges()
            .into_iter()
            .map(|kind| ChallengeType::from(kind).into())
            .collect()
    }

    /// Turns a registration down for carrying no challenge the gate accepts.
    fn challenge_required(&self) -> RegisterUserResponse {
        RegisterUserResponse {
            outcome: Some(register_user_response::Outcome::ChallengeRequired(
                ChallengeRequired {
                    accepted_challenges: self.challenge_types(),
                },
            )),
        }
    }
}

#[async_trait]
impl auth_service_server::AuthService for GrpcAs {
    async fn check_invitation_code(
        &self,
        request: Request<CheckInvitationCodeRequest>,
    ) -> Result<Response<CheckInvitationCodeResponse>, Status> {
        let request = request.into_inner();
        self.verify_client_version(request.client_metadata.as_ref())?;

        let code = request
            .invitation_code
            .ok_or_missing_field("invitation_code")?;

        if !InvitationCodeRecord::validate_code(&code.code) {
            return Err(Status::invalid_argument("invalid invitation code"));
        }

        if self.inner.unredeemable_code.as_deref() == Some(&code.code) {
            counter!("air_invitation_codes_checked_total", "is_valid" => "true").increment(1);
            return Ok(Response::new(CheckInvitationCodeResponse {
                is_valid: true,
            }));
        }

        let record = InvitationCodeRecord::load(&self.inner.db_pool, &code.code)
            .await
            .map_err(|error| {
                error!(%error, "failed to load invitation code");
                Status::internal("database error")
            })?;

        let is_valid = record.filter(|r| !r.redeemed).is_some();

        counter!(
            "air_invitation_codes_checked_total",
            "is_valid" => if is_valid { "true" } else { "false" },
        )
        .increment(1);

        Ok(Response::new(CheckInvitationCodeResponse { is_valid }))
    }

    async fn get_invitation_codes(
        &self,
        request: Request<GetInvitationCodesRequest>,
    ) -> Result<Response<GetInvitationCodesResponse>, Status> {
        // note: this endpoint is anonymous by design
        let request = request.into_inner();

        // Check len of request.tokens
        if request.tokens.len() > 10 {
            return Err(Status::invalid_argument("too many tokens requested"));
        }

        let tokens: Result<Vec<_>, _> = request
            .tokens
            .into_iter()
            .map(|bytes| AmortizedToken::<Ristretto255>::tls_deserialize_exact(bytes.as_slice()))
            .collect();

        let tokens = tokens.map_err(|error| {
            warn!(%error, "failed to deserialise token");
            Status::invalid_argument("invalid token")
        })?;

        let mut txn = self.inner.db_pool.begin().await.map_err(|error| {
            error!(%error, "failed to start txn");
            Status::internal("database error")
        })?;

        let codes_today = InvitationCodeRecord::lock_and_count_codes_issued_today(&mut txn)
            .await
            .map_err(|error| {
                error!(%error, "failed to lock table and count codes issued today");
                Status::internal("database error")
            })?;

        if codes_today + (tokens.len() as u64) > CODES_PER_DAY {
            return Err(Status::resource_exhausted("too many codes generated today"));
        }

        let mut redeem_error: Option<RedeemTokenError> = None;
        let mut invitation_codes = Vec::new();
        for token in tokens {
            // redeem the token
            if let Err(error) = self
                .inner
                .as_redeem_token(txn.as_mut(), token, OperationType::GetInviteCode)
                .await
            {
                warn!(%error, "failed to redeem token to get invitation code");
                redeem_error = Some(error);
                continue;
            }

            // if the token could be redeemed, issue a new invite code
            let code = InvitationCodeRecord::generate(txn.as_mut())
                .await
                .map_err(|error| {
                    error!(%error, "database error");
                    Status::internal("database error")
                })?;

            invitation_codes.push(InvitationCode { code });
            counter!("air_invitation_codes_issued_total").increment(1);
        }

        // We only fail when nothing at all could be issued: the client sends a single token and
        // relies on an error status to classify it as burned and drop it. Returning before the
        // commit also rolls back the nonce state of the failed redemptions.
        if invitation_codes.is_empty()
            && let Some(error) = redeem_error
        {
            return Err(error.into());
        }

        txn.commit().await.map_err(|error| {
            error!(%error, "failed to commit transaction");
            Status::internal("database error")
        })?;

        Ok(Response::new(GetInvitationCodesResponse {
            invitation_codes,
        }))
    }

    async fn register_user(
        &self,
        request: Request<RegisterUserRequest>,
    ) -> Result<Response<RegisterUserResponse>, Status> {
        use register_user_response::Outcome;

        let client_ip = request.extensions().get::<ClientIp>().copied();
        let request = request.into_inner();
        self.verify_client_version(request.client_metadata.as_ref())?;

        let decision = self
            .inner
            .registration_gate()
            .admit(&self.inner.db_pool, client_ip)
            .await;
        report_gate_reason(decision);

        // A response the gate did not ask for is left unspent.
        let challenge = if decision.challenge_required() {
            let Some(challenge) = self.inner.select_challenge(&request) else {
                return Ok(Response::new(self.challenge_required()));
            };
            Some(challenge)
        } else {
            None
        };
        let gated = challenge.is_some();

        let params = RegisterUserParamsIn {
            client_payload: request
                .user_credential_payload
                .ok_or_missing_field("client_payload")?
                .try_into()?,
            encrypted_user_profile: request
                .encrypted_user_profile
                .ok_or_missing_field("encrypted_user_profile")?
                .try_into()?,
        };
        let outcome = self
            .inner
            .as_init_user_registration(params, challenge)
            .await?;

        let outcome = match outcome {
            RegistrationOutcome::Registered(response) => {
                counter!("air_registrations_total", "gated" => gated.to_string()).increment(1);
                Outcome::UserCredential(response.user_credential.into())
            }
            RegistrationOutcome::ChallengeRejected => {
                Outcome::ChallengeRejected(ChallengeRejected {})
            }
        };

        Ok(Response::new(RegisterUserResponse {
            outcome: Some(outcome),
        }))
    }

    async fn get_registration_info(
        &self,
        request: Request<GetRegistrationInfoRequest>,
    ) -> Result<Response<GetRegistrationInfoResponse>, Status> {
        let client_ip = request.extensions().get::<ClientIp>().copied();

        // Presence is required, but the version is not enforced: this endpoint
        // has to answer any client, and enforcement happens at RegisterUser.
        request
            .get_ref()
            .client_metadata
            .as_ref()
            .ok_or_missing_field("client_metadata")?;

        let decision = self
            .inner
            .registration_gate()
            .decide(&self.inner.db_pool, client_ip)
            .await;

        Ok(Response::new(GetRegistrationInfoResponse {
            challenge_required: decision.challenge_required(),
            accepted_challenges: self.challenge_types(),
        }))
    }

    async fn create_admission_session(
        &self,
        request: Request<CreateAdmissionSessionRequest>,
    ) -> Result<Response<CreateAdmissionSessionResponse>, Status> {
        let request = request.into_inner();
        self.verify_client_version(request.client_metadata.as_ref())?;

        let operator = match request.platform() {
            PushPlatform::Apple => PushTokenOperator::Apple,
            PushPlatform::Google => PushTokenOperator::Google,
            PushPlatform::Unspecified => {
                return Err(Status::invalid_argument("unknown push platform"));
            }
        };
        let push_token = PushToken::new(operator, request.push_token);

        let session = self.inner.create_admission_session(push_token).await?;

        Ok(Response::new(CreateAdmissionSessionResponse {
            session_id: Some(session.session_id.into()),
            lifetime_seconds: u32::try_from(session.lifetime.num_seconds()).unwrap_or(u32::MAX),
        }))
    }

    async fn delete_user(
        &self,
        request: Request<SignedRequest<DeleteUserRequest>>,
    ) -> Result<Response<DeleteUserResponse>, Status> {
        let signed_request = request.into_inner();
        let (user_id, payload) = self
            .verify_user_auth::<_, DeleteUserPayload, _>(RpcMethod::DeleteUser, signed_request)
            .await?;
        self.verify_client_version(payload.client_metadata.as_ref())?;
        let payload_user_id: identifiers::UserId =
            payload.user_id.ok_or_missing_field("user_id")?.try_into()?;
        if payload_user_id != user_id {
            return Err(Status::invalid_argument("only possible to delete own user"));
        }
        self.inner.as_delete_user(&user_id).await?;
        Ok(Response::new(DeleteUserResponse {}))
    }

    async fn publish_connection_packages(
        &self,
        request: Request<SignedRequest<PublishConnectionPackagesRequest>>,
    ) -> Result<Response<PublishConnectionPackagesResponse>, Status> {
        let request = request.into_inner();

        let payload = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?;
        self.verify_client_version(payload.client_metadata.as_ref())?;
        check_connection_package_limits(&payload.signed_connection_packages)?;
        let hash: identifiers::UsernameHash = payload
            .hash
            .clone()
            .ok_or_missing_field("hash")?
            .try_into()?;
        let mut connection = self.acquire_connection().await?;
        let username_verifying_key = load_username_verifying_key(&mut connection, hash)
            .await
            .map_err(auth_failure)?;
        let payload = self
            .verify_request::<_, PublishConnectionPackagesPayload>(request, &username_verifying_key)
            .map_err(auth_failure)?;
        charge_identity(
            &mut connection,
            &self.identity_limits,
            RpcMethod::PublishConnectionPackages,
            Identity::AsUsername(&hash),
        )
        .await?;
        drop(connection);
        // Legacy packages are dropped. Clients publish them only together with
        // a signed last resort package, which a fetch always serves first.
        let signed_connection_packages = payload
            .signed_connection_packages
            .into_iter()
            .map(|package| package.try_into())
            .collect::<Result<Vec<SignedConnectionPackageIn>, _>>()?;
        self.inner
            .as_publish_connection_packages_for_handle(
                &hash,
                &username_verifying_key,
                signed_connection_packages,
            )
            .await?;

        Ok(Response::new(PublishConnectionPackagesResponse {}))
    }

    async fn as_credentials(
        &self,
        request: Request<AsCredentialsRequest>,
    ) -> Result<Response<AsCredentialsResponse>, Status> {
        self.verify_client_version(request.into_inner().client_metadata.as_ref())?;
        let response = self.inner.as_credentials(AsCredentialsParams {}).await?;
        Ok(Response::new(AsCredentialsResponse {
            as_credentials: response
                .as_credentials
                .into_iter()
                .map(From::from)
                .collect(),
            as_intermediate_credentials: response
                .as_intermediate_credentials
                .into_iter()
                .map(From::from)
                .collect(),
            revoked_credentials: response
                .revoked_credentials
                .into_iter()
                .map(From::from)
                .collect(),
            batched_token_keys: response
                .batched_token_keys
                .into_iter()
                .map(|k| BatchedTokenKey {
                    token_key_id: k.token_key_id.into(),
                    public_key: k.public_key,
                    operation_type: k.operation_type,
                    is_current: k.is_current,
                })
                .collect(),
        }))
    }

    async fn stage_user_profile(
        &self,
        request: Request<SignedRequest<StageUserProfileRequest>>,
    ) -> Result<Response<StageUserProfileResponse>, Status> {
        let request = request.into_inner();
        let (user_id, payload) = self
            .verify_user_auth::<_, StageUserProfilePayload, _>(RpcMethod::StageUserProfile, request)
            .await?;
        self.verify_client_version(payload.client_metadata.as_ref())?;
        let params = StageUserProfileParamsTbs {
            user_id,
            user_profile: payload
                .encrypted_user_profile
                .ok_or_missing_field("encrypted_user_profile")?
                .try_into()?,
        };
        self.inner.as_stage_user_profile(params).await?;
        Ok(Response::new(StageUserProfileResponse {}))
    }

    async fn merge_user_profile(
        &self,
        request: Request<SignedRequest<MergeUserProfileRequest>>,
    ) -> Result<Response<MergeUserProfileResponse>, Status> {
        let request = request.into_inner();
        let (user_id, payload) = self
            .verify_user_auth::<_, MergeUserProfilePayload, _>(RpcMethod::MergeUserProfile, request)
            .await?;
        self.verify_client_version(payload.client_metadata.as_ref())?;
        let params = MergeUserProfileParamsTbs { user_id };
        self.inner.as_merge_user_profile(params).await?;
        Ok(Response::new(MergeUserProfileResponse {}))
    }

    async fn get_user_profile(
        &self,
        request: Request<GetUserProfileRequest>,
    ) -> Result<Response<GetUserProfileResponse>, Status> {
        let request = request.into_inner();
        self.verify_client_version(request.client_metadata.as_ref())?;
        let user_id = request.user_id.ok_or_missing_field("user_id")?.try_into()?;
        let key_index = UserProfileKeyIndex::from_bytes(request.key_index.try_into().map_err(
            |bytes: Vec<u8>| {
                Status::invalid_argument(format!("invalid key index length: {}", bytes.len()))
            },
        )?);
        let params = GetUserProfileParams { user_id, key_index };
        let response = self.inner.as_get_user_profile(params).await?;
        Ok(Response::new(GetUserProfileResponse {
            encrypted_user_profile: Some(response.encrypted_user_profile.into()),
        }))
    }

    async fn issue_tokens(
        &self,
        request: Request<SignedRequest<IssueTokensRequest>>,
    ) -> Result<Response<IssueTokensResponse>, Status> {
        let request = request.into_inner();
        let (user_id, payload) = self
            .verify_user_auth::<_, IssueTokensPayload, _>(RpcMethod::IssueTokens, request)
            .await?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let operation_type = payload
            .operation_type
            .try_into()
            .map_err(|_| Status::invalid_argument("invalid operation type"))?;

        let token_request: AmortizedBatchTokenRequest<Ristretto255> =
            AmortizedBatchTokenRequest::tls_deserialize_exact(payload.token_request.as_slice())
                .map_err(|_| Status::invalid_argument("invalid token request"))?;

        let token_response = self
            .inner
            .as_issue_tokens(&user_id, operation_type, token_request, Utc::now())
            .await?
            .tls_serialize_detached()
            .map_err(|_| Status::internal("failed to serialize token response"))?;

        Ok(Response::new(IssueTokensResponse { token_response }))
    }

    async fn issue_token_batch(
        &self,
        request: Request<SignedRequest<IssueTokenBatchRequest>>,
    ) -> Result<Response<IssueTokenBatchResponse>, Status> {
        let request = request.into_inner();
        let (user_id, payload) = self
            .verify_user_auth::<_, IssueTokenBatchPayload, _>(RpcMethod::IssueTokenBatch, request)
            .await?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let operation_type = payload
            .operation_type
            .try_into()
            .map_err(|_| Status::invalid_argument("invalid operation type"))?;

        let outcome = match self
            .inner
            .as_issue_token_batch(
                &user_id,
                operation_type,
                payload.allowance_epoch,
                &payload.token_request,
                Utc::now(),
            )
            .await?
        {
            TokenBatchIssuance::Issued(token_response) => {
                let token_response = token_response
                    .tls_serialize_detached()
                    .map_err(|_| Status::internal("failed to serialize token response"))?;
                issue_token_batch_response::Outcome::TokenResponse(token_response)
            }
            TokenBatchIssuance::Conflict => {
                issue_token_batch_response::Outcome::IssuanceConflict(IssuanceConflict {})
            }
            TokenBatchIssuance::InvalidEpoch { current_epoch } => {
                issue_token_batch_response::Outcome::InvalidAllowanceEpoch(InvalidAllowanceEpoch {
                    current_epoch,
                })
            }
        };

        Ok(Response::new(IssueTokenBatchResponse {
            outcome: Some(outcome),
        }))
    }

    async fn report_spam(
        &self,
        request: Request<SignedRequest<ReportSpamRequest>>,
    ) -> Result<Response<ReportSpamResponse>, Status> {
        let request = request.into_inner();
        let (_user_id, payload) = self
            .verify_user_auth::<_, ReportSpamPayload, _>(RpcMethod::ReportSpam, request)
            .await?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        // TODO: forward to the spam reporting service

        Ok(Response::new(ReportSpamResponse {}))
    }

    async fn check_username_exists(
        &self,
        request: Request<CheckUsernameExistsRequest>,
    ) -> Result<Response<CheckUsernameExistsResponse>, Status> {
        let request = request.into_inner();
        self.verify_client_version(request.client_metadata.as_ref())?;
        let hash = request.hash.ok_or_missing_field("hash")?.try_into()?;

        let exists = self.inner.as_check_username_exists(&hash).await?;

        Ok(Response::new(CheckUsernameExistsResponse { exists }))
    }

    async fn create_username(
        &self,
        request: Request<SignedRequest<CreateUsernameRequest>>,
    ) -> Result<Response<CreateUsernameResponse>, Status> {
        let request = request.into_inner();

        let verifying_key = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?
            .verifying_key
            .clone()
            .ok_or_missing_field("verifying_key")?
            .into();
        let payload = self.verify_request::<_, CreateUsernamePayload>(request, &verifying_key)?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let hash = payload.hash.ok_or_missing_field("hash")?.try_into()?;
        let token = username_token(payload.token)?;

        self.inner
            .as_create_username(verifying_key, payload.plaintext, hash, token)
            .await?;

        Ok(Response::new(CreateUsernameResponse {}))
    }

    async fn delete_username(
        &self,
        request: Request<SignedRequest<DeleteUsernameRequest>>,
    ) -> Result<Response<DeleteUsernameResponse>, Status> {
        let request = request.into_inner();

        let (hash, payload) = self
            .verify_username_auth::<_, DeleteUsernamePayload, _>(RpcMethod::DeleteUsername, request)
            .await?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let token_request = payload
            .token_request
            .map(|bytes| {
                AmortizedBatchTokenRequest::<Ristretto255>::tls_deserialize_exact(bytes.as_slice())
            })
            .transpose()
            .map_err(|_| Status::invalid_argument("invalid token request"))?;

        let token_response = self.inner.as_delete_username(hash, token_request).await?;

        let token_response_bytes = token_response
            .map(|resp| resp.tls_serialize_detached())
            .transpose()
            .map_err(|_| Status::internal("failed to serialize token response"))?;

        Ok(Response::new(DeleteUsernameResponse {
            token_response: token_response_bytes,
        }))
    }

    async fn refresh_username(
        &self,
        request: Request<SignedRequest<RefreshUsernameRequest>>,
    ) -> Result<Response<RefreshUsernameResponse>, Status> {
        let request = request.into_inner();

        let (hash, payload) = self
            .verify_username_auth::<_, RefreshUsernamePayload, _>(
                RpcMethod::RefreshUsername,
                request,
            )
            .await?;
        self.verify_client_version(payload.client_metadata.as_ref())?;
        let token = username_token(payload.token)?;

        let response = match self.inner.as_refresh_username(hash, token).await? {
            UsernameRefresh::Refreshed { expires_at } => RefreshUsernameResponse {
                skipped: false,
                expires_at: Some(expires_at.into()),
            },
            UsernameRefresh::Skipped { expires_at } => RefreshUsernameResponse {
                skipped: true,
                expires_at: Some(expires_at.into()),
            },
        };
        Ok(Response::new(response))
    }

    type ConnectUsernameStream = BoxStream<'static, Result<ConnectUsernameResponse, Status>>;

    async fn connect_username(
        &self,
        request: Request<Streaming<ConnectUsernameRequest>>,
    ) -> Result<Response<Self::ConnectUsernameStream>, Status> {
        let incoming = request.into_inner();
        let (outgoing_tx, outgoing_rx) = mpsc::channel(1);

        // protocol
        self.tasks.spawn(
            self.inner
                .clone()
                .connect_username_protocol(incoming, outgoing_tx),
        );

        let outgoing = tokio_stream::wrappers::ReceiverStream::new(outgoing_rx);
        Ok(Response::new(Box::pin(outgoing)))
    }

    type ListenUsernameStream = BoxStream<'static, Result<ListenUsernameResponse, Status>>;

    async fn listen_username(
        &self,
        request: Request<Streaming<SignedNestedRequest<ListenUsernameRequest, 1, 1>>>,
    ) -> Result<Response<Self::ListenUsernameStream>, Status> {
        let mut requests = request.into_inner();

        let (request, payload_bytes) = requests
            .next()
            .await
            .ok_or(ListenHandleProtocolViolation::MissingInitRequest)??
            .into_parts();
        let Some(listen_username_request::Request::Init(init_request)) = request.request else {
            return Err(ListenHandleProtocolViolation::MissingInitRequest.into());
        };

        let signed_request: SignedRequest<InitListenUsernameRequest> =
            SignedRequest::new(init_request, payload_bytes.ok_or_missing_field("payload")?);
        let client_metadata = signed_request
            .inner()
            .payload
            .as_ref()
            .and_then(|payload| payload.client_metadata.as_ref());
        self.verify_client_version(client_metadata)?;
        let (hash, _payload) = self
            .verify_username_auth::<_, InitListenUsernamePayload, _>(
                RpcMethod::ListenUsername,
                signed_request,
            )
            .await?;

        let messages = self.inner.username_queues.listen(hash).await?;
        let messages = messages.map(|message| ListenUsernameResponse { message });

        let handler = UsernameSessionHandler {
            queues: self.inner.username_queues.clone(),
        };
        let requests = requests.map(|request| request.map(SignedNestedRequest::into_inner));
        let responses = spawn_listen_session(
            requests,
            messages,
            self.inner.stop.clone(),
            handler,
            "username",
        );
        Ok(Response::new(responses))
    }
}

struct UsernameSessionHandler {
    queues: UsernameQueues,
}

impl ListenRequestHandler<ListenUsernameRequest, ListenUsernameResponse>
    for UsernameSessionHandler
{
    async fn handle(&mut self, request: ListenUsernameRequest) -> Result<(), Status> {
        match request.request {
            Some(listen_username_request::Request::KeepAlive(_)) => {}
            Some(listen_username_request::Request::Init(_)) => {
                return Err(ListenHandleProtocolViolation::UnexpectedInitRequest.into());
            }
            Some(listen_username_request::Request::Ack(ack_request)) => {
                let Some(message_id) = ack_request.message_id else {
                    return Err(ListenHandleProtocolViolation::MissingMessageId.into());
                };
                self.queues.ack(message_id.into()).await?;
            }
            None => {}
        }
        Ok(())
    }
}

/// The `AddUsername` token a username request pays with.
fn username_token(token: Option<Vec<u8>>) -> Result<AmortizedToken<Ristretto255>, Status> {
    let token = token.ok_or_else(|| Status::unauthenticated("missing token"))?;
    AmortizedToken::<Ristretto255>::tls_deserialize_exact(token.as_slice())
        .map_err(|_| Status::invalid_argument("invalid token"))
}

/// Publishes why the registration gate closed for this request. Whether the
/// decision is enforced is up to the caller.
fn report_gate_reason(decision: GateDecision) {
    if let GateDecision::ChallengeRequired(reason) = decision {
        counter!("air_registration_challenge_required_total", "reason" => reason.as_str())
            .increment(1);
    }
}

#[derive(Debug, thiserror::Error, Display)]
enum ListenHandleProtocolViolation {
    /// Missing initial request
    MissingInitRequest,
    /// Unexpected init request
    UnexpectedInitRequest,
    /// Missing message id in ack request
    MissingMessageId,
}

impl From<ListenHandleProtocolViolation> for Status {
    fn from(error: ListenHandleProtocolViolation) -> Self {
        Status::failed_precondition(error.to_string())
    }
}

trait WithUserId {
    fn user_id_proto(&self) -> Option<UserId>;

    fn user_id(&self) -> Result<identifiers::UserId, Status> {
        Ok(self
            .user_id_proto()
            .ok_or_missing_field("user_id")?
            .try_into()?)
    }
}

impl WithUserId for DeleteUserRequest {
    fn user_id_proto(&self) -> Option<UserId> {
        self.payload.as_ref()?.user_id.clone()
    }
}

impl WithUserId for StageUserProfileRequest {
    fn user_id_proto(&self) -> Option<UserId> {
        self.payload.as_ref()?.user_id.clone()
    }
}

impl WithUserId for MergeUserProfileRequest {
    fn user_id_proto(&self) -> Option<UserId> {
        self.payload.as_ref()?.user_id.clone()
    }
}

impl WithUserId for IssueTokensRequest {
    fn user_id_proto(&self) -> Option<UserId> {
        self.payload.as_ref()?.user_id.clone()
    }
}

impl WithUserId for IssueTokenBatchRequest {
    fn user_id_proto(&self) -> Option<UserId> {
        self.payload.as_ref()?.user_id.clone()
    }
}

impl WithUserId for ReportSpamRequest {
    fn user_id_proto(&self) -> Option<UserId> {
        self.payload.as_ref()?.reporter_id.clone()
    }
}

trait WithUsernameHash {
    fn username_hash_proto(&self) -> Option<UsernameHash>;

    fn username_hash(&self) -> Result<identifiers::UsernameHash, Status> {
        Ok(self
            .username_hash_proto()
            .ok_or_missing_field("username_hash")?
            .try_into()?)
    }
}

impl WithUsernameHash for CreateUsernameRequest {
    fn username_hash_proto(&self) -> Option<UsernameHash> {
        self.payload.as_ref()?.hash.clone()
    }
}

impl WithUsernameHash for DeleteUsernameRequest {
    fn username_hash_proto(&self) -> Option<UsernameHash> {
        self.payload.as_ref()?.hash.clone()
    }
}

impl WithUsernameHash for RefreshUsernameRequest {
    fn username_hash_proto(&self) -> Option<UsernameHash> {
        self.payload.as_ref()?.hash.clone()
    }
}

impl WithUsernameHash for InitListenUsernameRequest {
    fn username_hash_proto(&self) -> Option<UsernameHash> {
        self.payload.as_ref()?.hash.clone()
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use airprotos::{
        auth_service::v1::{
            GetInvitationCodesRequest, OperationType,
            auth_service_server::AuthService as AuthServiceRpc,
        },
        common::v1::{Signature, StatusDetails, StatusDetailsCode},
    };
    use chrono::Utc;
    use privacypass::{
        amortized_tokens::AmortizedBatchTokenRequest,
        auth::authenticate::TokenChallenge,
        common::private::{PrivateCipherSuite, PublicKey, deserialize_public_key},
        private_tokens::Ristretto255,
    };
    use prost::bytes::Bytes;
    use semver::Version;
    use sqlx::PgPool;
    use tls_codec::Serialize;
    use tokio_util::{sync::CancellationToken, task::TaskTracker};
    use tonic::{Code, Request};

    use crate::{
        air_service::BackendService,
        auth_service::{
            AuthService, client_record::persistence::tests::store_random_client_record,
            privacy_pass::load_batched_token_keys,
            user_record::persistence::tests::store_random_user_record,
        },
        settings::VersionExpiration,
        settings::{RegistrationPolicy, RegistrationSettings},
        version::VersionPolicy,
    };

    use super::*;

    /// Creates an AuthService (which bootstraps the VOPRF keys) and returns the
    /// public key used for `GetInviteCode` tokens.
    async fn setup(pool: &PgPool) -> anyhow::Result<(AuthService, PublicKey<Ristretto255>)> {
        let service = AuthService::initialize(
            pool.clone(),
            "example.com".parse()?,
            Default::default(),
            0,
            CancellationToken::new(),
        )
        .await?;

        let public_key = load_batched_token_keys(pool)
            .await?
            .into_iter()
            .find(|record| record.operation_type == OperationType::GetInviteCode)
            .map(|record| deserialize_public_key::<Ristretto255>(&record.public_key))
            .expect("no GetInviteCode key")?;

        Ok((service, public_key))
    }

    fn build_challenge() -> TokenChallenge {
        TokenChallenge::new(
            Ristretto255::token_type(),
            "example.com",
            None,
            &["example.com".to_string()],
        )
    }

    /// Issues a single `GetInviteCode` token for a fresh user and returns its
    /// wire encoding. The allowance is one token per user per day, so every
    /// token needs its own user.
    async fn mint_token(
        service: &AuthService,
        public_key: PublicKey<Ristretto255>,
        pool: &PgPool,
    ) -> anyhow::Result<Vec<u8>> {
        let user_record = store_random_user_record(pool).await?;
        store_random_client_record(pool, user_record.user_id().clone()).await?;

        let challenge = build_challenge();
        let (token_request, token_state) =
            AmortizedBatchTokenRequest::<Ristretto255>::new(public_key, &challenge, 1)?;

        let token_response = service
            .as_issue_tokens(
                user_record.user_id(),
                OperationType::GetInviteCode,
                token_request,
                Utc::now(),
            )
            .await?;

        let token = token_response
            .issue_tokens(&token_state)?
            .into_iter()
            .next()
            .expect("no token issued");

        Ok(token.tls_serialize_detached()?)
    }

    async fn get_invitation_codes(
        grpc_as: &GrpcAs,
        tokens: Vec<Vec<u8>>,
    ) -> Result<Vec<String>, tonic::Status> {
        let response = grpc_as
            .get_invitation_codes(Request::new(GetInvitationCodesRequest { tokens }))
            .await?;
        Ok(response
            .into_inner()
            .invitation_codes
            .into_iter()
            .map(|code| code.code)
            .collect())
    }

    #[sqlx::test]
    async fn get_invitation_codes_success(pool: PgPool) -> anyhow::Result<()> {
        let (service, public_key) = setup(&pool).await?;
        let token = mint_token(&service, public_key, &pool).await?;
        let grpc_as = GrpcAs::new(service, TaskTracker::new());

        let codes = get_invitation_codes(&grpc_as, vec![token]).await?;
        assert_eq!(codes.len(), 1);

        Ok(())
    }

    /// A token signed with a key that was rotated out is rejected with a status
    /// detail telling the client to fetch new keys.
    #[sqlx::test]
    async fn get_invitation_codes_stale_key_errors(pool: PgPool) -> anyhow::Result<()> {
        let (service, public_key) = setup(&pool).await?;
        let token = mint_token(&service, public_key, &pool).await?;

        sqlx::query("DELETE FROM as_batched_key WHERE operation_type = $1")
            .bind(OperationType::GetInviteCode as i16)
            .execute(&pool)
            .await?;

        let grpc_as = GrpcAs::new(service, TaskTracker::new());
        let status = get_invitation_codes(&grpc_as, vec![token])
            .await
            .expect_err("stale key should be rejected");

        assert_eq!(status.code(), Code::Unauthenticated);
        let details = StatusDetails::from_status(&status).expect("no status details");
        assert_eq!(details.code(), StatusDetailsCode::UnknownTokenKeyId);

        Ok(())
    }

    #[sqlx::test]
    async fn get_invitation_codes_double_spend_errors(pool: PgPool) -> anyhow::Result<()> {
        let (service, public_key) = setup(&pool).await?;
        let token = mint_token(&service, public_key, &pool).await?;
        let grpc_as = GrpcAs::new(service, TaskTracker::new());

        let codes = get_invitation_codes(&grpc_as, vec![token.clone()]).await?;
        assert_eq!(codes.len(), 1);

        let status = get_invitation_codes(&grpc_as, vec![token])
            .await
            .expect_err("double spend should be rejected");

        assert_eq!(status.code(), Code::Unauthenticated);
        assert_ne!(
            StatusDetails::from_status(&status).map(|details| details.code()),
            Some(StatusDetailsCode::UnknownTokenKeyId)
        );

        Ok(())
    }

    /// One spent token among valid ones does not fail the whole request.
    #[sqlx::test]
    async fn get_invitation_codes_partial_success(pool: PgPool) -> anyhow::Result<()> {
        let (service, public_key) = setup(&pool).await?;
        let valid_token = mint_token(&service, public_key, &pool).await?;
        let spent_token = mint_token(&service, public_key, &pool).await?;
        let grpc_as = GrpcAs::new(service, TaskTracker::new());

        let codes = get_invitation_codes(&grpc_as, vec![spent_token.clone()]).await?;
        assert_eq!(codes.len(), 1);

        let codes = get_invitation_codes(&grpc_as, vec![valid_token, spent_token]).await?;
        assert_eq!(codes.len(), 1);

        Ok(())
    }

    #[sqlx::test]
    async fn get_invitation_codes_no_tokens_ok(pool: PgPool) -> anyhow::Result<()> {
        let (service, _public_key) = setup(&pool).await?;
        let grpc_as = GrpcAs::new(service, TaskTracker::new());

        let codes = get_invitation_codes(&grpc_as, Vec::new()).await?;
        assert!(codes.is_empty());

        Ok(())
    }

    async fn registration_info(
        pool: &PgPool,
        policy: RegistrationPolicy,
        client_ip: Option<ClientIp>,
    ) -> anyhow::Result<GetRegistrationInfoResponse> {
        let (mut service, _public_key) = setup(pool).await?;
        service.set_registration_settings(RegistrationSettings {
            policy,
            ..Default::default()
        });
        let grpc_as = GrpcAs::new(service, TaskTracker::new());

        let mut request = Request::new(GetRegistrationInfoRequest {
            client_metadata: Some(ClientMetadata::default()),
        });
        if let Some(client_ip) = client_ip {
            request.extensions_mut().insert(client_ip);
        }

        let response = grpc_as.get_registration_info(request).await?;
        Ok(response.into_inner())
    }

    fn some_client_ip() -> Option<ClientIp> {
        Some(ClientIp::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 1))))
    }

    #[sqlx::test]
    async fn registration_info_reports_an_open_gate(pool: PgPool) -> anyhow::Result<()> {
        let info = registration_info(&pool, RegistrationPolicy::Open, some_client_ip()).await?;

        assert!(!info.challenge_required);
        assert_eq!(
            info.accepted_challenges,
            vec![i32::from(ChallengeType::InvitationCode)]
        );

        Ok(())
    }

    #[sqlx::test]
    async fn registration_info_reports_a_closed_gate(pool: PgPool) -> anyhow::Result<()> {
        let info = registration_info(&pool, RegistrationPolicy::Required, some_client_ip()).await?;

        assert!(info.challenge_required);

        Ok(())
    }

    /// Nothing has registered yet, so the adaptive gate is still open.
    #[sqlx::test]
    async fn registration_info_reports_an_untripped_adaptive_gate(
        pool: PgPool,
    ) -> anyhow::Result<()> {
        let info = registration_info(&pool, RegistrationPolicy::Adaptive, some_client_ip()).await?;

        assert!(!info.challenge_required);

        Ok(())
    }

    /// Without an address the per-address threshold cannot apply, so the
    /// adaptive gate reports closed.
    #[sqlx::test]
    async fn registration_info_without_an_address_reports_closed(
        pool: PgPool,
    ) -> anyhow::Result<()> {
        let info = registration_info(&pool, RegistrationPolicy::Adaptive, None).await?;

        assert!(info.challenge_required);

        Ok(())
    }

    #[sqlx::test]
    async fn registration_info_without_client_metadata_is_rejected(
        pool: PgPool,
    ) -> anyhow::Result<()> {
        let (service, _public_key) = setup(&pool).await?;
        let grpc_as = GrpcAs::new(service, TaskTracker::new());

        let status = grpc_as
            .get_registration_info(Request::new(GetRegistrationInfoRequest::default()))
            .await
            .expect_err("missing client metadata should be rejected");

        assert_eq!(status.code(), Code::InvalidArgument);

        Ok(())
    }

    #[sqlx::test]
    async fn publish_connection_packages_rejects_oversized_requests_first(
        pool: PgPool,
    ) -> anyhow::Result<()> {
        let (service, _) = setup(&pool).await?;
        let grpc_as = GrpcAs::new(service, TaskTracker::new());
        let garbage = |count: usize, size: usize| -> Vec<SignedConnectionPackage> {
            (0..count)
                .map(|_| SignedConnectionPackage {
                    payload: vec![0; size],
                    signature: None,
                })
                .collect()
        };
        let request = |packages| {
            Request::new(SignedRequest::new(
                PublishConnectionPackagesRequest {
                    payload: Some(PublishConnectionPackagesPayload {
                        client_metadata: None,
                        hash: Some(UsernameHash { bytes: vec![1; 32] }),
                        signed_connection_packages: packages,
                    }),
                    signature: None,
                },
                Bytes::new(),
            ))
        };

        let status = grpc_as
            .publish_connection_packages(request(garbage(
                MAX_CONNECTION_PACKAGES_PER_REQUEST + 1,
                8,
            )))
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument);
        assert_eq!(status.message(), "too many connection packages");

        let status = grpc_as
            .publish_connection_packages(request(garbage(1, MAX_CONNECTION_PACKAGE_BYTES + 1)))
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument);
        assert_eq!(status.message(), "connection package too large");

        let signed = |signature_len: usize| SignedConnectionPackage {
            payload: vec![0; MAX_CONNECTION_PACKAGE_BYTES - 64],
            signature: Some(Signature {
                value: vec![0; signature_len],
            }),
        };
        let status = grpc_as
            .publish_connection_packages(request(vec![signed(65)]))
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument);
        assert_eq!(status.message(), "connection package too large");

        let status = grpc_as
            .publish_connection_packages(request(vec![signed(64)]))
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::NotFound);

        Ok(())
    }

    #[sqlx::test]
    async fn publish_connection_packages_checks_the_client_version_before_the_limits(
        pool: PgPool,
    ) -> anyhow::Result<()> {
        let version_policy = VersionPolicy::new(vec![VersionExpiration {
            older_than: Version::new(1, 0, 0),
            expires_on: Utc::now() - chrono::Duration::days(1),
        }]);
        let service = AuthService::initialize(
            pool.clone(),
            "example.com".parse()?,
            version_policy,
            0,
            CancellationToken::new(),
        )
        .await?;
        let grpc_as = GrpcAs::new(service, TaskTracker::new());
        let request = Request::new(SignedRequest::new(
            PublishConnectionPackagesRequest {
                payload: Some(PublishConnectionPackagesPayload {
                    client_metadata: None,
                    hash: Some(UsernameHash { bytes: vec![1; 32] }),
                    signed_connection_packages: vec![
                        SignedConnectionPackage {
                            payload: vec![0; 8],
                            signature: None,
                        };
                        MAX_CONNECTION_PACKAGES_PER_REQUEST + 1
                    ],
                }),
                signature: None,
            },
            Bytes::new(),
        ));

        let status = grpc_as
            .publish_connection_packages(request)
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::FailedPrecondition, "{status:?}");

        Ok(())
    }
}
