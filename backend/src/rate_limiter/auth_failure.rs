// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Marks statuses of requests that failed to authenticate as an identity.

use std::sync::Arc;

use tonic::{Code, Status};

/// The source of a status whose request failed to authenticate.
///
/// The server charges these per client address. It is only a marker on the
/// status, so it never reaches the client.
#[derive(Debug, thiserror::Error)]
#[error("authentication failed")]
pub struct AuthFailure;

/// Marks `status` as a failed authentication, unless the server failed.
///
/// For an unknown identity or a signature that does not verify.
pub fn auth_failure(mut status: Status) -> Status {
    if !matches!(
        status.code(),
        Code::Internal | Code::Unavailable | Code::Unknown
    ) {
        status.set_source(Arc::new(AuthFailure));
    }
    status
}

/// Whether `status` was marked with [`auth_failure`].
pub fn is_auth_failure(status: &Status) -> bool {
    std::error::Error::source(status).is_some_and(|source| source.is::<AuthFailure>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_client_errors_only() {
        assert!(is_auth_failure(&auth_failure(Status::not_found(
            "unknown client"
        ))));
        assert!(is_auth_failure(&auth_failure(Status::unauthenticated(
            "invalid signature"
        ))));
        assert!(!is_auth_failure(&auth_failure(Status::internal(
            "database error"
        ))));
        assert!(!is_auth_failure(&Status::not_found("unknown client")));
    }
}
