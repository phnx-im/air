// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::sync::{Arc, OnceLock};

use aircoreclient::{Asset, ChatId, ChatType, clients::CoreUser};
use flutter_rust_bridge::frb;
use tracing::instrument;

use crate::api::types::UiUserId;

use super::{bytes_port::BytesPort, share_cubit::ShareCubitBase, user_cubit::UserCubitBase};

/// Picture whose bytes are loaded on demand by [`PicturesRepository`].
///
/// Two pictures show the same image if their hashes are equal.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PictureRef {
    /// Opaque hash of the image bytes as hex string
    pub hash: String,
    /// Where the bytes are loaded from
    pub source: PictureSource,
}

/// Owner of a picture.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PictureSource {
    /// Profile picture of a user
    User(UiUserId),
    /// Picture of a group chat
    Chat(ChatId),
}

impl PictureRef {
    pub(crate) fn new(source: PictureSource, bytes: &[u8]) -> Self {
        Self {
            hash: Self::compute_hash(bytes),
            source,
        }
    }

    /// Computes opaque hashsum of the data and returns it as a hex string.
    fn compute_hash(bytes: &[u8]) -> String {
        let hash = blake3::hash(bytes);
        hash.to_hex().to_string()
    }
}

/// Loads the bytes of profile and chat pictures.
#[frb(opaque)]
pub struct PicturesRepository {
    /// Unset until the share cubit has loaded its user
    core_user: Arc<OnceLock<CoreUser>>,
}

impl PicturesRepository {
    #[frb(sync)]
    pub fn new(user_cubit: &UserCubitBase) -> Self {
        Self {
            core_user: Arc::new(OnceLock::from(user_cubit.core_user().clone())),
        }
    }

    /// Loads with the user of the share UI, once it is loaded.
    #[frb(sync)]
    pub fn for_share(share_cubit: &ShareCubitBase) -> Self {
        Self {
            core_user: share_cubit.core_user().clone(),
        }
    }

    /// Sends the current bytes of `picture`'s source to `sink`.
    ///
    /// The bytes may belong to a newer picture than `picture.hash`. Returns whether it sent them,
    /// `false` if the source has no picture or the user is not loaded.
    #[instrument(level = "debug", skip(self, sink))]
    pub async fn load(&self, picture: PictureRef, sink: BytesPort) -> bool {
        let Some(core_user) = self.core_user.get() else {
            return false;
        };
        let bytes = match picture.source {
            PictureSource::User(user_id) => core_user
                .user_profile(&user_id.into())
                .await
                .profile_picture
                .map(|Asset::Value(bytes)| bytes),
            PictureSource::Chat(chat_id) => {
                core_user
                    .chat(&chat_id)
                    .await
                    .and_then(|chat| match chat.chat_type {
                        ChatType::Group(attributes) => attributes.picture,
                        _ => None,
                    })
            }
        };
        sink.send_vec_opt(bytes)
    }
}
