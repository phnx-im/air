// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Checks that an APK contains no Firebase or Google Play Services classes.

use std::{collections::BTreeSet, fs, sync::LazyLock};

use anyhow::{Context, Result, bail, ensure};
use camino::Utf8PathBuf;
use clap::Args;
use regex::{Regex, bytes};
use xshell::{Shell, cmd};

// Type descriptors in the dex, e.g. "Lcom/google/firebase/FirebaseApp"
static DEX_CLASS: LazyLock<bytes::Regex> = LazyLock::new(|| {
    bytes::Regex::new(r"Lcom/google/(?:firebase|android/gms)/[A-Za-z0-9_/$]*").unwrap()
});

// Class lines of an R8 mapping, member lines are indented
static MAPPING_CLASS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^com\.google\.(?:firebase|android\.gms)\.[A-Za-z0-9_.$]*").unwrap()
});

#[derive(Args)]
pub(crate) struct CheckApkFossArgs {
    /// APK to check.
    apk: Utf8PathBuf,

    /// R8 mapping of the build. R8 renames classes in the dex, the mapping
    /// has their original names. Without it, only the dex is checked.
    #[arg(long)]
    mapping: Option<Utf8PathBuf>,
}

pub(crate) fn run(args: CheckApkFossArgs) -> Result<()> {
    let apk = &args.apk;
    ensure!(apk.is_file(), "{apk} does not exist");

    // Fails on a broken APK or one without dex files, instead of passing
    let shell = Shell::new()?;
    let dex = cmd!(shell, "unzip -p {apk} classes*.dex")
        .quiet()
        .output()
        .with_context(|| format!("Failed to read the dex files of {apk}"))?
        .stdout;

    let mapping = match &args.mapping {
        Some(path) if path.is_file() => {
            Some(fs::read_to_string(path).with_context(|| format!("Failed to read {path}"))?)
        }
        Some(path) => {
            eprintln!("{path} does not exist, checking the dex only");
            None
        }
        None => {
            eprintln!("No R8 mapping given, checking the dex only");
            None
        }
    };

    let found = google_classes(&dex, mapping.as_deref());
    if !found.is_empty() {
        for class in &found {
            println!("{class}");
        }
        bail!("{apk} contains Firebase or Google Play Services classes");
    }
    println!("{apk} contains no Firebase or Google Play Services classes");
    Ok(())
}

/// Google classes in the dex and the mapping, as dotted class names.
fn google_classes(dex: &[u8], mapping: Option<&str>) -> BTreeSet<String> {
    let in_dex = DEX_CLASS
        .find_iter(dex)
        .map(|m| String::from_utf8_lossy(&m.as_bytes()[1..]).replace('/', "."));
    let in_mapping = mapping
        .into_iter()
        .flat_map(|mapping| MAPPING_CLASS.find_iter(mapping))
        .map(|m| m.as_str().to_owned());
    in_dex.chain(in_mapping).collect()
}
