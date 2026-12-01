// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Publishes the Android APK without Google Play Services on the package
//! bucket, for Obtainium.
//!
//! Release candidates wait in `android/rc/`. Promotion copies one to `android/`
//! and regenerates `android/index.html` from the APKs there. Obtainium reads
//! that page as an HTML source.

use std::{fmt, str::FromStr};

use anyhow::{Context, Result, ensure};
use askama::Template;
use camino::Utf8PathBuf;
use clap::Args;
use semver::Version;
use xshell::{Cmd, Shell, cmd};

use crate::{
    publish_linux_packages::{
        INDEX_CACHE_CONTROL, PACKAGES_CACHE_CONTROL, recreate_dir, relax_aws_checksums, write_text,
    },
    util::workspace_root,
};

const APK_CONTENT_TYPE: &str = "application/vnd.android.package-archive";
const PUBLISHED_DIR: &str = "android";
const RC_DIR: &str = "android/rc";

// Opens the Obtainium link, or offers to install Obtainium.
const OBTAINIUM_REDIRECT: &str = "https://apps.obtainium.imranr.dev/redirect?r=";

#[derive(Args, Debug)]
pub(crate) struct BucketArgs {
    /// S3 bucket to operate on.
    #[arg(short = 'b', long = "s3-bucket", env = "S3_BUCKET")]
    s3_bucket: String,

    /// Optional key prefix (e.g. "releases").
    #[arg(short = 'p', long = "prefix", env = "S3_PREFIX")]
    prefix: Option<String>,

    /// S3 endpoint URL (for MinIO, Cloudflare R2, ...).
    #[arg(long = "s3-endpoint", env = "S3_ENDPOINT")]
    s3_endpoint: Option<String>,

    /// Public download base URL (bucket root), for the page URL printed at
    /// the end.
    #[arg(long = "repository-base-url", env = "REPOSITORY_BASE_URL")]
    repository_base_url: String,

    /// Print the uploads and deletions instead of running them.
    #[arg(long)]
    dry_run: bool,
}

#[derive(Args, Debug)]
pub(crate) struct PublishArgs {
    /// Release candidate APK, named air-<version>-<build number>.apk.
    apk: Utf8PathBuf,

    #[command(flatten)]
    bucket: BucketArgs,
}

#[derive(Args, Debug)]
pub(crate) struct PromoteArgs {
    /// Release candidate to publish, as <version>-<build number> (e.g.
    /// "0.23.0-1490").
    #[arg(long)]
    version: String,

    #[command(flatten)]
    bucket: BucketArgs,
}

/// Uploads a release candidate to `android/rc/`, where it waits for
/// promotion.
pub(crate) fn publish(args: PublishArgs) -> Result<()> {
    let shell = Shell::new()?;
    let bucket = Bucket::new(&shell, args.bucket);

    let name = args.apk.file_name().context("APK path has no file name")?;
    let apk = ApkVersion::from_file_name(name)
        .with_context(|| format!("Expected air-<version>-<build>.apk, got {name}"))?;
    ensure!(args.apk.is_file(), "File not found: {}", args.apk);

    let src = &args.apk;
    let dst = bucket.url(&format!("{RC_DIR}/{}", apk.file_name()));
    let aws_args = bucket.aws_args();
    println!("Uploading {src} to {dst}...");
    bucket.run(cmd!(
        shell,
        "aws {aws_args...} s3 cp --quiet {src} {dst} --acl public-read --cache-control {PACKAGES_CACHE_CONTROL} --content-type {APK_CONTENT_TYPE}"
    ))
}

/// Publishes a release candidate: copies it to `android/`, lists it on
/// `android/index.html` and deletes the candidates up to its build.
pub(crate) fn promote(args: PromoteArgs) -> Result<()> {
    let shell = Shell::new()?;
    let bucket = Bucket::new(&shell, args.bucket);
    let promoted: ApkVersion = args.version.parse()?;
    let name = promoted.file_name();
    let aws_args = &bucket.aws_args();

    let src = bucket.url(&format!("{RC_DIR}/{name}"));
    let dst = bucket.url(&format!("{PUBLISHED_DIR}/{name}"));
    println!("Copying {src} to {dst}...");
    bucket
        .run(cmd!(
            shell,
            "aws {aws_args...} s3 cp --quiet {src} {dst} --acl public-read --cache-control {PACKAGES_CACHE_CONTROL} --content-type {APK_CONTENT_TYPE} --metadata-directive REPLACE"
        ))
        .with_context(|| format!("Failed to copy {name}, it must exist in {RC_DIR}"))?;

    let apks = published_apks(&bucket.list(&shell, PUBLISHED_DIR)?, &promoted);
    let index_dir = workspace_root().join("target/apk-index");
    recreate_dir(&index_dir)?;
    let index = index_dir.join("index.html");
    let template = IndexTemplate {
        apks: &apks,
        base_url: &bucket.public_url(PUBLISHED_DIR),
    };
    write_text(&index, template.render()?)?;
    let index_url = bucket.url(&format!("{PUBLISHED_DIR}/index.html"));
    println!("Uploading the index of {} APKs...", apks.len());
    bucket.run(cmd!(
        shell,
        "aws {aws_args...} s3 cp --quiet {index} {index_url} --acl public-read --cache-control {INDEX_CACHE_CONTROL} --content-type text/html;charset=utf-8"
    ))?;

    for stale in stale_candidates(&bucket.list(&shell, RC_DIR)?, &promoted) {
        let url = bucket.url(&format!("{RC_DIR}/{stale}"));
        println!("Deleting {url}...");
        bucket.run(cmd!(shell, "aws {aws_args...} s3 rm --quiet {url}"))?;
    }

    let page_url = bucket.public_url(&format!("{PUBLISHED_DIR}/index.html"));
    let link = obtainium_link(&page_url);
    println!("Published on {page_url}");
    println!("Add to Obtainium: {OBTAINIUM_REDIRECT}{link}");
    println!("Or, with Obtainium installed: {link}");
    Ok(())
}

/// An APK version, as <version>-<build number>.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ApkVersion {
    version: Version,
    build: u64,
}

impl ApkVersion {
    fn from_file_name(name: &str) -> Option<Self> {
        name.strip_prefix("air-")?
            .strip_suffix(".apk")?
            .parse()
            .ok()
    }

    fn file_name(&self) -> String {
        format!("air-{self}.apk")
    }
}

impl FromStr for ApkVersion {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        let (version, build) = s
            .rsplit_once('-')
            .with_context(|| format!("Expected <version>-<build>, got {s:?}"))?;
        let version =
            Version::parse(version).with_context(|| format!("Invalid version in {s:?}"))?;
        ensure!(
            version.pre.is_empty() && version.build.is_empty(),
            "Expected a release version, got {s:?}"
        );
        let build = build
            .parse()
            .with_context(|| format!("Invalid build number in {s:?}"))?;
        Ok(Self { version, build })
    }
}

impl fmt::Display for ApkVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.version, self.build)
    }
}

/// The published APKs, newest first. The promoted one is missing from the
/// listing in a dry run.
fn published_apks(listing: &[String], promoted: &ApkVersion) -> Vec<ApkVersion> {
    let mut apks: Vec<_> = listing
        .iter()
        .filter_map(|name| ApkVersion::from_file_name(name))
        .chain([promoted.clone()])
        .collect();
    apks.sort_by_key(|apk| std::cmp::Reverse(apk.build));
    apks.dedup_by_key(|apk| apk.build);
    apks
}

/// Candidates that can't be published anymore: the promoted one and older
/// ones, which were not approved.
fn stale_candidates<'a>(listing: &'a [String], promoted: &ApkVersion) -> Vec<&'a str> {
    listing
        .iter()
        .filter(|name| {
            ApkVersion::from_file_name(name).is_some_and(|apk| apk.build <= promoted.build)
        })
        .map(String::as_str)
        .collect()
}

/// File names in the output of `aws s3 ls`, without the subdirectories.
fn parse_listing(listing: &str) -> Vec<String> {
    // Files are "<date> <time> <size> <name>", subdirectories "PRE <name>/".
    listing
        .lines()
        .filter_map(|line| line.split_whitespace().nth(3))
        .map(str::to_owned)
        .collect()
}

#[derive(Template)]
#[template(path = "apk_index.html.jinja", escape = "html")]
struct IndexTemplate<'a> {
    apks: &'a [ApkVersion],
    // The public URL redirects to the bucket. Relative links would resolve
    // against the bucket host, which Obtainium warns about as another origin.
    base_url: &'a str,
}

struct Bucket {
    args: BucketArgs,
}

impl Bucket {
    fn new(shell: &Shell, args: BucketArgs) -> Self {
        if args.s3_endpoint.is_some() {
            relax_aws_checksums(shell);
        }
        if args.dry_run {
            eprintln!("Dry-run mode: uploads and deletions are skipped.");
        }
        Self { args }
    }

    fn url(&self, key: &str) -> String {
        format!("s3://{}/{}", self.args.s3_bucket, self.key(key))
    }

    fn public_url(&self, key: &str) -> String {
        let base = self.args.repository_base_url.trim_end_matches('/');
        format!("{base}/{}", self.key(key))
    }

    fn key(&self, key: &str) -> String {
        match self.args.prefix.as_deref() {
            Some(prefix) => format!("{}/{key}", prefix.trim_end_matches('/')),
            None => key.to_owned(),
        }
    }

    fn aws_args(&self) -> Vec<&str> {
        match self.args.s3_endpoint.as_deref() {
            Some(endpoint) => vec!["--endpoint-url", endpoint],
            None => Vec::new(),
        }
    }

    fn run(&self, cmd: Cmd<'_>) -> Result<()> {
        if self.args.dry_run {
            println!("Dry-run, skipping: {cmd}");
        } else {
            cmd.run()?;
        }
        Ok(())
    }

    /// File names directly in `dir`. Runs in a dry run too, as it changes
    /// nothing.
    fn list(&self, shell: &Shell, dir: &str) -> Result<Vec<String>> {
        let url = format!("{}/", self.url(dir));
        let aws_args = self.aws_args();
        let output = cmd!(shell, "aws {aws_args...} s3 ls {url}")
            .ignore_status()
            .output()?;
        // An empty directory lists nothing and exits with 1, without an error.
        if !output.status.success() {
            ensure!(
                output.stderr.is_empty(),
                "Failed to list {url}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            return Ok(Vec::new());
        }
        Ok(parse_listing(&String::from_utf8(output.stdout)?))
    }
}

/// Obtainium link that adds Air with the page as HTML source.
///
/// The version is taken from the file name without the build number, so it
/// matches the version name of the installed APK. Obtainium sorts the links
/// numerically and picks the last, which is the newest without further
/// settings. It reads `additionalSettings` as a JSON string.
fn obtainium_link(page_url: &str) -> String {
    let settings = serde_json::json!({
        "versionExtractionRegEx": r"air-(\d+\.\d+\.\d+)-\d+\.apk",
        "matchGroupToUse": "1",
    });
    let config = serde_json::json!({
        "id": "ms.air",
        "url": page_url,
        "author": "Air",
        "name": "Air",
        "additionalSettings": settings.to_string(),
    });
    format!("obtainium://app/{}", percent_encode(&config.to_string()))
}

fn percent_encode(s: &str) -> String {
    let mut encoded = String::with_capacity(s.len() * 3);
    for byte in s.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apk(s: &str) -> ApkVersion {
        s.parse().unwrap()
    }

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn version_round_trips() {
        let version = apk("0.27.0-1567");
        assert_eq!(version.build, 1567);
        assert_eq!(version.to_string(), "0.27.0-1567");
        assert_eq!(version.file_name(), "air-0.27.0-1567.apk");
        assert_eq!(
            ApkVersion::from_file_name("air-0.27.0-1567.apk"),
            Some(version)
        );
    }

    #[test]
    fn invalid_versions_are_rejected() {
        for invalid in [
            "0.27.0",
            "0.27.0-",
            "0.27.0-x",
            "0.27-1567",
            "0.27.0-rc.1-1567",
        ] {
            assert!(invalid.parse::<ApkVersion>().is_err(), "{invalid}");
        }
        for name in ["index.html", "air-foss.apk", "air-0.27.0-1567.apk.tmp"] {
            assert_eq!(ApkVersion::from_file_name(name), None, "{name}");
        }
    }

    #[test]
    fn listing_skips_subdirectories() {
        let listing = "                           PRE rc/\n\
                       2026-11-30 12:00:00   61800000 air-0.27.0-1567.apk\n\
                       2026-11-30 12:00:01       1024 index.html\n";
        assert_eq!(
            parse_listing(listing),
            names(&["air-0.27.0-1567.apk", "index.html"])
        );
    }

    #[test]
    fn published_apks_are_newest_first_with_the_promoted_one() {
        let listing = names(&["air-0.26.0-1490.apk", "index.html", "air-0.27.0-1567.apk"]);
        let apks = published_apks(&listing, &apk("0.28.0-1601"));
        let builds: Vec<_> = apks.iter().map(|apk| apk.build).collect();
        assert_eq!(builds, [1601, 1567, 1490]);

        // Already copied, outside a dry run
        let apks = published_apks(&listing, &apk("0.27.0-1567"));
        assert_eq!(apks.len(), 2);
    }

    #[test]
    fn stale_candidates_are_the_promoted_and_older_ones() {
        let listing = names(&[
            "air-0.27.0-1560.apk",
            "air-0.27.0-1567.apk",
            "air-0.28.0-1601.apk",
            "notes.txt",
        ]);
        assert_eq!(
            stale_candidates(&listing, &apk("0.27.0-1567")),
            ["air-0.27.0-1560.apk", "air-0.27.0-1567.apk"]
        );
    }

    #[test]
    fn obtainium_link_carries_the_html_source_config() {
        let link = obtainium_link("https://packages.air.ms/android/index.html");
        let encoded = link.strip_prefix("obtainium://app/").unwrap();
        assert!(!encoded.contains(['{', '"', ' ', '\\']));

        let bytes = encoded.as_bytes();
        let mut decoded = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap();
                decoded.push(u8::from_str_radix(hex, 16).unwrap());
                i += 3;
            } else {
                decoded.push(bytes[i]);
                i += 1;
            }
        }
        let config: serde_json::Value = serde_json::from_slice(&decoded).unwrap();
        assert_eq!(config["id"], "ms.air");
        assert_eq!(config["url"], "https://packages.air.ms/android/index.html");

        // Obtainium decodes it from a string, a nested object fails to import
        let settings: serde_json::Value =
            serde_json::from_str(config["additionalSettings"].as_str().unwrap()).unwrap();
        let regex =
            regex::Regex::new(settings["versionExtractionRegEx"].as_str().unwrap()).unwrap();
        let captures = regex.captures("air-0.25.1-1500.apk").unwrap();
        assert_eq!(&captures[1], "0.25.1");
        assert_eq!(settings["matchGroupToUse"], "1");
    }

    #[test]
    fn index_links_every_apk() {
        let apks = [apk("0.27.0-1567"), apk("0.26.0-1490")];
        let template = IndexTemplate {
            apks: &apks,
            base_url: "https://packages.air.ms/android",
        };
        let html = template.render().unwrap();
        assert!(html.contains(
            r#"<a href="https://packages.air.ms/android/air-0.27.0-1567.apk">air-0.27.0-1567.apk</a>"#
        ));
        assert!(html.find("1567").unwrap() < html.find("1490").unwrap());
    }
}
