// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! WinSparkle appcasts of the Windows direct download.
//!
//! Each track has a folder `windows/<track>/` in the packages bucket. It
//! contains the installers, `releases.json` with one entry per listed
//! release, and the `appcast.xml` that WinSparkle reads.
//! The appcast is rendered from `releases.json`, which is the only state we
//! read back. Installers are immutable once uploaded.
//!
//! Release candidates wait in `windows/rc/`, which has no appcast. They are
//! built to check the stable appcast, and promotion copies one to stable
//! unchanged.
//!
//! The installers are signed for the updater in CI before the upload, so
//! this task never sees a private key.

use std::{fmt, fs, sync::LazyLock};

use anyhow::{Context, Result, bail, ensure};
use askama::Template;
use camino::Utf8PathBuf;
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

// Matches the file names CI gives the installers, capturing the version and
// the build number.
static FILE_NAME_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^Air-(?<version>\d+\.\d+\.\d+)-(?<build>\d+)-x64-Setup\.exe$").unwrap()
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
}

impl fmt::Display for Track {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = self.to_possible_value().expect("no skipped Track variants");
        f.write_str(value.get_name())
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
    /// Installer to publish, named `Air-<version>-<build>-x64-Setup.exe`.
    file: Utf8PathBuf,

    /// Release track to publish to. Stable only takes promoted release
    /// candidates.
    #[arg(long, value_enum, env = "TRACK")]
    track: Track,

    /// EdDSA signature of the installer, as printed by
    /// `winsparkle-tool sign`.
    #[arg(long, env = "ED_SIGNATURE")]
    ed_signature: String,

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
    /// Installer file name in the track folder.
    file: String,
    length: u64,
    ed_signature: String,
    /// RFC 2822, as RSS expects.
    pub_date: String,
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
        file,
        track,
        ed_signature,
        bucket,
    } = args;
    ensure!(
        track != Track::Stable,
        "Stable only takes promoted release candidates. Publish to rc and run \
         promote-appcast instead."
    );
    ensure!(file.is_file(), "File not found: {file}");
    let file_name = file
        .file_name()
        .with_context(|| format!("No file name in {file}"))?;
    let (version, build) = parse_file_name(file_name)?;
    let ed_signature = ed_signature.trim();
    ensure!(!ed_signature.is_empty(), "The EdDSA signature is empty");

    let release = Release {
        build,
        version,
        file: file_name.to_owned(),
        length: fs::metadata(&file)?.len(),
        ed_signature: ed_signature.to_owned(),
        pub_date: Utc::now().to_rfc2822(),
    };
    println!("Publish\t: {} ({build}) to {track}", release.version);

    let bucket = Bucket::new(bucket)?;
    bucket.add_to_track(track, release, file.as_str())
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
    let from_uri = bucket.uri(&format!("{from_folder}/{}", release.file));
    let release = Release {
        pub_date: Utc::now().to_rfc2822(),
        ..release
    };
    bucket.add_to_track(Track::Stable, release, &from_uri)
}

fn track_folder(track: Track) -> String {
    format!("{PLATFORM_FOLDER}/{track}")
}

fn parse_file_name(file_name: &str) -> Result<(String, u32)> {
    let Some(caps) = FILE_NAME_REGEX.captures(file_name) else {
        bail!(
            "Unexpected installer name {file_name:?}, expected {}",
            FILE_NAME_REGEX.as_str()
        );
    };
    let build = caps["build"]
        .parse()
        .with_context(|| format!("Build number out of range in {file_name:?}"))?;
    Ok((caps["version"].to_owned(), build))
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
            listed.file == release.file && listed.ed_signature == release.ed_signature,
            "Build {} is already published as {} with a different signature. Published \
             installers are immutable, release a new build instead.",
            release.build,
            listed.file,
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
        self.run(cmd!(
            self.shell,
            "aws {aws_args...} s3 cp --quiet {source} {uri} --content-type {content_type} --cache-control {cache_control} --acl public-read"
        ))
    }

    fn upload_text(&self, content: String, key: &str, content_type: &str) -> Result<()> {
        let local = self.workdir.join(key.replace('/', "-"));
        write_text(&local, content)?;
        self.cp(local.as_str(), key, content_type, INDEX_CACHE_CONTROL)
    }

    /// Adds `release` to the track and copies its installer from `source`,
    /// unless the track already lists it.
    ///
    /// The track is written in both cases. A re-run after a failed upload
    /// then repairs the appcast and the pruning.
    fn add_to_track(&self, track: Track, release: Release, source: &str) -> Result<()> {
        let folder = track_folder(track);
        let build = release.build;
        let key = format!("{folder}/{}", release.file);
        let mut releases = self.load_releases(&folder)?;
        if add_release(&mut releases, release)? {
            self.cp(source, &key, CONTENT_TYPE, PACKAGES_CACHE_CONTROL)?;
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
    /// The installer of a new release must already be uploaded, and an
    /// installer is only deleted once no appcast refers to it.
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

        let listed: Vec<&str> = releases.iter().map(|r| r.file.as_str()).collect();
        for key in self.list(&folder)? {
            let name = key.strip_prefix(&format!("{folder}/")).unwrap_or(&key);
            if [RELEASES_FILE, APPCAST_FILE].contains(&name) || listed.contains(&name) {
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

    fn release(build: u32) -> Release {
        Release {
            build,
            version: "0.25.0".to_owned(),
            file: format!("Air-0.25.0-{build}-x64-Setup.exe"),
            length: 1000,
            ed_signature: format!("sig{build}"),
            pub_date: "Tue, 3 Nov 2026 12:00:00 +0000".to_owned(),
        }
    }

    #[test]
    fn rejects_publishing_to_stable() {
        let args = PublishArgs {
            file: "Air-0.25.0-1-x64-Setup.exe".into(),
            track: Track::Stable,
            ed_signature: "sig".to_owned(),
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
            ("0.25.0".to_owned(), 1450)
        );
    }

    #[test]
    fn rejects_unexpected_installer_names() {
        for name in [
            "Air-0.25.0-1450.dmg",
            "Air-0.25.0-x64-Setup.exe",
            "Air-0.25-1450-x64-Setup.exe",
            "Air-0.25.0-1450-arm64-Setup.exe",
            "../Air-0.25.0-1450-x64-Setup.exe",
            "Air-0.25.0-99999999999-x64-Setup.exe",
        ] {
            assert!(parse_file_name(name).is_err(), "{name}");
        }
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
        assert!(!add_release(&mut releases, release(1)).unwrap());
        assert_eq!(releases, [release(2), release(1)]);
    }

    #[test]
    fn rejects_a_different_release_with_a_listed_build() {
        let mut releases = vec![release(1)];
        let changed = Release {
            ed_signature: "other".to_owned(),
            ..release(1)
        };
        assert!(add_release(&mut releases, changed).is_err());
    }

    #[test]
    fn rejects_a_build_older_than_the_newest() {
        let mut releases = vec![release(5)];
        assert!(add_release(&mut releases, release(4)).is_err());
    }

    #[test]
    fn renders_windows_appcast() {
        let releases = vec![Release {
            ed_signature: "a+b/c==".to_owned(),
            ..release(2)
        }];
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
        sparkle:os="windows"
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
