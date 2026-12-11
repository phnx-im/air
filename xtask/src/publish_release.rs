// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{fs, io::IsTerminal};

use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, Days, NaiveTime, Utc};
use clap::ValueEnum;
use semver::Version;
use xshell::{Shell, cmd};

use crate::{
    candidate::{self, SUGGESTED_BUILDS, confirm},
    cut_release::version_at_commit,
    tag_release::release_commit,
    util::workspace_root,
    version_expirations::{EXPIRATIONS_FILE, Scheduled, schedule_expiry},
};

/// Submit runs to read for the suggestions, one per store and build.
const SUBMIT_RUNS: usize = 30;

#[derive(clap::Args)]
pub(crate) struct PublishArgs {
    /// Release branch of the build (skips the prompt).
    #[arg(long, value_name = "release/X.Y")]
    branch: Option<String>,
    /// Build number of the approved release candidate (skips the prompt).
    #[arg(long, value_name = "number")]
    build: Option<u64>,
    /// Platforms to publish the build on.
    #[arg(long, value_enum, value_delimiter = ',', default_values_t = Platform::ALL)]
    platform: Vec<Platform>,
    /// Days until client versions below the release line of the build expire.
    #[arg(long, value_name = "days", default_value = "20")]
    expire_in_days: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum Platform {
    Ios,
    Macos,
    Linux,
    Windows,
    Android,
}

impl Platform {
    /// Dispatch order. Linux tags the release, and Google Play is done by
    /// hand.
    const ALL: [Self; 5] = [
        Self::Ios,
        Self::Macos,
        Self::Linux,
        Self::Windows,
        Self::Android,
    ];

    /// Where the build goes live, as listed before dispatching.
    fn destination(self) -> &'static str {
        match self {
            Self::Ios => "the App Store (iOS)",
            Self::Macos => "the App Store (macOS)",
            Self::Linux => "the stable Linux repositories, with the release tag",
            Self::Windows => "the stable Windows direct download on packages.air.ms",
            Self::Android => {
                "the Android APK page on packages.air.ms, and Google Play by hand in \
                 the Play Console"
            }
        }
    }

    /// The `platform` input of `app-store-publish.yml`, for the Apple
    /// platforms.
    fn app_store_input(self) -> Option<&'static str> {
        match self {
            Self::Ios => Some("platform=ios"),
            Self::Macos => Some("platform=macos"),
            Self::Linux | Self::Windows | Self::Android => None,
        }
    }
}

/// Publishes an approved release candidate to all users.
///
/// Dispatches `app-store-publish.yml` once per Apple platform,
/// `linux-promote.yml` for Linux, `windows-promote.yml` for the Windows
/// direct download and `android-foss-promote.yml` for the APK without FCM,
/// all on the release branch of the build. Google Play holds an
/// approved release through managed publishing, which has no API. Android also
/// gets a pointer to the Play Console.
///
/// It also lets client versions below the release line of the build expire
/// in `--expire-in-days` days. The entry reaches the server through a PR from
/// the `expire-below/X.Y.0` branch, which this command commits without
/// touching the working tree. An entry on origin/main or on that branch keeps
/// its date, as after publishing an earlier build of the release line.
///
/// Without `--branch` and `--build`, it suggests the newest release branches
/// on origin and the builds submitted from the chosen branch, and asks before
/// dispatching.
pub(crate) fn run(args: PublishArgs) -> Result<()> {
    let shell = Shell::new()?;
    shell.change_dir(workspace_root().as_std_path());
    let platforms = candidate::in_order(&Platform::ALL, &args.platform);

    let prompted = args.branch.is_none() || args.build.is_none();
    if prompted && !std::io::stdin().is_terminal() {
        bail!("stdin is not a terminal; pass --branch <release/X.Y> and --build <number>");
    }

    let branch = candidate::choose_branch(&shell, args.branch)?;
    let build = match args.build {
        Some(build) => build,
        None => prompt_build(&shell, &branch)?,
    };

    // The fetch makes the commit of the build available. Unlike `submit-release`, we
    // read nothing from the tip, which may be a newer hotfix version by now.
    candidate::fetch_branch(&shell, &branch)?;
    let commit = release_commit(&shell, build, Some(&branch))?;
    let version = version_at_commit(&shell, &commit)?;
    let expiry = plan_expiry(&shell, &version, args.expire_in_days)?;

    println!("Build {build} ({version}) of {branch} goes live on:");
    for platform in &platforms {
        println!("  {}", platform.destination());
    }
    expiry.describe();
    if prompted && !confirm("Publish?")? {
        bail!("aborted");
    }

    for platform in &platforms {
        dispatch(&shell, *platform, &branch, build, &version)?;
    }
    let expiry_branch = expiry.commit(&shell)?;
    print_follow_up(&platforms, expiry_branch.as_deref());
    Ok(())
}

/// When client versions below the release line of a build stop being
/// accepted.
struct Expiry {
    older_than: Version,
    expires_on: DateTime<Utc>,
    /// How the entry gets to origin/main, if it is not there yet.
    change: Option<ExpiryChange>,
}

/// An entry that origin/main does not have yet.
#[derive(Debug, PartialEq)]
enum ExpiryChange {
    /// The branch of an earlier run has it, which started the clock first.
    EarlierRun,
    /// The expirations file with the new entry, to commit on top of the
    /// origin/main commit `base`.
    New { base: String, contents: String },
}

/// Plans the expiry of the release line of `version` in `days` days.
fn plan_expiry(shell: &Shell, version: &Version, days: u16) -> Result<Expiry> {
    let base = candidate::fetch_branch(shell, "main")?;
    let older_than = Version::new(version.major, version.minor, 0);
    let expires_on = (Utc::now() + Days::new(days.into()))
        .date_naive()
        .and_time(NaiveTime::MIN)
        .and_utc();
    plan_expiry_at(shell, base, older_than, expires_on)
}

/// Plans the expiry of client versions below `older_than` at `expires_on`, on
/// top of the origin/main commit `base`.
///
/// An entry on `base` or on the branch of an earlier run keeps its date.
fn plan_expiry_at(
    shell: &Shell,
    base: String,
    older_than: Version,
    expires_on: DateTime<Utc>,
) -> Result<Expiry> {
    let on_main = read_expirations(shell, &base)?;
    let contents = match schedule_expiry(&on_main, &older_than, expires_on)? {
        Scheduled::Existing(existing) => {
            return Ok(Expiry {
                older_than,
                expires_on: existing,
                change: None,
            });
        }
        Scheduled::Added(contents) => contents,
    };

    let branch = expiry_branch(&older_than);
    let head = format!("refs/heads/{branch}");
    let exists = cmd!(shell, "git show-ref --verify --quiet {head}")
        .ignore_status()
        .output()?
        .status
        .success();
    if !exists {
        let change = ExpiryChange::New { base, contents };
        return Ok(Expiry {
            older_than,
            expires_on,
            change: Some(change),
        });
    }
    let on_branch = read_expirations(shell, &head)?;
    let Scheduled::Existing(existing) = schedule_expiry(&on_branch, &older_than, expires_on)?
    else {
        bail!(
            "{branch} has no entry for {older_than}. Delete it with `git branch -D {branch}` \
             and run again."
        );
    };
    Ok(Expiry {
        older_than,
        expires_on: existing,
        change: Some(ExpiryChange::EarlierRun),
    })
}

fn read_expirations(shell: &Shell, revision: &str) -> Result<String> {
    let spec = format!("{revision}:{EXPIRATIONS_FILE}");
    cmd!(shell, "git show {spec}")
        .read()
        .with_context(|| format!("failed to read {EXPIRATIONS_FILE} at {revision}"))
}

fn expiry_branch(older_than: &Version) -> String {
    format!("expire-below/{older_than}")
}

impl Expiry {
    fn describe(&self) {
        let older_than = &self.older_than;
        let expires_on = self.expires_on.format("%Y-%m-%d %H:%M UTC");
        let branch = expiry_branch(older_than);
        match &self.change {
            None => println!("Client versions below {older_than} already expire on {expires_on}."),
            Some(ExpiryChange::EarlierRun) => println!(
                "Client versions below {older_than} expire on {expires_on}, through {branch} \
                 from an earlier run."
            ),
            Some(ExpiryChange::New { .. }) => println!(
                "Client versions below {older_than} expire on {expires_on}, through {branch}."
            ),
        }
    }

    /// Commits a new entry on top of origin/main and returns the branch that
    /// points at the entry.
    ///
    /// Returns `None` if origin/main already has an entry, and the branch of an
    /// earlier run as it is.
    fn commit(&self, shell: &Shell) -> Result<Option<String>> {
        let branch = expiry_branch(&self.older_than);
        let (base, contents) = match &self.change {
            None => return Ok(None),
            Some(ExpiryChange::EarlierRun) => return Ok(Some(branch)),
            Some(ExpiryChange::New { base, contents }) => (base, contents),
        };
        let message = format!(
            "chore: expire client versions below {} on {}",
            self.older_than,
            self.expires_on.format("%Y-%m-%d")
        );
        let commit = commit_file(shell, base, contents, &message)?;
        cmd!(shell, "git branch {branch} {commit}").run()?;
        Ok(Some(branch))
    }
}

/// Commits `contents` as the expirations file on top of `parent` and returns
/// the commit.
///
/// A scratch index builds the tree, which leaves the working tree, the index
/// and the current branch as they are.
fn commit_file(shell: &Shell, parent: &str, contents: &str, message: &str) -> Result<String> {
    let blob = cmd!(shell, "git hash-object -w --stdin")
        .stdin(contents)
        .read()?;
    let index = cmd!(
        shell,
        "git rev-parse --path-format=absolute --git-path xtask-expiry-index"
    )
    .read()?;
    let tree = write_tree(shell, &index, parent, &blob);
    let removed = fs::remove_file(&index);
    let tree = tree?;
    removed.with_context(|| format!("failed to remove {index}"))?;
    let commit = cmd!(shell, "git commit-tree {tree} -p {parent} -m {message}").read()?;
    Ok(commit)
}

fn write_tree(shell: &Shell, index: &str, parent: &str, blob: &str) -> Result<String> {
    let _index = shell.push_env("GIT_INDEX_FILE", index);
    cmd!(shell, "git read-tree {parent}").run()?;
    let cacheinfo = format!("100644,{blob},{EXPIRATIONS_FILE}");
    cmd!(shell, "git update-index --cacheinfo {cacheinfo}").run()?;
    Ok(cmd!(shell, "git write-tree").read()?)
}

fn dispatch(
    shell: &Shell,
    platform: Platform,
    branch: &str,
    build: u64,
    version: &Version,
) -> Result<()> {
    if let Some(platform_field) = platform.app_store_input() {
        let workflow = "app-store-publish.yml";
        let build_field = format!("build={build}");
        cmd!(
            shell,
            "gh workflow run {workflow} --ref {branch} -f {platform_field} -f {build_field}"
        )
        .run()?;
    } else {
        let workflow = match platform {
            Platform::Linux => "linux-promote.yml",
            Platform::Windows => "windows-promote.yml",
            Platform::Android => "android-foss-promote.yml",
            Platform::Ios | Platform::Macos => unreachable!("dispatched above"),
        };
        let version_field = format!("version={version}-{build}");
        cmd!(
            shell,
            "gh workflow run {workflow} --ref {branch} -f {version_field}"
        )
        .run()?;
    }
    Ok(())
}

fn print_follow_up(platforms: &[Platform], expiry_branch: Option<&str>) {
    let mut app_store_runs = 0;
    for platform in platforms {
        if platform.app_store_input().is_some() {
            app_store_runs += 1;
        }
    }
    println!("Dispatched. Follow the runs with:");
    if app_store_runs > 0 {
        println!("  gh run list --workflow app-store-publish.yml --limit {app_store_runs}");
    }
    if platforms.contains(&Platform::Linux) {
        println!("  gh run list --workflow linux-promote.yml --limit 1");
    }
    if platforms.contains(&Platform::Windows) {
        println!("  gh run list --workflow windows-promote.yml --limit 1");
    }
    if platforms.contains(&Platform::Android) {
        println!("  gh run list --workflow android-foss-promote.yml --limit 1");
        println!("Google Play: publish the approved release in the Play Console,");
        println!("under Publishing overview > Changes ready to publish.");
    }
    if let Some(branch) = expiry_branch {
        println!("Merge the expiry into main, which deploys it with the server:");
        println!("  git push origin {branch}");
        println!("  gh pr create --base main --head {branch} --fill");
    }
}

/// Asks for the build number, suggesting the builds submitted from the branch.
fn prompt_build(shell: &Shell, branch: &str) -> Result<u64> {
    let endpoint = format!(
        "repos/{{owner}}/{{repo}}/actions/workflows/app-submit.yml/runs\
         ?branch={branch}&per_page={SUBMIT_RUNS}"
    );
    let jq = ".workflow_runs[] | [.display_title, .conclusion // .status, .created_at[0:10]] \
              | @tsv";
    let runs = cmd!(shell, "gh api {endpoint} --jq {jq}").read()?;
    let builds = submitted_builds(&runs);
    ensure!(
        !builds.is_empty(),
        "{branch} has no submitted builds; pass --build <number>"
    );

    println!("Builds submitted from {branch}:");
    let mut numbers = Vec::new();
    for (i, build) in builds.iter().enumerate() {
        let mut stores = Vec::new();
        for (store, outcome) in &build.stores {
            stores.push(format!("{store} {outcome}"));
        }
        println!(
            "  {}) {}  {}  {}",
            i + 1,
            build.build,
            build.date,
            stores.join(", ")
        );
        numbers.push(build.build);
    }

    candidate::read_build(&numbers, Some(builds[0].build))
}

/// A build sent for review, as one line of the suggestion list.
#[derive(Debug, PartialEq)]
struct SubmittedBuild {
    build: u64,
    /// Date of the newest submission.
    date: String,
    /// Each store and the outcome of its newest submission.
    stores: Vec<(String, String)>,
}

/// Groups tab-separated lines of run title, outcome and date by build.
///
/// The lines come newest first, as the API lists them, and the builds keep
/// that order.
fn submitted_builds(runs: &str) -> Vec<SubmittedBuild> {
    let mut builds: Vec<SubmittedBuild> = Vec::new();
    for line in runs.lines() {
        let mut fields = line.split('\t');
        let (Some(title), Some(outcome), Some(date)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let Some((store, build)) = parse_submit_title(title) else {
            continue;
        };
        let entry = (store.to_owned(), outcome.to_owned());
        match builds.iter_mut().find(|known| known.build == build) {
            Some(known) => {
                let seen = known
                    .stores
                    .iter()
                    .any(|(known_store, _)| known_store == store);
                if !seen {
                    known.stores.push(entry);
                }
            }
            None => builds.push(SubmittedBuild {
                build,
                date: date.to_owned(),
                stores: vec![entry],
            }),
        }
    }
    builds.truncate(SUGGESTED_BUILDS);
    builds
}

/// Reads store and build from the run title of `app-submit.yml`, such as
/// "Submit ios build 1567 for review".
fn parse_submit_title(title: &str) -> Option<(&str, u64)> {
    let (store, rest) = title.strip_prefix("Submit ")?.split_once(" build ")?;
    let build = rest.strip_suffix(" for review")?.parse().ok()?;
    Some((store, build))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(clap::Parser)]
    struct Cli {
        #[command(flatten)]
        args: PublishArgs,
    }

    fn parse_platforms(args: &[&str]) -> Vec<Platform> {
        use clap::Parser;
        let cli =
            Cli::try_parse_from(std::iter::once("publish-release").chain(args.iter().copied()))
                .expect("valid arguments");
        candidate::in_order(&Platform::ALL, &cli.args.platform)
    }

    const NO_ENTRIES: &str = "application:\n  version_expirations: []\n";

    fn time(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    fn expiry(change: Option<ExpiryChange>) -> Expiry {
        Expiry {
            older_than: Version::new(0, 28, 0),
            expires_on: time("2027-01-01T00:00:00Z"),
            change,
        }
    }

    /// A repository whose only commit has `expirations` as the expirations
    /// file, and that commit.
    fn repo(expirations: &str) -> (tempfile::TempDir, Shell, String) {
        let dir = tempfile::tempdir().unwrap();
        let shell = Shell::new().unwrap();
        shell.change_dir(dir.path());
        // Commit signing or hooks in the git configuration of the person
        // running the test would break the commits. Without it, git needs an
        // identity in the repository config.
        shell.set_var("GIT_CONFIG_GLOBAL", "/dev/null");
        shell.set_var("GIT_CONFIG_NOSYSTEM", "1");
        let name = "Jane Doe";
        cmd!(shell, "git init --quiet --initial-branch main")
            .run()
            .unwrap();
        cmd!(shell, "git config user.name {name}").run().unwrap();
        cmd!(shell, "git config user.email jane@example.org")
            .run()
            .unwrap();

        shell.write_file("README", "readme\n").unwrap();
        shell.write_file(EXPIRATIONS_FILE, expirations).unwrap();
        cmd!(shell, "git add .").run().unwrap();
        cmd!(shell, "git commit --quiet --message init")
            .run()
            .unwrap();
        let base = cmd!(shell, "git rev-parse HEAD").read().unwrap();
        (dir, shell, base)
    }

    #[test]
    fn expiry_without_change_commits_nothing() {
        let shell = Shell::new().unwrap();
        assert_eq!(expiry(None).commit(&shell).unwrap(), None);
    }

    #[test]
    fn expiry_commit_leaves_the_checkout_alone() {
        let (_dir, shell, base) = repo("old\n");
        // staged and unstaged work of the person running the command
        shell.write_file("README", "staged\n").unwrap();
        cmd!(shell, "git add README").run().unwrap();
        shell.write_file("README", "unstaged\n").unwrap();
        let read = |args: &[&str]| cmd!(shell, "git {args...}").read().unwrap();

        let change = ExpiryChange::New {
            base: base.clone(),
            contents: "new\n".to_owned(),
        };
        let branch = expiry(Some(change)).commit(&shell).unwrap();
        assert_eq!(branch.as_deref(), Some("expire-below/0.28.0"));
        let file_spec = format!("expire-below/0.28.0:{EXPIRATIONS_FILE}");
        assert_eq!(read(&["show", &file_spec]), "new");
        assert_eq!(read(&["show", "expire-below/0.28.0:README"]), "readme");
        assert_eq!(read(&["rev-parse", "expire-below/0.28.0^"]), base);
        assert_eq!(
            read(&["log", "-1", "--format=%s", "expire-below/0.28.0"]),
            "chore: expire client versions below 0.28.0 on 2027-01-01"
        );

        assert_eq!(read(&["rev-parse", "HEAD"]), base);
        assert_eq!(read(&["diff", "--cached", "--name-only"]), "README");
        assert_eq!(read(&["show", ":README"]), "staged");
        assert_eq!(shell.read_file("README").unwrap(), "unstaged\n");
        assert_eq!(shell.read_file(EXPIRATIONS_FILE).unwrap(), "old\n");
        assert!(!shell.path_exists(".git/xtask-expiry-index"));
    }

    #[test]
    fn entry_on_main_keeps_its_date() {
        let (_dir, shell, base) = repo(
            "application:\n  version_expirations:\n    \
             - older_than: \"0.28.0\"\n      expires_on: \"2026-12-24\"\n",
        );
        let older_than = Version::new(0, 28, 0);
        let expiry =
            plan_expiry_at(&shell, base, older_than, time("2027-01-01T00:00:00Z")).unwrap();
        assert_eq!(expiry.expires_on, time("2026-12-24T00:00:00Z"));
        assert_eq!(expiry.change, None);
        assert_eq!(expiry.commit(&shell).unwrap(), None);
    }

    #[test]
    fn rerun_keeps_the_branch_and_date_of_the_earlier_run() {
        let (_dir, shell, base) = repo(NO_ENTRIES);
        let older_than = Version::new(0, 28, 0);
        let first = plan_expiry_at(
            &shell,
            base.clone(),
            older_than.clone(),
            time("2027-01-01T00:00:00Z"),
        )
        .unwrap();
        assert_eq!(first.expires_on, time("2027-01-01T00:00:00Z"));
        let branch = first.commit(&shell).unwrap();
        assert_eq!(branch.as_deref(), Some("expire-below/0.28.0"));
        let tip = cmd!(shell, "git rev-parse expire-below/0.28.0")
            .read()
            .unwrap();

        let rerun = plan_expiry_at(&shell, base, older_than, time("2027-01-05T00:00:00Z")).unwrap();
        assert_eq!(rerun.expires_on, time("2027-01-01T00:00:00Z"));
        assert_eq!(rerun.change, Some(ExpiryChange::EarlierRun));
        assert_eq!(rerun.commit(&shell).unwrap(), branch);
        let rerun_tip = cmd!(shell, "git rev-parse expire-below/0.28.0")
            .read()
            .unwrap();
        assert_eq!(rerun_tip, tip);
    }

    #[test]
    fn branch_without_entry_is_an_error() {
        let (_dir, shell, base) = repo(NO_ENTRIES);
        cmd!(shell, "git branch expire-below/0.28.0").run().unwrap();
        let older_than = Version::new(0, 28, 0);
        let result = plan_expiry_at(&shell, base, older_than, time("2027-01-01T00:00:00Z"));
        let error = result.err().expect("the branch has no entry");
        assert!(
            error
                .to_string()
                .contains("git branch -D expire-below/0.28.0")
        );
    }

    #[test]
    fn all_platforms_by_default() {
        assert_eq!(parse_platforms(&[]), Platform::ALL);
    }

    #[test]
    fn platforms_are_deduplicated_in_dispatch_order() {
        assert_eq!(
            parse_platforms(&["--platform", "android,linux", "--platform", "ios,linux"]),
            [Platform::Ios, Platform::Linux, Platform::Android]
        );
    }

    #[test]
    fn only_apple_platforms_dispatch_the_app_store_workflow() {
        assert_eq!(Platform::Ios.app_store_input(), Some("platform=ios"));
        assert_eq!(Platform::Macos.app_store_input(), Some("platform=macos"));
        assert_eq!(Platform::Linux.app_store_input(), None);
        assert_eq!(Platform::Windows.app_store_input(), None);
        assert_eq!(Platform::Android.app_store_input(), None);
    }

    #[test]
    fn submit_title_gives_store_and_build() {
        assert_eq!(
            parse_submit_title("Submit ios build 1567 for review"),
            Some(("ios", 1567))
        );
        assert_eq!(parse_submit_title("Submit ios build 1567"), None);
        assert_eq!(parse_submit_title("Submit ios build x for review"), None);
        assert_eq!(parse_submit_title("Release app"), None);
    }

    #[test]
    fn submit_title_matches_the_run_name_of_the_workflow() {
        let path = workspace_root().join(".github/workflows/app-submit.yml");
        let workflow = std::fs::read_to_string(path).expect("app-submit.yml is readable");
        let run_name = workflow
            .lines()
            .find_map(|line| line.strip_prefix("run-name: "))
            .expect("app-submit.yml has a run-name");
        let title = run_name
            .replace("${{ inputs.platform }}", "ios")
            .replace("${{ inputs.build }}", "1567");
        assert_eq!(parse_submit_title(&title), Some(("ios", 1567)));
    }

    #[test]
    fn submitted_builds_group_stores_newest_first() {
        let runs = "\
Submit macos build 1570 for review\tin_progress\t2026-11-26
Submit ios build 1567 for review\tsuccess\t2026-11-25
Submit android build 1567 for review\tsuccess\t2026-11-25
Submit ios build 1567 for review\tfailure\t2026-11-24
Submit ios build 1560 for review\tsuccess\t2026-11-20
Release app\tsuccess\t2026-11-19
Submit ios build 1559 for review
";
        let entry = |store: &str, outcome: &str| (store.to_owned(), outcome.to_owned());
        assert_eq!(
            submitted_builds(runs),
            [
                SubmittedBuild {
                    build: 1570,
                    date: "2026-11-26".to_owned(),
                    stores: vec![entry("macos", "in_progress")],
                },
                SubmittedBuild {
                    build: 1567,
                    date: "2026-11-25".to_owned(),
                    stores: vec![entry("ios", "success"), entry("android", "success")],
                },
                SubmittedBuild {
                    build: 1560,
                    date: "2026-11-20".to_owned(),
                    stores: vec![entry("ios", "success")],
                },
            ]
        );
    }

    #[test]
    fn submitted_builds_are_limited() {
        let mut runs = String::new();
        for build in 0..10 {
            runs.push_str(&format!(
                "Submit ios build {build} for review\tsuccess\t2026-11-25\n"
            ));
        }
        assert_eq!(submitted_builds(&runs).len(), SUGGESTED_BUILDS);
    }
}
