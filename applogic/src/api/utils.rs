// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Misc. functions

use aircoreclient::clients::CoreUser;
use flutter_rust_bridge::frb;
use tracing::error;
use uuid::Uuid;

use crate::{
    api::user::User,
    outgoing_store::{OutgoingStore, ProcessKind},
};

/// Version of the app: `{major}.{minor}.{patch}[-dev]+[{build_number}.]{commit_hash}`.
///
/// `dev` marks a local build from a dirty tree. The build number is omitted when
/// unset (local builds).
#[frb(sync)]
pub fn app_version() -> String {
    CoreUser::version().to_string()
}

/// Delete all databases of this client.
pub async fn delete_databases(db_path: String) -> anyhow::Result<()> {
    remove_outgoing_files(OutgoingStore::root(&db_path)).await;
    aircoreclient::delete_databases(&db_path).await
}

/// Delete the database of the specified client.
pub async fn delete_client_database(
    user: &User,
    db_path: String,
    client_record_id: Uuid,
) -> anyhow::Result<()> {
    user.user.close_local_database().await;
    remove_outgoing_files(OutgoingStore::new(
        &db_path,
        client_record_id,
        ProcessKind::App,
    ))
    .await;
    aircoreclient::delete_client_database(&db_path, client_record_id).await
}

/// Delete the database of a client that is not loaded.
///
/// Unlike `delete_client_database`, this does not close an open database and
/// the caller must make sure no user is loaded.
pub async fn delete_unloaded_client_database(
    db_path: String,
    client_record_id: Uuid,
) -> anyhow::Result<()> {
    remove_outgoing_files(OutgoingStore::new(
        &db_path,
        client_record_id,
        ProcessKind::App,
    ))
    .await;
    aircoreclient::delete_client_database(&db_path, client_record_id).await
}

async fn remove_outgoing_files(store: OutgoingStore) {
    if let Err(error) = store.remove().await {
        error!(%error, "Failed to remove outgoing files");
    }
}

/// Returns whether the file at the given path is a recognized image format.
/// Uses the same detection as `load_attachment_image()`.
pub fn is_image_file(path: String) -> bool {
    image::ImageReader::open(&path)
        .ok()
        .and_then(|r| r.with_guessed_format().ok())
        .and_then(|r| r.format())
        .is_some()
}

/// Reads file paths from the system clipboard. Only supported on desktop
/// platforms (Linux, Windows, macOS).
///
/// Returns `None` if the clipboard does not contain file paths, or when called
/// on unsupported platforms.
pub fn read_clipboard_file_paths() -> Option<Vec<String>> {
    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    {
        let mut clipboard = arboard::Clipboard::new().ok()?;
        let paths = clipboard.get().file_list().ok()?;
        if paths.is_empty() {
            return None;
        }
        Some(
            paths
                .into_iter()
                .filter_map(|p| p.to_str().map(String::from))
                .collect(),
        )
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        None
    }
}

/// Reads an image from the system clipboard and returns it as PNG bytes. Only
/// supported on desktop platforms (Linux, Windows, macOS).
///
/// Returns `None` if the clipboard does not contain image data, or when called
/// on unsupported platforms.
pub fn read_clipboard_image() -> Option<Vec<u8>> {
    // arboard is only supported on desktop platforms
    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    {
        use image::ImageEncoder;
        use image::codecs::png::PngEncoder;

        let mut clipboard = arboard::Clipboard::new().ok()?;
        let img_data = clipboard.get_image().ok()?;

        let width = img_data.width as u32;
        let height = img_data.height as u32;
        let rgba = image::RgbaImage::from_raw(width, height, img_data.bytes.into_owned())?;

        let mut buf = Vec::new();
        PngEncoder::new(&mut buf)
            .write_image(
                rgba.as_raw(),
                width,
                height,
                image::ExtendedColorType::Rgba8,
            )
            .ok()?;

        Some(buf)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        None
    }
}
