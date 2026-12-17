// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! WinSparkle appcasts of the Windows direct download.
//!
//! Each track has a folder `windows/<track>/` in the packages bucket. It
//! contains the installers, `releases.json` with one entry per listed
//! release, and the `appcast.xml` that WinSparkle reads.
//! The appcast is rendered from `releases.json`, which is the only state we
//! read back. Versioned installers are immutable once uploaded.
//!
//! Every release has one installer per arch. The appcast lists them as
//! enclosures of one item, and WinSparkle picks the one for the arch it was
//! built for.
//!
//! Release candidates wait in `windows/rc/`, which has no appcast. They are
//! built to check the stable appcast, and promotion copies one to stable
//! unchanged.
//!
//! Stable also has `Air-<arch>-Setup.exe`, a copy of the newest release's
//! installer for each arch. A download page can link these fixed names
//! without an update per release. Unlike the versioned installers they
//! change with each promotion, which is why they are cached only briefly.
//!
//! The installers are signed for the updater in CI before the upload, so
//! this task never sees a private key. CI writes each signature next to its
//! installer, as `<installer>.sig`.

use std::{collections::BTreeMap, fmt, fs, sync::LazyLock};

use anyhow::{Context, Result, bail, ensure};
use askama::Template;
use camino::{Utf8Path, Utf8PathBuf};
use chrono::Utc;
use clap::{Args, ValueEnum};
use regex::Regex;
use serde::{Deserialize, Serialize};
use xshell::{Shell, cmd};

use crate::{
    publish_linux_packages::{
        INDEX_CACHE_CONTROL, PACKAGES_CACHE_CONTROL, relax_aws_checksums, write_text,
    },
    util::workspace_root,
};

// Number of releases listed in each appcast. Installers of older releases
// are deleted.
const KEEP_RELEASES: usize = 5;

const RELEASES_FILE: &str = "releases.json";
const APPCAST_FILE: &str = "appcast.xml";

const PLATFORM_FOLDER: &str = "windows";
const CONTENT_TYPE: &str = "application/vnd.microsoft.portable-executable";
const MINIMUM_SYSTEM_VERSION: &str = "10.0";
// Updates run the Inno Setup installer without any dialog. `/LAUNCH=1`
// starts the app again afterwards, see app/windows/installer/air.iss.
const INSTALLER_ARGUMENTS: &str = "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LAUNCH=1";

// Matches the file names CI gives the installers, capturing the version, the
// build number and the arch.
static FILE_NAME_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^Air-(?<version>\d+\.\d+\.\d+)-(?<build>\d+)-(?<arch>[0-9a-z]+)-Setup\.exe$")
        .unwrap()
});

// Matches the release the promote workflows take, as <version>-<build number>.
static RELEASE_ID_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?<version>\d+\.\d+\.\d+)-(?<build>\d+)$").unwrap());

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum Track {
    Nightly,
    Rc,
    Stable,
}

impl Track {
    fn has_appcast(self) -> bool {
        match self {
            Self::Nightly | Self::Stable => true,
            Self::Rc => false,
        }
    }

    fn has_fixed_names(self) -> bool {
        match self {
            Self::Stable => true,
            Self::Nightly | Self::Rc => false,
        }
    }
}

impl fmt::Display for Track {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = self.to_possible_value().expect("no skipped Track variants");
        f.write_str(value.get_name())
    }
}

/// Target architecture of an installer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Arch {
    X64,
    Arm64,
}

impl Arch {
    /// Every release has one installer for each of these, in this order.
    const ALL: [Self; 2] = [Self::X64, Self::Arm64];

    /// As in installer names and in the `windows-<arch>` OS of WinSparkle.
    fn as_str(self) -> &'static str {
        match self {
            Self::X64 => "x64",
            Self::Arm64 => "arm64",
        }
    }

    /// Name of the copy of the newest installer for this arch, in tracks
    /// with fixed names.
    fn fixed_installer_name(self) -> String {
        format!("Air-{self}-Setup.exe")
    }
}

impl fmt::Display for Arch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Args, Debug)]
pub(crate) struct BucketArgs {
    /// S3 bucket to operate on.
    #[arg(short = 'b', long = "s3-bucket", env = "S3_BUCKET")]
    s3_bucket: String,

    /// S3 endpoint URL (for MinIO, Cloudflare R2, ...).
    #[arg(long = "s3-endpoint", env = "S3_ENDPOINT")]
    s3_endpoint: Option<String>,

    /// Public download base URL (bucket root) the appcast links to.
    #[arg(long = "repository-base-url", env = "REPOSITORY_BASE_URL")]
    repository_base_url: String,

    /// Read the current state, but skip all uploads and deletions.
    #[arg(long)]
    dry_run: bool,
}

#[derive(Args, Debug)]
pub(crate) struct PublishArgs {
    /// Installers of one release, one per arch, named
    /// `Air-<version>-<build>-<arch>-Setup.exe`. Each needs its EdDSA
    /// signature, as printed by `winsparkle-tool sign`, in `<installer>.sig`.
    #[arg(required = true)]
    files: Vec<Utf8PathBuf>,

    /// Release track to publish to. Stable only takes promoted release
    /// candidates.
    #[arg(long, value_enum, env = "TRACK")]
    track: Track,

    #[command(flatten)]
    bucket: BucketArgs,
}

#[derive(Args, Debug)]
pub(crate) struct PromoteArgs {
    /// Release candidate to promote, as <version>-<build number> (e.g.
    /// "0.27.0-1567").
    #[arg(long)]
    version: String,

    #[command(flatten)]
    bucket: BucketArgs,
}

/// One entry of `releases.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Release {
    /// Build number, the version WinSparkle compares.
    build: u32,
    /// Version shown to the user, e.g. `0.25.0`.
    version: String,
    /// One per arch, in the order of `Arch::ALL`.
    installers: Vec<Installer>,
    /// RFC 2822, as RSS expects.
    pub_date: String,
}

/// One installer of a release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Installer {
    arch: Arch,
    /// File name in the track folder.
    file: String,
    length: u64,
    ed_signature: String,
}

/// An installer passed to `publish-appcast`, before it becomes part of a
/// release.
#[derive(Debug)]
struct LocalInstaller {
    version: String,
    build: u32,
    installer: Installer,
}

#[derive(Template)]
#[template(path = "appcast.xml.jinja", escape = "html")]
struct AppcastTemplate<'a> {
    title: String,
    feed_url: String,
    folder_url: &'a str,
    minimum_system_version: &'a str,
    installer_arguments: &'a str,
    releases: &'a [Release],
}

pub(crate) fn publish(args: PublishArgs) -> Result<()> {
    let PublishArgs {
        files,
        track,
        bucket,
    } = args;
    ensure!(
        track != Track::Stable,
        "Stable only takes promoted release candidates. Publish to rc and run \
         promote-appcast instead."
    );
    let mut installers = Vec::new();
    let mut sources = BTreeMap::new();
    for file in &files {
        let installer = read_installer(file)?;
        sources.insert(installer.installer.arch, file.to_string());
        installers.push(installer);
    }
    let release = combine_installers(installers, Utc::now().to_rfc2822())?;
    println!(
        "Publish\t: {} ({}) to {track}",
        release.version, release.build
    );

    let bucket = Bucket::new(bucket)?;
    bucket.add_to_track(track, release, &sources)
}

pub(crate) fn promote(args: PromoteArgs) -> Result<()> {
    let PromoteArgs { version, bucket } = args;
    let (version, build) = parse_release_id(&version)?;
    println!("Promote\t: {version} ({build}) to stable");

    let bucket = Bucket::new(bucket)?;
    let from_folder = track_folder(Track::Rc);
    let release = bucket
        .load_releases(&from_folder)?
        .into_iter()
        .find(|release| release.build == build)
        .with_context(|| format!("Build {build} is not listed in {from_folder}/{RELEASES_FILE}"))?;
    ensure!(
        release.version == version,
        "Build {build} in {from_folder} is version {}, not {version}",
        release.version,
    );
    let sources = release
        .installers
        .iter()
        .map(|installer| {
            let uri = bucket.uri(&format!("{from_folder}/{}", installer.file));
            (installer.arch, uri)
        })
        .collect();
    let release = Release {
        pub_date: Utc::now().to_rfc2822(),
        ..release
    };
    bucket.add_to_track(Track::Stable, release, &sources)
}

fn track_folder(track: Track) -> String {
    format!("{PLATFORM_FOLDER}/{track}")
}

fn read_installer(file: &Utf8Path) -> Result<LocalInstaller> {
    ensure!(file.is_file(), "File not found: {file}");
    let file_name = file
        .file_name()
        .with_context(|| format!("No file name in {file}"))?;
    let (version, build, arch) = parse_file_name(file_name)?;
    let signature_file = format!("{file}.sig");
    let ed_signature = fs::read_to_string(&signature_file)
        .with_context(|| format!("Failed to read the EdDSA signature {signature_file}"))?;
    let ed_signature = ed_signature.trim();
    ensure!(
        !ed_signature.is_empty(),
        "The EdDSA signature in {signature_file} is empty"
    );
    Ok(LocalInstaller {
        version,
        build,
        installer: Installer {
            arch,
            file: file_name.to_owned(),
            length: fs::metadata(file)?.len(),
            ed_signature: ed_signature.to_owned(),
        },
    })
}

/// Makes one release of the installers, which must be of the same version
/// and build and cover every arch once.
fn combine_installers(installers: Vec<LocalInstaller>, pub_date: String) -> Result<Release> {
    let Some(first) = installers.first() else {
        bail!("No installers to publish");
    };
    let (version, build) = (first.version.clone(), first.build);
    let mut by_arch = BTreeMap::new();
    for local in installers {
        ensure!(
            local.version == version && local.build == build,
            "{} is not version {version} build {build} like the other installers",
            local.installer.file,
        );
        let arch = local.installer.arch;
        let file = local.installer.file.clone();
        if let Some(other) = by_arch.insert(arch, local.installer) {
            bail!("Two {arch} installers: {} and {file}", other.file);
        }
    }
    for arch in Arch::ALL {
        ensure!(
            by_arch.contains_key(&arch),
            "The {arch} installer of {version} ({build}) is missing. Every release needs \
             one installer per arch, since the appcast lists them in one item."
        );
    }
    Ok(Release {
        build,
        version,
        installers: by_arch.into_values().collect(),
        pub_date,
    })
}

fn parse_file_name(file_name: &str) -> Result<(String, u32, Arch)> {
    let Some(caps) = FILE_NAME_REGEX.captures(file_name) else {
        bail!(
            "Unexpected installer name {file_name:?}, expected {}",
            FILE_NAME_REGEX.as_str()
        );
    };
    let build = caps["build"]
        .parse()
        .with_context(|| format!("Build number out of range in {file_name:?}"))?;
    let arch = Arch::ALL
        .into_iter()
        .find(|arch| arch.as_str() == &caps["arch"])
        .with_context(|| format!("Unknown arch in installer name {file_name:?}"))?;
    Ok((caps["version"].to_owned(), build, arch))
}

fn parse_release_id(id: &str) -> Result<(String, u32)> {
    let Some(caps) = RELEASE_ID_REGEX.captures(id) else {
        bail!("Expected <version>-<build number> (e.g. 0.27.0-1567), got {id:?}");
    };
    let build = caps["build"]
        .parse()
        .with_context(|| format!("Build number out of range in {id:?}"))?;
    Ok((caps["version"].to_owned(), build))
}

/// Adds `release` to `releases`, newest first, and keeps the newest
/// `KEEP_RELEASES`.
///
/// Returns false and leaves `releases` unchanged if the same release is
/// already listed. A different release with the same build number is an
/// error, since the updater could not tell them apart.
fn add_release(releases: &mut Vec<Release>, release: Release) -> Result<bool> {
    if let Some(listed) = releases.iter().find(|r| r.build == release.build) {
        ensure!(
            listed.installers == release.installers,
            "Build {} is already published with different installers. Published \
             installers are immutable, release a new build instead.",
            release.build,
        );
        return Ok(false);
    }
    let newest = releases.first().map(|r| r.build);
    ensure!(
        newest.is_none_or(|newest| release.build > newest),
        "Build {} is older than the newest listed build {}, the updater would never offer it",
        release.build,
        newest.unwrap_or_default(),
    );
    releases.insert(0, release);
    releases.truncate(KEEP_RELEASES);
    Ok(true)
}

/// Installers of the newest release, if the track copies them to fixed names.
fn fixed_name_installers(track: Track, releases: &[Release]) -> &[Installer] {
    if !track.has_fixed_names() {
        return &[];
    }
    let Some(newest) = releases.first() else {
        return &[];
    };
    &newest.installers
}

/// Files that writing the track keeps in its folder. It deletes all others.
fn kept_files(track: Track, releases: &[Release]) -> Vec<String> {
    let mut kept = vec![RELEASES_FILE.to_owned(), APPCAST_FILE.to_owned()];
    for release in releases {
        for installer in &release.installers {
            kept.push(installer.file.clone());
        }
    }
    for installer in fixed_name_installers(track, releases) {
        kept.push(installer.arch.fixed_installer_name());
    }
    kept
}

fn render_appcast(track: Track, folder_url: &str, releases: &[Release]) -> Result<String> {
    let template = AppcastTemplate {
        title: match track {
            Track::Stable => "Air".to_owned(),
            _ => format!("Air ({track})"),
        },
        feed_url: format!("{folder_url}/{APPCAST_FILE}"),
        folder_url,
        minimum_system_version: MINIMUM_SYSTEM_VERSION,
        installer_arguments: INSTALLER_ARGUMENTS,
        releases,
    };
    Ok(template.render()?)
}

struct Bucket {
    shell: Shell,
    name: String,
    endpoint_args: Vec<String>,
    base_url: String,
    dry_run: bool,
    workdir: Utf8PathBuf,
}

impl Bucket {
    fn new(args: BucketArgs) -> Result<Self> {
        let shell = Shell::new()?;
        if args.s3_endpoint.is_some() {
            relax_aws_checksums(&shell);
        }
        let mut endpoint_args = Vec::new();
        if let Some(endpoint) = args.s3_endpoint {
            endpoint_args.extend(["--endpoint-url".to_owned(), endpoint]);
        }
        let workdir = workspace_root().join("target/appcast");
        fs::create_dir_all(&workdir)?;
        if args.dry_run {
            eprintln!("Dry-run mode: nothing is uploaded or deleted.");
        }
        Ok(Self {
            shell,
            name: args.s3_bucket,
            endpoint_args,
            base_url: args.repository_base_url.trim_end_matches('/').to_owned(),
            dry_run: args.dry_run,
            workdir,
        })
    }

    fn uri(&self, key: &str) -> String {
        format!("s3://{}/{key}", self.name)
    }

    fn run(&self, cmd: xshell::Cmd<'_>) -> Result<()> {
        if self.dry_run {
            println!("Dry-run, skipping: {cmd}");
            return Ok(());
        }
        cmd.run()?;
        Ok(())
    }

    // An empty list if the track has no releases yet.
    fn load_releases(&self, folder: &str) -> Result<Vec<Release>> {
        let key = format!("{folder}/{RELEASES_FILE}");
        let aws_args = &self.endpoint_args;
        let bucket = &self.name;
        let head = cmd!(
            self.shell,
            "aws {aws_args...} s3api head-object --bucket {bucket} --key {key}"
        )
        .quiet()
        .ignore_status()
        .output()?;
        if !head.status.success() {
            // Anything but a missing object, like a denied request, must not
            // lead to an upload that replaces the listed releases.
            let stderr = String::from_utf8_lossy(&head.stderr);
            ensure!(
                stderr.contains("Not Found") || stderr.contains("404"),
                "Failed to look up {key}: {stderr}"
            );
            println!("{key} does not exist yet, starting with no releases");
            return Ok(Vec::new());
        }
        let uri = self.uri(&key);
        let content = cmd!(self.shell, "aws {aws_args...} s3 cp --quiet {uri} -").read()?;
        serde_json::from_str(&content).with_context(|| format!("Invalid {key}"))
    }

    // `source` is a local path or an `s3://` URI. The latter is a
    // server-side copy, which keeps the object byte-identical.
    fn cp(&self, source: &str, key: &str, content_type: &str, cache_control: &str) -> Result<()> {
        let aws_args = &self.endpoint_args;
        let uri = self.uri(key);
        let copy_args: &[&str] = if source.starts_with("s3://") {
            &["--metadata-directive", "REPLACE"]
        } else {
            &[]
        };
        self.run(cmd!(
            self.shell,
            "aws {aws_args...} s3 cp --quiet {source} {uri} --content-type {content_type} --cache-control {cache_control} --acl public-read {copy_args...}"
        ))
    }

    fn upload_text(&self, content: String, key: &str, content_type: &str) -> Result<()> {
        let local = self.workdir.join(key.replace('/', "-"));
        write_text(&local, content)?;
        self.cp(local.as_str(), key, content_type, INDEX_CACHE_CONTROL)
    }

    /// Adds `release` to the track and copies its installers from `sources`,
    /// unless the track already lists it.
    ///
    /// `sources` maps each arch to a local path or an `s3://` URI. The track
    /// is written in both cases. A re-run after a failed upload then repairs
    /// the appcast, the fixed names and the pruning.
    fn add_to_track(
        &self,
        track: Track,
        release: Release,
        sources: &BTreeMap<Arch, String>,
    ) -> Result<()> {
        let folder = track_folder(track);
        let build = release.build;
        let installers = release.installers.clone();
        let mut releases = self.load_releases(&folder)?;
        if add_release(&mut releases, release)? {
            for installer in &installers {
                let source = sources
                    .get(&installer.arch)
                    .with_context(|| format!("No source for {}", installer.file))?;
                let key = format!("{folder}/{}", installer.file);
                self.cp(source, &key, CONTENT_TYPE, PACKAGES_CACHE_CONTROL)?;
            }
        } else {
            println!("Build {build} is already published to {track}, rewriting the track");
        }
        self.write_track(track, &releases)
    }

    fn list(&self, folder: &str) -> Result<Vec<String>> {
        let aws_args = &self.endpoint_args;
        let bucket = &self.name;
        let prefix = format!("{folder}/");
        let output = cmd!(
            self.shell,
            "aws {aws_args...} s3api list-objects-v2 --bucket {bucket} --prefix {prefix} --query Contents[].Key --output json"
        )
        .read()?;
        // An empty folder lists as `null`.
        let keys: Option<Vec<String>> = serde_json::from_str(&output)
            .with_context(|| format!("Unexpected list-objects output: {output}"))?;
        Ok(keys.unwrap_or_default())
    }

    /// Uploads `releases` and, if the track has one, the appcast rendered
    /// from them, then deletes the installers they no longer list.
    ///
    /// In a track with fixed names it also copies the installers of the
    /// newest release to them, server-side. The installers of a new release
    /// must already be uploaded, and an installer is only deleted once no
    /// appcast refers to it.
    fn write_track(&self, track: Track, releases: &[Release]) -> Result<()> {
        let folder = track_folder(track);
        let folder_url = format!("{}/{folder}", self.base_url);
        self.upload_text(
            serde_json::to_string_pretty(releases)?,
            &format!("{folder}/{RELEASES_FILE}"),
            "application/json",
        )?;
        if track.has_appcast() {
            self.upload_text(
                render_appcast(track, &folder_url, releases)?,
                &format!("{folder}/{APPCAST_FILE}"),
                "application/xml",
            )?;
            println!("Appcast\t: {folder_url}/{APPCAST_FILE}");
        }
        for installer in fixed_name_installers(track, releases) {
            let source = self.uri(&format!("{folder}/{}", installer.file));
            let fixed_name = installer.arch.fixed_installer_name();
            let key = format!("{folder}/{fixed_name}");
            self.cp(&source, &key, CONTENT_TYPE, INDEX_CACHE_CONTROL)?;
            println!("Latest\t: {folder_url}/{fixed_name}");
        }

        let kept = kept_files(track, releases);
        let prefix = format!("{folder}/");
        for key in self.list(&folder)? {
            let name = key.strip_prefix(&prefix).unwrap_or(&key);
            if kept.iter().any(|file| file == name) {
                continue;
            }
            let aws_args = &self.endpoint_args;
            let uri = self.uri(&key);
            self.run(cmd!(self.shell, "aws {aws_args...} s3 rm --quiet {uri}"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PUB_DATE: &str = "Tue, 3 Nov 2026 12:00:00 +0000";

    fn installer(build: u32, arch: Arch) -> Installer {
        Installer {
            arch,
            file: format!("Air-0.25.0-{build}-{arch}-Setup.exe"),
            length: 1000,
            ed_signature: format!("sig{build}{arch}"),
        }
    }

    fn release(build: u32) -> Release {
        Release {
            build,
            version: "0.25.0".to_owned(),
            installers: Arch::ALL.map(|arch| installer(build, arch)).to_vec(),
            pub_date: PUB_DATE.to_owned(),
        }
    }

    fn local(version: &str, build: u32, arch: Arch) -> LocalInstaller {
        LocalInstaller {
            version: version.to_owned(),
            build,
            installer: installer(build, arch),
        }
    }

    // A fresh, empty directory per test, since tests run in parallel.
    fn temp_dir(name: &str) -> Utf8PathBuf {
        let dir = Utf8PathBuf::from_path_buf(std::env::temp_dir())
            .unwrap()
            .join(format!(
                "xtask-publish-appcast-{name}-{}",
                std::process::id()
            ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn rejects_publishing_to_stable() {
        let args = PublishArgs {
            files: vec!["Air-0.25.0-1-x64-Setup.exe".into()],
            track: Track::Stable,
            bucket: BucketArgs {
                s3_bucket: "bucket".to_owned(),
                s3_endpoint: None,
                repository_base_url: "https://x".to_owned(),
                dry_run: true,
            },
        };
        let error = publish(args).unwrap_err();
        assert!(error.to_string().contains("promote-appcast"), "{error}");
    }

    #[test]
    fn parses_installer_names() {
        assert_eq!(
            parse_file_name("Air-0.25.0-1450-x64-Setup.exe").unwrap(),
            ("0.25.0".to_owned(), 1450, Arch::X64)
        );
        assert_eq!(
            parse_file_name("Air-0.25.0-1450-arm64-Setup.exe").unwrap(),
            ("0.25.0".to_owned(), 1450, Arch::Arm64)
        );
    }

    #[test]
    fn rejects_unexpected_installer_names() {
        for name in [
            "Air-0.25.0-1450.dmg",
            "Air-0.25.0-x64-Setup.exe",
            "Air-0.25-1450-x64-Setup.exe",
            "Air-0.25.0-1450-Setup.exe",
            "Air-0.25.0-1450-arm-Setup.exe",
            "Air-0.25.0-1450-aarch64-Setup.exe",
            "Air-0.25.0-1450-X64-Setup.exe",
            "../Air-0.25.0-1450-x64-Setup.exe",
            "Air-0.25.0-99999999999-x64-Setup.exe",
        ] {
            assert!(parse_file_name(name).is_err(), "{name}");
        }
    }

    #[test]
    fn reads_installer_with_signature() {
        let dir = temp_dir("reads");
        let file = dir.join("Air-0.25.0-7-arm64-Setup.exe");
        fs::write(&file, b"installer").unwrap();
        fs::write(format!("{file}.sig"), "c2ln\n").unwrap();

        let local = read_installer(&file).unwrap();
        assert_eq!(local.version, "0.25.0");
        assert_eq!(local.build, 7);
        assert_eq!(
            local.installer,
            Installer {
                arch: Arch::Arm64,
                file: "Air-0.25.0-7-arm64-Setup.exe".to_owned(),
                length: 9,
                ed_signature: "c2ln".to_owned(),
            }
        );
    }

    #[test]
    fn rejects_installer_without_signature() {
        let dir = temp_dir("no-signature");
        let file = dir.join("Air-0.25.0-7-x64-Setup.exe");
        fs::write(&file, b"installer").unwrap();

        let error = read_installer(&file).unwrap_err();
        assert!(error.to_string().contains(".sig"), "{error}");
    }

    #[test]
    fn rejects_installer_with_empty_signature() {
        let dir = temp_dir("empty-signature");
        let file = dir.join("Air-0.25.0-7-x64-Setup.exe");
        fs::write(&file, b"installer").unwrap();
        fs::write(format!("{file}.sig"), "\n").unwrap();

        let error = read_installer(&file).unwrap_err();
        assert!(error.to_string().contains("empty"), "{error}");
    }

    #[test]
    fn combines_installers_in_arch_order() {
        let installers = vec![
            local("0.25.0", 2, Arch::Arm64),
            local("0.25.0", 2, Arch::X64),
        ];
        let combined = combine_installers(installers, PUB_DATE.to_owned()).unwrap();
        assert_eq!(combined, release(2));
    }

    #[test]
    fn rejects_a_missing_arch() {
        let installers = vec![local("0.25.0", 2, Arch::X64)];
        let error = combine_installers(installers, PUB_DATE.to_owned()).unwrap_err();
        assert!(error.to_string().contains("arm64 installer"), "{error}");
    }

    #[test]
    fn rejects_two_installers_of_one_arch() {
        let installers = vec![
            local("0.25.0", 2, Arch::X64),
            local("0.25.0", 2, Arch::X64),
            local("0.25.0", 2, Arch::Arm64),
        ];
        let error = combine_installers(installers, PUB_DATE.to_owned()).unwrap_err();
        assert!(error.to_string().contains("Two x64 installers"), "{error}");
    }

    #[test]
    fn rejects_installers_of_different_releases() {
        for other in [
            local("0.25.0", 3, Arch::Arm64),
            local("0.26.0", 2, Arch::Arm64),
        ] {
            let installers = vec![local("0.25.0", 2, Arch::X64), other];
            assert!(combine_installers(installers, PUB_DATE.to_owned()).is_err());
        }
    }

    #[test]
    fn rejects_no_installers() {
        assert!(combine_installers(Vec::new(), PUB_DATE.to_owned()).is_err());
    }

    #[test]
    fn parses_release_ids() {
        assert_eq!(
            parse_release_id("0.27.0-1567").unwrap(),
            ("0.27.0".to_owned(), 1567)
        );
    }

    #[test]
    fn rejects_unexpected_release_ids() {
        for id in [
            "",
            "1567",
            "0.27.0",
            "0.27-1567",
            "0.27.0-",
            "0.27.0-1567-x64",
            "v0.27.0-1567",
            "0.27.0-99999999999",
        ] {
            assert!(parse_release_id(id).is_err(), "{id}");
        }
    }

    #[test]
    fn stores_arch_in_lowercase() {
        let json = serde_json::to_value(installer(1, Arch::Arm64)).unwrap();
        assert_eq!(json["arch"], "arm64");
        let parsed: Release =
            serde_json::from_value(serde_json::to_value(release(1)).unwrap()).unwrap();
        assert_eq!(parsed, release(1));
    }

    #[test]
    fn adds_newest_first_and_keeps_five() {
        let mut releases = Vec::new();
        for build in 1..=7 {
            assert!(add_release(&mut releases, release(build)).unwrap());
        }
        let builds: Vec<u32> = releases.iter().map(|r| r.build).collect();
        assert_eq!(builds, [7, 6, 5, 4, 3]);
    }

    #[test]
    fn same_release_twice_keeps_the_list() {
        let mut releases = vec![release(2), release(1)];
        let again = Release {
            pub_date: "Wed, 4 Nov 2026 12:00:00 +0000".to_owned(),
            ..release(1)
        };
        assert!(!add_release(&mut releases, again).unwrap());
        assert_eq!(releases, [release(2), release(1)]);
    }

    #[test]
    fn rejects_a_different_release_with_a_listed_build() {
        let mut releases = vec![release(1)];
        let mut changed = release(1);
        changed.installers[1].ed_signature = "other".to_owned();
        assert!(add_release(&mut releases, changed).is_err());
    }

    #[test]
    fn rejects_a_build_older_than_the_newest() {
        let mut releases = vec![release(5)];
        assert!(add_release(&mut releases, release(4)).is_err());
    }

    #[test]
    fn stable_copies_the_newest_release_to_fixed_names() {
        assert_eq!(
            fixed_name_installers(Track::Stable, &[release(2), release(1)]),
            release(2).installers
        );
    }

    #[test]
    fn only_stable_has_fixed_names() {
        for track in [Track::Nightly, Track::Rc] {
            assert!(
                fixed_name_installers(track, &[release(1)]).is_empty(),
                "{track}"
            );
        }
        assert!(fixed_name_installers(Track::Stable, &[]).is_empty());
    }

    #[test]
    fn fixed_names_never_look_like_versioned_installers() {
        for arch in Arch::ALL {
            assert!(
                parse_file_name(&arch.fixed_installer_name()).is_err(),
                "{arch}"
            );
        }
    }

    #[test]
    fn stable_keeps_its_fixed_names() {
        assert_eq!(
            kept_files(Track::Stable, &[release(2), release(1)]),
            [
                RELEASES_FILE,
                APPCAST_FILE,
                "Air-0.25.0-2-x64-Setup.exe",
                "Air-0.25.0-2-arm64-Setup.exe",
                "Air-0.25.0-1-x64-Setup.exe",
                "Air-0.25.0-1-arm64-Setup.exe",
                "Air-x64-Setup.exe",
                "Air-arm64-Setup.exe",
            ]
        );
    }

    #[test]
    fn renders_windows_appcast() {
        let mut releases = vec![release(2)];
        releases[0].installers[0].ed_signature = "a+b/c==".to_owned();
        let appcast = render_appcast(
            Track::Nightly,
            "https://packages.air.ms/windows/nightly",
            &releases,
        )
        .unwrap();
        assert_eq!(
            appcast,
            r#"<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0" xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle">
  <channel>
    <title>Air (nightly)</title>
    <link>https://packages.air.ms/windows/nightly/appcast.xml</link>
    <item>
      <title>0.25.0 (2)</title>
      <pubDate>Tue, 3 Nov 2026 12:00:00 +0000</pubDate>
      <sparkle:version>2</sparkle:version>
      <sparkle:shortVersionString>0.25.0</sparkle:shortVersionString>
      <sparkle:minimumSystemVersion>10.0</sparkle:minimumSystemVersion>
      <enclosure
        url="https://packages.air.ms/windows/nightly/Air-0.25.0-2-x64-Setup.exe"
        length="1000"
        type="application/octet-stream"
        sparkle:edSignature="a+b/c=="
        sparkle:os="windows-x64"
        sparkle:installerArguments="/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LAUNCH=1" />
      <enclosure
        url="https://packages.air.ms/windows/nightly/Air-0.25.0-2-arm64-Setup.exe"
        length="1000"
        type="application/octet-stream"
        sparkle:edSignature="sig2arm64"
        sparkle:os="windows-arm64"
        sparkle:installerArguments="/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LAUNCH=1" />
    </item>
  </channel>
</rss>"#
        );
    }

    #[test]
    fn renders_stable_appcast_newest_first() {
        let appcast = render_appcast(
            Track::Stable,
            "https://packages.air.ms/windows/stable",
            &[release(2), release(1)],
        )
        .unwrap();
        assert!(appcast.contains("<title>Air</title>"));
        let first = appcast.find("Air-0.25.0-2-x64-Setup.exe").unwrap();
        let second = appcast.find("Air-0.25.0-1-x64-Setup.exe").unwrap();
        assert!(first < second);
    }

    #[test]
    fn escapes_xml() {
        let releases = vec![Release {
            version: "0.25.0<&\"".to_owned(),
            ..release(1)
        }];
        let appcast = render_appcast(Track::Nightly, "https://x", &releases).unwrap();
        assert!(!appcast.contains("<&\""));
        assert!(appcast.contains("0.25.0&#60;&#38;&#34;"));
    }
}
