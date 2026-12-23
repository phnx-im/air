// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Checks that every golden is recorded on each host OS.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};
use camino::Utf8Path;
use clap::Args;
use xshell::{Shell, cmd};

use crate::util::workspace_root;

const TEST_DIR: &str = "app/test/";
const PRODUCT_SHOTS_DIR: &str = "app/test/product_shots/";

#[derive(Args)]
pub(crate) struct CheckGoldensArgs {
    #[arg(long, default_value = "origin/main")]
    base: String,
}

pub(crate) fn run(args: CheckGoldensArgs) -> Result<()> {
    check(&workspace_root(), &args.base)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Host {
    Linux,
    Macos,
    Windows,
}

impl Host {
    const ALL: [Self; 3] = [Self::Linux, Self::Macos, Self::Windows];

    fn suffix(self) -> &'static str {
        match self {
            Self::Linux => "linux",
            Self::Macos => "macos",
            Self::Windows => "windows",
        }
    }

    fn from_suffix(suffix: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|host| host.suffix() == suffix)
    }
}

fn check(root: &Utf8Path, base: &str) -> Result<()> {
    let shell = Shell::new()?;
    shell.change_dir(root);

    let listed = cmd!(
        shell,
        "git ls-files -z --cached --others --exclude-standard -- {TEST_DIR}"
    )
    .quiet()
    .read()
    .context("Failed to list the files in the test dir")?;
    let mut existing = Vec::new();
    for path in split_nul(&listed) {
        if root.join(path).exists() {
            existing.push(path);
        }
    }

    let merge_base = cmd!(shell, "git merge-base {base} HEAD")
        .quiet()
        .read()
        .with_context(|| {
            format!("Failed to find the merge base of {base} and HEAD, fetch {base} or pass --base")
        })?;
    let name_status = cmd!(
        shell,
        "git diff --name-status --no-renames -z {merge_base} -- {TEST_DIR}"
    )
    .quiet()
    .read()
    .with_context(|| format!("Failed to diff the test dir against {base}"))?;

    let problems = find_problems(&existing, &changed_paths(&name_status)?);
    ensure!(
        problems.is_empty(),
        "Goldens out of sync across hosts:\n  {}\nRun the Update Goldens workflow on this \
         branch with `just update-goldens-ci`",
        problems.join("\n  ")
    );
    println!("Goldens are in sync across hosts");
    Ok(())
}

fn find_problems(existing: &[&str], changed: &[&str]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut incomplete = BTreeSet::new();
    for (name, hosts) in group_by_golden(existing) {
        let missing = absent_hosts(&hosts);
        if !missing.is_empty() {
            problems.push(format!("{name}: missing {missing}"));
            incomplete.insert(name);
        }
    }
    for (name, hosts) in group_by_golden(changed) {
        // A missing host is already reported above.
        if !hosts.contains(&Host::Linux) || incomplete.contains(name) {
            continue;
        }
        let unchanged = absent_hosts(&hosts);
        if !unchanged.is_empty() {
            problems.push(format!("{name}: .linux.png changed without {unchanged}"));
        }
    }
    problems
}

fn group_by_golden<'a>(paths: &[&'a str]) -> BTreeMap<&'a str, BTreeSet<Host>> {
    let mut goldens: BTreeMap<&str, BTreeSet<Host>> = BTreeMap::new();
    for path in paths {
        if let Some((name, host)) = parse_golden(path) {
            goldens.entry(name).or_default().insert(host);
        }
    }
    goldens
}

fn absent_hosts(hosts: &BTreeSet<Host>) -> String {
    let mut absent = Vec::new();
    for host in Host::ALL {
        if !hosts.contains(&host) {
            absent.push(format!(".{}.png", host.suffix()));
        }
    }
    absent.join(", ")
}

fn parse_golden(path: &str) -> Option<(&str, Host)> {
    if !path.starts_with(TEST_DIR) || path.starts_with(PRODUCT_SHOTS_DIR) {
        return None;
    }
    if !path.contains("/goldens/") {
        return None;
    }
    let (name, suffix) = path.strip_suffix(".png")?.rsplit_once('.')?;
    Some((name, Host::from_suffix(suffix)?))
}

fn changed_paths(name_status: &str) -> Result<Vec<&str>> {
    let mut fields = split_nul(name_status);
    let mut changed = Vec::new();
    while let Some(status) = fields.next() {
        let path = fields
            .next()
            .with_context(|| format!("No path after status {status} in the git diff output"))?;
        if status != "D" {
            changed.push(path);
        }
    }
    Ok(changed)
}

fn split_nul(output: &str) -> impl Iterator<Item = &str> {
    output.split('\0').filter(|field| !field.is_empty())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use camino::Utf8PathBuf;

    use super::*;

    const CHAT: [&str; 3] = [
        "app/test/chat/goldens/chat.linux.png",
        "app/test/chat/goldens/chat.macos.png",
        "app/test/chat/goldens/chat.windows.png",
    ];

    #[test]
    fn complete_goldens_pass() {
        assert!(find_problems(&CHAT, &[]).is_empty());
    }

    #[test]
    fn golden_without_a_host_is_reported() {
        let existing = [CHAT[0], CHAT[1], "app/test/qr/goldens/qr.linux.png"];
        assert_eq!(
            find_problems(&existing, &[]),
            [
                "app/test/chat/goldens/chat: missing .windows.png",
                "app/test/qr/goldens/qr: missing .macos.png, .windows.png",
            ]
        );
    }

    #[test]
    fn depicted_platform_is_part_of_the_name() {
        let existing = [
            "app/test/update/goldens/update.android.linux.png",
            "app/test/update/goldens/update.android.macos.png",
            "app/test/update/goldens/update.android.windows.png",
            "app/test/update/goldens/update.ios.linux.png",
        ];
        assert_eq!(
            find_problems(&existing, &[]),
            ["app/test/update/goldens/update.ios: missing .macos.png, .windows.png"]
        );
    }

    #[test]
    fn other_files_are_ignored() {
        let existing = [
            "app/test/product_shots/goldens/chat_list.linux.png",
            "app/test/chat/images/avatar.linux.png",
            "app/test/chat/goldens/chat.png",
            "app/lib/goldens/chat.linux.png",
        ];
        assert!(find_problems(&existing, &existing).is_empty());
    }

    #[test]
    fn linux_change_without_the_other_hosts_is_reported() {
        assert_eq!(
            find_problems(&CHAT, &[CHAT[0], CHAT[1]]),
            ["app/test/chat/goldens/chat: .linux.png changed without .windows.png"]
        );
    }

    #[test]
    fn change_on_every_host_passes() {
        assert!(find_problems(&CHAT, &CHAT).is_empty());
    }

    #[test]
    fn change_without_linux_passes() {
        assert!(find_problems(&CHAT, &[CHAT[1]]).is_empty());
    }

    #[test]
    fn new_linux_only_golden_is_reported_once() {
        let qr = "app/test/qr/goldens/qr.linux.png";
        assert_eq!(
            find_problems(&[qr], &[qr]),
            ["app/test/qr/goldens/qr: missing .macos.png, .windows.png"]
        );
    }

    #[test]
    fn deleted_paths_are_not_changes() {
        let name_status = "M\0a.linux.png\0D\0b.linux.png\0A\0c.linux.png\0";
        assert_eq!(
            changed_paths(name_status).unwrap(),
            ["a.linux.png", "c.linux.png"]
        );
    }

    #[test]
    fn status_without_path_fails() {
        assert!(changed_paths("M\0a.linux.png\0M\0").is_err());
    }

    fn git(root: &Utf8Path, args: &[&str]) -> String {
        let shell = Shell::new().unwrap();
        shell.change_dir(root);
        cmd!(
            shell,
            "git -c user.name=Test -c user.email=test@example.com -c commit.gpgsign=false {args...}"
        )
        .quiet()
        .read()
        .unwrap()
    }

    fn write(root: &Utf8Path, path: &str, content: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    #[test]
    fn check_compares_the_working_tree_with_the_merge_base() {
        let dir = tempfile::tempdir().unwrap();
        let root = Utf8PathBuf::try_from(dir.path().to_path_buf()).unwrap();
        git(&root, &["init", "--quiet"]);
        for path in CHAT {
            write(&root, path, "v1");
        }
        git(&root, &["add", "--all"]);
        git(&root, &["commit", "--quiet", "--message", "base"]);
        let base = git(&root, &["rev-parse", "HEAD"]);
        check(&root, &base).unwrap();

        write(&root, CHAT[0], "v2");
        git(&root, &["commit", "--quiet", "--all", "--message", "linux"]);
        let error = check(&root, &base).unwrap_err().to_string();
        assert!(error.contains("chat: .linux.png changed without .macos.png, .windows.png"));

        write(&root, CHAT[1], "v2");
        write(&root, CHAT[2], "v2");
        check(&root, &base).unwrap();

        fs::remove_file(root.join(CHAT[2])).unwrap();
        let error = check(&root, &base).unwrap_err().to_string();
        assert!(error.contains("chat: missing .windows.png"));
    }
}
