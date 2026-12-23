// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{
    fs,
    io::{BufRead, IsTerminal, Write},
};

use anyhow::{Context, Result, bail, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use chrono::{NaiveDate, Utc};
use semver::Version;
use xshell::{Shell, cmd};

use crate::{
    bump_version::{self, Bump},
    release_notes,
    util::workspace_root,
    validate_l10n::{self, ValidateArgs},
};

#[derive(clap::Args)]
pub(crate) struct CutArgs {
    /// Commit to cut the release branch at (defaults to origin/main).
    commit: Option<String>,
    /// Next version on main after the cut (skips the prompt).
    #[arg(long, value_name = "major|minor|patch|X.Y.Z")]
    next: Option<NextVersion>,
    /// File with the release notes of the cut version (skips the editor).
    #[arg(long, value_name = "file")]
    release_notes: Option<Utf8PathBuf>,
}

/// A bump kind or an explicit version.
#[derive(Clone)]
enum NextVersion {
    Bump(Bump),
    Version(Version),
}

impl std::str::FromStr for NextVersion {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "major" => Ok(Self::Bump(Bump::Major)),
            "minor" => Ok(Self::Bump(Bump::Minor)),
            "patch" => Ok(Self::Bump(Bump::Patch)),
            _ => Version::parse(s)
                .map(Self::Version)
                .with_context(|| format!("expected major, minor, patch or a version: {s}")),
        }
    }
}

/// Cuts a `release/0.X` branch at the given commit (defaults to `origin/main`,
/// which is fetched first) and commits the Linux metainfo release entry on it.
///
/// The ARB files at the commit must pass `validate-l10n` before anything is
/// created.
///
/// The release notes for the stores are committed on the release branch as
/// well, unless the commit already has them. They come from
/// `--release-notes` or the git editor.
///
/// The version bump is committed on a `merge-release/0.X` branch that merges
/// the release branch back into main via a PR, asking whether the next version
/// is a major, minor or patch increment or a custom version. Store builds are
/// then published from the release branch, while `main` continues to produce
/// internal builds under the next version.
pub(crate) fn run(args: CutArgs) -> Result<()> {
    let repo_root = workspace_root();
    let shell = Shell::new()?;
    shell.change_dir(repo_root.as_std_path());

    let branch = cmd!(shell, "git rev-parse --abbrev-ref HEAD").read()?;
    ensure!(
        branch.trim() == "main",
        "cut-release must be run on main (currently on: {})",
        branch.trim()
    );
    let status = cmd!(shell, "git status --porcelain").read()?;
    ensure!(
        status.trim().is_empty(),
        "cut-release requires a clean working tree"
    );

    // The cut is anchored on origin/main, so unpushed local commits stay out of
    // the release and a stale local main cannot silently drop merged work.
    cmd!(shell, "git fetch origin main").run()?;

    let commit = args.commit.as_deref().unwrap_or("origin/main");
    let spec = format!("{commit}^{{commit}}");
    let commit = cmd!(shell, "git rev-parse --verify --quiet {spec}")
        .read()
        .with_context(|| format!("{commit} is not a commit"))?;
    let commit = commit.trim().to_owned();
    cmd!(shell, "git merge-base --is-ancestor {commit} origin/main")
        .quiet()
        .run()
        .with_context(|| format!("{commit} is not on origin/main"))?;

    let current = version_at_commit(&shell, "origin/main")?;
    let at_commit = version_at_commit(&shell, &commit)?;
    ensure!(
        at_commit == current,
        "version at {commit} is {at_commit}, but origin/main is at {current}; \
         the commit must be from the current release cycle"
    );

    let release_branch = format!("release/{}.{}", current.major, current.minor);
    // ls-remote rather than the remote-tracking ref, which the fetch above
    // only updates for main.
    let release_head = format!("refs/heads/{release_branch}");
    let existing = cmd!(shell, "git ls-remote --heads origin {release_head}").read()?;
    ensure!(
        existing.trim().is_empty(),
        "{release_branch} already exists on origin"
    );
    check_l10n(&shell, &commit)?;

    let next = match args.next {
        Some(NextVersion::Bump(bump)) => bump_version::increment(&current, bump),
        Some(NextVersion::Version(version)) => version,
        None => prompt_next(&release_branch, &current)?,
    };
    ensure!(
        next > current,
        "next version {next} must be greater than {current}"
    );
    let notes = release_notes_to_commit(&shell, &commit, &current, args.release_notes.as_deref())?;

    cmd!(shell, "git branch {release_branch} {commit}").run()?;
    println!("Created branch {release_branch} at {commit}");

    cmd!(shell, "git switch {release_branch}").run()?;
    if let Some(notes) = notes {
        let path = release_notes::path(&current);
        let file = repo_root.join(&path);
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir).with_context(|| format!("Failed to create {dir}"))?;
        }
        fs::write(&file, format!("{notes}\n"))
            .with_context(|| format!("Failed to write {file}"))?;
        cmd!(shell, "git add {path}").run()?;
        let message = format!("chore: add the {current} release notes");
        cmd!(shell, "git commit --message {message}").run()?;
    }
    if add_metainfo_release(&current, Utc::now().date_naive())? {
        let message = format!("chore: add {current} to the Linux metainfo");
        cmd!(shell, "git commit --all --message {message}").run()?;
    }

    // The version bump lands via a PR that merges the release branch back into
    // main. The bump commit sits on top of the release branch tip, merging the
    // PR makes the release branch an ancestor of main.
    let merge_branch = format!("merge-{release_branch}");
    cmd!(shell, "git switch --create {merge_branch} {release_branch}").run()?;
    println!("Bumping version {current} -> {next}");
    bump_version::set_version(&next)?;

    // Sync the workspace members' entries in Cargo.lock
    cmd!(shell, "cargo update --workspace --offline").run()?;
    let message = format!("chore: bump version to {next}");
    cmd!(shell, "git commit --all --message {message}").run()?;

    let title = format!("chore: merge {release_branch} back into main, bump to {next}");
    println!();
    println!("Cut {release_branch} ({current}); {merge_branch} merges it back into");
    println!("main and bumps main to {next}.");
    println!("Next steps:");
    println!("  git push origin {release_branch}");
    println!("  git push -u origin {merge_branch}");
    println!("  gh pr create --title {title:?}");
    println!("Merge the PR with a merge commit (not squash) so {release_branch}");
    println!("becomes an ancestor of main. Merge hotfixes on {release_branch} back");
    println!("the same way (-X ours keeps main's own version numbers on conflict).");
    Ok(())
}

/// Runs `validate-l10n` on the ARB files at the commit to cut.
fn check_l10n(shell: &Shell, commit: &str) -> Result<()> {
    cmd!(shell, "git switch --quiet --detach {commit}").run()?;
    let checked = validate_l10n::run(ValidateArgs::default());
    cmd!(shell, "git switch --quiet main").run()?;
    checked.with_context(|| {
        format!("the l10n checks fail at {commit}, fix the ARB files on main and cut again")
    })
}

/// Returns the release notes of the version to commit on the release branch,
/// or None when the commit already has them.
fn release_notes_to_commit(
    shell: &Shell,
    commit: &str,
    version: &Version,
    file: Option<&Utf8Path>,
) -> Result<Option<String>> {
    if let Some(notes) = release_notes::at_revision(shell, commit, version)? {
        let path = release_notes::path(version);
        ensure!(
            file.is_none(),
            "{path} already exists at {commit}; edit it on main instead of passing --release-notes"
        );
        println!("Release notes of {version} from main:\n{notes}\n");
        return Ok(None);
    }

    let notes = match file {
        Some(file) => {
            let notes =
                fs::read_to_string(file).with_context(|| format!("Failed to read {file}"))?;
            release_notes::check(&notes)
                .with_context(|| format!("invalid release notes in {file}"))?;
            notes.trim().to_owned()
        }
        None => release_notes::write_in_editor(shell, version)?,
    };
    Ok(Some(notes))
}

/// Asks which version main should carry after the cut, suggesting the next
/// major, minor and patch versions and accepting a custom version. Defaults
/// to minor.
fn prompt_next(release_branch: &str, current: &Version) -> Result<Version> {
    let stdin = std::io::stdin();
    if !stdin.is_terminal() {
        bail!("stdin is not a terminal; pass --next <major|minor|patch|X.Y.Z>");
    }

    let choices = [
        ("major", Bump::Major),
        ("minor", Bump::Minor),
        ("patch", Bump::Patch),
    ];

    println!("Cutting {release_branch} ({current}). Next version on main:");
    for (i, (name, bump)) in choices.iter().enumerate() {
        let next = bump_version::increment(current, *bump);
        println!("  {}) {next} ({name})", i + 1);
    }
    println!("or enter a custom version.");

    let mut lines = stdin.lock().lines();
    loop {
        print!("Choice [minor]: ");
        std::io::stdout().flush()?;
        let line = lines.next().context("stdin closed")??;
        let input = line.trim();
        if input.is_empty() {
            return Ok(bump_version::increment(current, Bump::Minor));
        }
        let choice = choices
            .iter()
            .enumerate()
            .find(|(i, (name, _))| input == (i + 1).to_string() || input == *name);
        if let Some((_, (_, bump))) = choice {
            return Ok(bump_version::increment(current, *bump));
        }
        match Version::parse(input) {
            Ok(version) if version > *current => return Ok(version),
            Ok(version) => println!("{version} is not greater than {current}"),
            Err(_) => println!("Invalid choice: {input}"),
        }
    }
}

/// Reads the workspace version at the given commit. All workspace members
/// share the same version, so any member's manifest works.
pub(crate) fn version_at_commit(shell: &Shell, commit: &str) -> Result<Version> {
    let spec = format!("{commit}:common/Cargo.toml");
    let manifest = cmd!(shell, "git show {spec}")
        .read()
        .with_context(|| format!("failed to read common/Cargo.toml at {commit}"))?;
    let version = manifest
        .lines()
        .find_map(|line| line.strip_prefix("version = \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .with_context(|| format!("no version found in common/Cargo.toml at {commit}"))?;
    Version::parse(version).with_context(|| format!("invalid version at {commit}: {version}"))
}

/// Adds a release entry for the version to the Linux metainfo.
///
/// The entry is inserted first in `<releases>` and describes the release with
/// its release notes from the working tree. Returns false and leaves the file
/// unchanged if the version already has an entry.
fn add_metainfo_release(version: &Version, date: NaiveDate) -> Result<bool> {
    let path = workspace_root().join("app/linux/ms.air.Air.metainfo.xml");
    let content = fs::read_to_string(&path).with_context(|| format!("Failed to read {}", path))?;

    if content.contains(&format!("version=\"{version}\"")) {
        println!("Metainfo already has a release entry for {version}");
        return Ok(false);
    }

    let notes_path = workspace_root().join(release_notes::path(version));
    let notes = fs::read_to_string(&notes_path)
        .with_context(|| format!("Failed to read {}", notes_path))?;
    let description = release_notes::metainfo_description(&notes);

    let mut updated = String::with_capacity(content.len() + description.len() + 128);
    let mut inserted = false;
    for line in content.split_inclusive('\n') {
        updated.push_str(line);
        if !inserted && line.trim_end() == "  <releases>" {
            updated.push_str(&format!(
                "    <release version=\"{version}\" date=\"{date}\">\n\
                 {description}    </release>\n"
            ));
            inserted = true;
        }
    }
    ensure!(inserted, "Could not locate <releases> in {}", path);

    fs::write(&path, updated).with_context(|| format!("Failed to write {}", path))?;
    println!("Added {version} ({date}) to the Linux metainfo");
    Ok(true)
}
