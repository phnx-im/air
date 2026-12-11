// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Store of the source files of outgoing attachments.
//!
//! An owned source is moved into the kind folder of the store when it is
//! staged. A sent message records the path of its source in its upload, and
//! processing deletes an owned source once its content is stored.
//! [`OutgoingStore::clean`] deletes what dead processes left behind.

use std::{
    collections::HashSet,
    ffi::{OsStr, OsString},
    fs, io,
    path::{Component, Path, PathBuf},
};

use aircoreclient::{AttachmentFile, clients::CoreUser};
use tokio::task::spawn_blocking;
use tracing::{debug, info, warn};
use uuid::Uuid;

const OUTGOING_DIR: &str = "outgoing";
const STAGED_DIR: &str = "staged";

/// Kind of the process that stages files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProcessKind {
    /// The Flutter app on every platform.
    App,
    /// The iOS share extension.
    Share,
}

impl ProcessKind {
    fn dir_name(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Share => "share",
        }
    }
}

/// Folder of the source files of outgoing attachments of a client.
///
/// Lives next to the databases, since until it is processed, a file is the
/// only source of an unsent message.
///
/// The path is:
///
/// ```text
/// <db_path>/outgoing/<client_record_id>/staged/<kind>/<uuid>.<ext>
/// ```
///
/// where kind is `app` or `share`.
#[derive(Debug, Clone)]
pub(crate) struct OutgoingStore {
    layout: Layout,
    core_user: CoreUser,
}

impl OutgoingStore {
    /// Store of the client of `core_user` under `db_path` for a process of
    /// `kind`.
    pub(crate) fn new(db_path: impl AsRef<Path>, core_user: CoreUser, kind: ProcessKind) -> Self {
        Self {
            layout: Layout::new(db_path, core_user.client_record_id(), kind),
            core_user,
        }
    }

    /// Fresh path in the store for a file the caller writes and then stages
    /// as owned.
    ///
    /// No file is created. An `extension` that is empty, longer than 16 chars
    /// or not ASCII alphanumeric is dropped, since it may come from another
    /// app.
    pub(crate) fn new_staged_path(&self, extension: &str) -> anyhow::Result<PathBuf> {
        self.layout.new_staged_path(extension)
    }

    /// Moves an owned file into the store.
    ///
    /// A file that is not owned or is already staged is returned as is.
    pub(crate) async fn take_ownership(
        &self,
        file: AttachmentFile,
    ) -> anyhow::Result<AttachmentFile> {
        let kind_dir = self.layout.kind_dir();
        Ok(spawn_blocking(move || take_ownership(&kind_dir, file)).await??)
    }

    /// Owned copy of `file` in the store, as a hard link if possible.
    ///
    /// Lets each chat of a share delete its own file.
    pub(crate) async fn link_staged(
        &self,
        file: &AttachmentFile,
    ) -> anyhow::Result<AttachmentFile> {
        let kind_dir = self.layout.kind_dir();
        let source = file.path().to_owned();
        Ok(spawn_blocking(move || link_staged(&kind_dir, &source)).await??)
    }

    /// Deletes the files of the own kind that no upload refers to.
    ///
    /// Must run before the process stages anything. Only one process of each
    /// kind uses a client, so every unreferenced file is left over from a dead
    /// process.
    pub(crate) async fn clean(&self) -> anyhow::Result<()> {
        let kind_dir = self.layout.kind_dir();
        let files = spawn_blocking(move || list_files(&kind_dir)).await??;
        if files.is_empty() {
            return Ok(());
        }
        let referenced = self.core_user.outgoing_source_paths().await?;
        let deleted = spawn_blocking(move || delete_unreferenced(files, &referenced)).await?;
        if deleted > 0 {
            info!(deleted, "Deleted outgoing files of dead processes");
        }
        Ok(())
    }

    /// Runs `operation` and deletes the staged files it released.
    ///
    /// A file is released when a source path that names it before the
    /// operation is gone after it. Only files under the client's `staged/`
    /// are deleted, of any kind, so a share deleted in the app does not wait
    /// for the next share.
    pub(crate) async fn release<T>(
        &self,
        operation: impl Future<Output = anyhow::Result<T>>,
    ) -> anyhow::Result<T> {
        let before = self
            .core_user
            .outgoing_source_paths()
            .await
            .inspect_err(|error| warn!(%error, "Failed to read outgoing files"))
            .unwrap_or_default();
        let output = operation.await?;
        if before.is_empty() {
            return Ok(output);
        }
        let after = match self.core_user.outgoing_source_paths().await {
            Ok(after) => after,
            Err(error) => {
                warn!(%error, "Failed to read outgoing files");
                return Ok(output);
            }
        };
        let staged_dir = self.layout.staged_dir();
        match spawn_blocking(move || delete_released(&staged_dir, before, &after)).await {
            Ok(deleted) if deleted > 0 => info!(deleted, "Deleted released outgoing files"),
            Ok(_) => {}
            Err(error) => warn!(%error, "Failed to delete released outgoing files"),
        }
        Ok(output)
    }

    /// Removes the store of the client under `db_path` with all its files.
    pub(crate) async fn remove(
        db_path: impl AsRef<Path>,
        client_record_id: Uuid,
    ) -> anyhow::Result<()> {
        remove_dir(client_dir(db_path, client_record_id)).await
    }

    /// Removes the stores of all clients under `db_path`.
    pub(crate) async fn remove_all(db_path: impl AsRef<Path>) -> anyhow::Result<()> {
        remove_dir(db_path.as_ref().join(OUTGOING_DIR)).await
    }
}

/// Paths of the store of a client for a process kind.
#[derive(Debug, Clone)]
struct Layout {
    dir: PathBuf,
    kind: ProcessKind,
}

impl Layout {
    fn new(db_path: impl AsRef<Path>, client_record_id: Uuid, kind: ProcessKind) -> Self {
        Self {
            dir: client_dir(db_path, client_record_id),
            kind,
        }
    }

    fn staged_dir(&self) -> PathBuf {
        self.dir.join(STAGED_DIR)
    }

    fn kind_dir(&self) -> PathBuf {
        self.staged_dir().join(self.kind.dir_name())
    }

    fn new_staged_path(&self, extension: &str) -> anyhow::Result<PathBuf> {
        let kind_dir = self.kind_dir();
        fs::create_dir_all(&kind_dir)?;
        let extension = extension.trim_start_matches('.');
        let is_valid = !extension.is_empty()
            && extension.len() <= 16
            && extension.chars().all(|c| c.is_ascii_alphanumeric());
        Ok(staged_path(
            &kind_dir,
            is_valid.then_some(OsStr::new(extension)),
        ))
    }
}

fn client_dir(db_path: impl AsRef<Path>, client_record_id: Uuid) -> PathBuf {
    db_path
        .as_ref()
        .join(OUTGOING_DIR)
        .join(client_record_id.to_string())
}

async fn remove_dir(dir: PathBuf) -> anyhow::Result<()> {
    info!(path = %dir.display(), "Removing outgoing files");
    match spawn_blocking(move || fs::remove_dir_all(dir)).await? {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn staged_path(kind_dir: &Path, extension: Option<&OsStr>) -> PathBuf {
    let mut name = OsString::from(Uuid::new_v4().to_string());
    if let Some(extension) = extension {
        name.push(".");
        name.push(extension);
    }
    kind_dir.join(name)
}

fn is_same_dir(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn take_ownership(kind_dir: &Path, file: AttachmentFile) -> io::Result<AttachmentFile> {
    if !file.is_owned() {
        return Ok(file);
    }
    fs::create_dir_all(kind_dir)?;
    let source = file.path();
    if source
        .parent()
        .is_some_and(|parent| is_same_dir(parent, kind_dir))
    {
        return Ok(file);
    }
    let target = staged_path(kind_dir, source.extension());
    if let Err(error) = fs::rename(source, &target) {
        debug!(%error, "Failed to move the file into the store, copying it");
        copy_into(source, &target)?;
        if let Err(error) = fs::remove_file(source) {
            warn!(%error, "Failed to delete the source of a copied file");
        }
    }
    // The source is gone, its drop must not delete anything
    file.keep();
    protect(&target);
    Ok(AttachmentFile::owned(target))
}

fn link_staged(kind_dir: &Path, source: &Path) -> io::Result<AttachmentFile> {
    fs::create_dir_all(kind_dir)?;
    let target = staged_path(kind_dir, source.extension());
    if let Err(error) = fs::hard_link(source, &target) {
        debug!(%error, "Failed to link the file into the store, copying it");
        copy_into(source, &target)?;
    }
    protect(&target);
    Ok(AttachmentFile::owned(target))
}

/// Keeps a file in the store readable while the device is locked, after
/// the first unlock.
///
/// A moved file keeps its protection class, and a picked file may have the
/// app's default `Complete` class, which would block resuming its upload
/// while the device is locked.
#[cfg(target_os = "ios")]
fn protect(path: &Path) {
    use std::os::fd::AsRawFd;

    // From `sys/fcntl.h`, not in the libc crate
    const F_SETPROTECTIONCLASS: libc::c_int = 64;
    // Complete until first user authentication
    const PROTECTION_CLASS_C: libc::c_int = 3;

    let result = fs::File::open(path).and_then(|file| {
        // SAFETY: the descriptor stays open for the call
        let ret =
            unsafe { libc::fcntl(file.as_raw_fd(), F_SETPROTECTIONCLASS, PROTECTION_CLASS_C) };
        match ret {
            -1 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        }
    });
    if let Err(error) = result {
        warn!(%error, "Failed to set the protection of an outgoing file");
    }
}

#[cfg(not(target_os = "ios"))]
fn protect(_path: &Path) {}

/// Copies `source` to `target` through a `.tmp` file, so that `target` is
/// either complete or missing.
fn copy_into(source: &Path, target: &Path) -> io::Result<()> {
    let tmp = target.with_extension("tmp");
    let result = fs::copy(source, &tmp).and_then(|_| fs::rename(&tmp, target));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Lists the regular files directly in `kind_dir`.
///
/// Symlinks and folders are skipped. A missing folder has no files.
fn list_files(kind_dir: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(kind_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            files.push(entry.path());
        }
    }
    Ok(files)
}

/// Deletes the `files` whose names are not referenced, and returns how many.
///
/// Files are matched by name, since names are unique and the store may be
/// reached through another path in a later process.
fn delete_unreferenced(files: Vec<PathBuf>, referenced: &[PathBuf]) -> usize {
    let referenced_names: HashSet<&OsStr> = referenced
        .iter()
        .filter_map(|path| path.file_name())
        .collect();
    let mut deleted = 0;
    for file in files {
        if file
            .file_name()
            .is_some_and(|name| referenced_names.contains(name))
        {
            continue;
        }
        match fs::remove_file(&file) {
            Ok(()) => deleted += 1,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => warn!(%error, "Failed to delete an outgoing file"),
        }
    }
    deleted
}

/// Deletes the paths of `before` that lie under `staged_dir` and whose names
/// are not in `after`, and returns how many.
fn delete_released(staged_dir: &Path, before: Vec<PathBuf>, after: &[PathBuf]) -> usize {
    let staged: Vec<PathBuf> = before
        .into_iter()
        .filter(|path| {
            path.strip_prefix(staged_dir).is_ok_and(|rest| {
                !rest.as_os_str().is_empty()
                    && rest
                        .components()
                        .all(|component| component != Component::ParentDir)
            })
        })
        .collect();
    delete_unreferenced(staged, after)
}

#[cfg(test)]
mod tests {
    use std::fs::{read, write};

    use tempfile::tempdir;

    use super::*;

    fn store(db_path: &Path, kind: ProcessKind) -> Layout {
        Layout::new(db_path, Uuid::nil(), kind)
    }

    #[test]
    fn owned_file_is_moved_into_the_store() -> anyhow::Result<()> {
        let outgoing = tempdir()?;
        let source_dir = tempdir()?;
        let source = source_dir.path().join("photo.jpg");
        write(&source, b"photo")?;

        let staged = take_ownership(outgoing.path(), AttachmentFile::owned(&source))?;
        assert!(!source.exists());
        assert!(staged.is_owned());
        assert_eq!(staged.path().parent(), Some(outgoing.path()));
        assert_eq!(staged.path().extension(), Some(OsStr::new("jpg")));
        assert_eq!(read(staged.path())?, b"photo");
        Ok(())
    }

    #[test]
    fn file_that_is_not_owned_stays_in_place() -> anyhow::Result<()> {
        let outgoing = tempdir()?;
        let source_dir = tempdir()?;
        let source = source_dir.path().join("photo.jpg");
        write(&source, b"photo")?;

        let file = take_ownership(outgoing.path(), AttachmentFile::new(&source))?;
        assert_eq!(file.path(), source);
        assert!(!file.is_owned());
        drop(file);
        assert!(source.exists());
        Ok(())
    }

    #[test]
    fn staged_file_stays_in_place() -> anyhow::Result<()> {
        let db_dir = tempdir()?;
        let store = store(db_dir.path(), ProcessKind::App);
        let path = store.new_staged_path("png")?;
        write(&path, b"pasted")?;

        let file = take_ownership(&store.kind_dir(), AttachmentFile::owned(&path))?;
        assert_eq!(file.path(), path);
        assert!(file.is_owned());
        drop(file);
        assert!(!path.exists());
        Ok(())
    }

    #[test]
    fn same_source_name_twice_yields_two_files() -> anyhow::Result<()> {
        let outgoing = tempdir()?;
        let source_dir = tempdir()?;
        let source = source_dir.path().join("document.pdf");

        write(&source, b"first")?;
        let first = take_ownership(outgoing.path(), AttachmentFile::owned(&source))?;
        write(&source, b"second")?;
        let second = take_ownership(outgoing.path(), AttachmentFile::owned(&source))?;

        assert_ne!(first.path(), second.path());
        assert_eq!(read(first.path())?, b"first");
        assert_eq!(read(second.path())?, b"second");

        let first_path = first.path().to_owned();
        drop(first);
        assert!(!first_path.exists());
        assert!(second.path().exists());
        Ok(())
    }

    #[test]
    fn each_link_is_its_own_file() -> anyhow::Result<()> {
        let outgoing = tempdir()?;
        let source_dir = tempdir()?;
        let source = source_dir.path().join("photo.jpg");
        write(&source, b"photo")?;
        let shared = take_ownership(outgoing.path(), AttachmentFile::owned(&source))?;

        let first = link_staged(outgoing.path(), shared.path())?;
        let second = link_staged(outgoing.path(), shared.path())?;
        assert_ne!(first.path(), second.path());
        assert_ne!(first.path(), shared.path());

        let shared_path = shared.path().to_owned();
        drop(shared);
        assert!(!shared_path.exists());
        let first_path = first.path().to_owned();
        drop(first);
        assert!(!first_path.exists());
        assert_eq!(read(second.path())?, b"photo");
        Ok(())
    }

    #[test]
    fn clean_deletes_only_unreferenced_files_of_the_own_kind() -> anyhow::Result<()> {
        let db_dir = tempdir()?;
        let own_kind = store(db_dir.path(), ProcessKind::App);
        let other_kind = store(db_dir.path(), ProcessKind::Share);

        let unreferenced = own_kind.new_staged_path("jpg")?;
        let leftover_tmp = own_kind.new_staged_path("tmp")?;
        let referenced_by_name = own_kind.new_staged_path("jpg")?;
        let other = other_kind.new_staged_path("jpg")?;
        for path in [&unreferenced, &leftover_tmp, &referenced_by_name, &other] {
            write(path, b"bytes")?;
        }

        let name = referenced_by_name.file_name().unwrap();
        let referenced = vec![Path::new("/elsewhere/outgoing").join(name)];
        let files = list_files(&own_kind.kind_dir())?;
        let deleted = delete_unreferenced(files, &referenced);

        assert_eq!(deleted, 2);
        assert!(!unreferenced.exists());
        assert!(!leftover_tmp.exists());
        assert!(referenced_by_name.exists());
        assert!(other.exists());
        Ok(())
    }

    #[test]
    fn missing_store_has_no_files() -> anyhow::Result<()> {
        let db_dir = tempdir()?;
        let store = store(db_dir.path(), ProcessKind::App);
        assert!(list_files(&store.kind_dir())?.is_empty());
        Ok(())
    }

    #[test]
    fn release_deletes_only_released_staged_files() -> anyhow::Result<()> {
        let db_dir = tempdir()?;
        let user_dir = tempdir()?;
        let app = store(db_dir.path(), ProcessKind::App);
        let share = store(db_dir.path(), ProcessKind::Share);
        let staged_dir = app.staged_dir();

        let released = app.new_staged_path("jpg")?;
        let released_share = share.new_staged_path("jpg")?;
        let kept = app.new_staged_path("jpg")?;
        let outside = user_dir.path().join("photo.jpg");
        let escaping = staged_dir.join("..").join("escaping.jpg");
        for path in [&released, &released_share, &kept, &outside, &escaping] {
            write(path, b"bytes")?;
        }

        let before = vec![
            released.clone(),
            released_share.clone(),
            kept.clone(),
            outside.clone(),
            escaping.clone(),
        ];
        let deleted = delete_released(&staged_dir, before, std::slice::from_ref(&kept));

        assert_eq!(deleted, 2);
        assert!(!released.exists());
        assert!(!released_share.exists());
        assert!(kept.exists());
        assert!(outside.exists());
        assert!(escaping.exists());
        Ok(())
    }

    #[test]
    fn staged_path_drops_an_invalid_extension() -> anyhow::Result<()> {
        let db_dir = tempdir()?;
        let store = store(db_dir.path(), ProcessKind::App);
        let kind_dir = store.kind_dir();
        for (extension, expected) in [
            ("png", Some("png")),
            (".jpeg", Some("jpeg")),
            ("", None),
            ("svg+xml", None),
            ("../../escape", None),
            ("a/b", None),
            ("x".repeat(17).as_str(), None),
        ] {
            let path = store.new_staged_path(extension)?;
            assert_eq!(path.parent(), Some(kind_dir.as_path()));
            assert_eq!(path.extension().and_then(OsStr::to_str), expected);
        }
        Ok(())
    }

    #[tokio::test]
    async fn removing_a_client_store_keeps_the_others() -> anyhow::Result<()> {
        let db_dir = tempdir()?;
        let client_record_id = Uuid::new_v4();
        let store = Layout::new(db_dir.path(), client_record_id, ProcessKind::App);
        let other = Layout::new(db_dir.path(), Uuid::new_v4(), ProcessKind::App);
        write(store.new_staged_path("jpg")?, b"photo")?;
        write(other.new_staged_path("jpg")?, b"photo")?;

        OutgoingStore::remove(db_dir.path(), client_record_id).await?;
        assert!(!store.dir.exists());
        assert!(other.dir.exists());
        // Removing a missing store is fine
        OutgoingStore::remove(db_dir.path(), client_record_id).await?;

        OutgoingStore::remove_all(db_dir.path()).await?;
        assert!(!db_dir.path().join(OUTGOING_DIR).exists());
        Ok(())
    }
}
