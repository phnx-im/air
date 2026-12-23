// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

mod bump_version;
mod candidate;
mod check_apk_foss;
mod check_goldens;
mod cut_release;
mod flatpak_sources;
mod generate_emoji;
mod generate_licenses;
mod linux_screenshots;
mod prune_unused_l10n;
mod publish_apk;
mod publish_appcast;
mod publish_flatpak;
mod publish_linux_packages;
mod publish_release;
mod release_notes;
mod submit_release;
mod tag_release;
mod util;
mod validate_l10n;
mod version_expirations;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    author,
    version,
    about = "Developer automation tasks for the Air workspace"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Bump the workspace crate versions and update Flutter and nFPM metadata.
    #[command(name = "bump-version")]
    BumpVersion(bump_version::BumpArgs),
    /// Cut a release/0.X branch from main and prepare its merge-back PR.
    #[command(name = "cut-release")]
    CutRelease(cut_release::CutArgs),
    /// Check that an APK contains no Firebase or Google Play Services classes.
    #[command(name = "check-apk-foss")]
    CheckApkFoss(check_apk_foss::CheckApkFossArgs),
    /// Check that every golden is recorded on each host OS, and that a changed
    /// Linux golden changed on every host.
    #[command(name = "check-goldens")]
    CheckGoldens(check_goldens::CheckGoldensArgs),
    /// Scan Flutter / mobile sources for unused localization keys and prune them from ARB files.
    #[command(name = "prune-unused-l10n")]
    PruneUnusedL10n(prune_unused_l10n::PruneArgs),
    /// Check the ARB files for placeholder, ICU and metadata problems that
    /// `gen-l10n` accepts silently.
    #[command(name = "validate-l10n")]
    ValidateL10n(validate_l10n::ValidateArgs),
    /// Write the Serbian Latin translation and iOS and macOS strings from the
    /// Cyrillic ones.
    #[command(name = "generate-sr-latn")]
    GenerateSrLatn(validate_l10n::serbian::GenerateArgs),
    /// Sign and publish a .deb or .rpm to an S3-hosted package repository.
    #[command(name = "publish-packages")]
    PublishLinuxPackages(publish_linux_packages::PublishArgs),
    /// Copy a published package version from one release track to another.
    #[command(name = "promote-packages")]
    PromoteLinuxPackages(publish_linux_packages::PromoteArgs),
    /// Upload an Android APK without Google Play Services as a release
    /// candidate.
    #[command(name = "publish-apk")]
    PublishApk(publish_apk::PublishArgs),
    /// Publish an Android APK release candidate on the page Obtainium reads.
    #[command(name = "promote-apk")]
    PromoteApk(publish_apk::PromoteArgs),
    /// Submit a release candidate to the app stores for review.
    #[command(name = "submit-release")]
    SubmitRelease(submit_release::SubmitArgs),
    /// Publish an approved release candidate on the app stores, Linux and
    /// Windows, and schedule the expiry of older client versions.
    #[command(name = "publish-release")]
    PublishRelease(publish_release::PublishArgs),
    /// Tag the commit of a promoted build as v<version>.
    #[command(name = "tag-release")]
    TagRelease(tag_release::TagArgs),
    /// Publish the signed Windows installers of a release to nightly or the
    /// release candidates.
    #[command(name = "publish-appcast")]
    PublishAppcast(publish_appcast::PublishArgs),
    /// Copy a Windows release candidate to the stable appcast and update the
    /// fixed installer names.
    #[command(name = "promote-appcast")]
    PromoteAppcast(publish_appcast::PromoteArgs),
    /// Generate the Flatpak manifest and the sources for an offline build.
    #[command(name = "flatpak-sources")]
    FlatpakSources(flatpak_sources::FlatpakSourcesArgs),
    /// Sign and publish Flatpak bundles to the S3-hosted OSTree repository.
    #[command(name = "publish-flatpak")]
    PublishFlatpak(publish_flatpak::PublishArgs),
    /// Generate the Dart file of emojis grouped by category from Emojibase
    /// data, downloading it if it isn't cached yet.
    #[command(name = "generate-emoji")]
    GenerateEmoji(generate_emoji::GenerateEmojiArgs),
    /// Collect the licenses of the Rust dependencies shipped in the app into a JSON asset.
    #[command(name = "generate-licenses")]
    GenerateLicenses(generate_licenses::GenerateLicensesArgs),
    /// Check, version and publish the screenshots the Linux metainfo links to.
    #[command(name = "linux-screenshots")]
    LinuxScreenshots(linux_screenshots::ScreenshotsArgs),
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::BumpVersion(args) => bump_version::run(args),
        Commands::CutRelease(args) => cut_release::run(args),
        Commands::CheckApkFoss(args) => check_apk_foss::run(args),
        Commands::CheckGoldens(args) => check_goldens::run(args),
        Commands::PruneUnusedL10n(args) => prune_unused_l10n::run(args),
        Commands::ValidateL10n(args) => validate_l10n::run(args),
        Commands::GenerateSrLatn(args) => validate_l10n::serbian::generate(args),
        Commands::PublishLinuxPackages(args) => publish_linux_packages::run(args),
        Commands::PromoteLinuxPackages(args) => publish_linux_packages::promote(args),
        Commands::PublishApk(args) => publish_apk::publish(args),
        Commands::PromoteApk(args) => publish_apk::promote(args),
        Commands::SubmitRelease(args) => submit_release::run(args),
        Commands::PublishRelease(args) => publish_release::run(args),
        Commands::TagRelease(args) => tag_release::run(args),
        Commands::PublishAppcast(args) => publish_appcast::publish(args),
        Commands::PromoteAppcast(args) => publish_appcast::promote(args),
        Commands::FlatpakSources(args) => flatpak_sources::run(args),
        Commands::PublishFlatpak(args) => publish_flatpak::run(args),
        Commands::GenerateEmoji(args) => generate_emoji::run(args),
        Commands::GenerateLicenses(args) => generate_licenses::run(args),
        Commands::LinuxScreenshots(args) => linux_screenshots::run(args),
    }
}
