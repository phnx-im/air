// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Serbian in both scripts.
//!
//! Serbian Cyrillic maps onto Serbian Latin letter by letter, so translators
//! edit only the Cyrillic files and `generate-sr-latn` writes the Latin ones.
//! The validator fails when the two drift apart, and it checks that the
//! Cyrillic file holds nothing the mapping would carry over wrongly: a Latin
//! letter inside a Cyrillic word, or a Latin word `GLOSSARY_sr.md` does not
//! list.

use std::fs;

use anyhow::{Context, Result, anyhow};
use camino::{Utf8Path, Utf8PathBuf};
use clap::Args;

use super::{DEFAULT_ARB_DIR, DEFAULT_PROJECT_ROOT, KeyContext, Report, resolve};
use crate::util::workspace_root;

pub(super) const CYRILLIC_FILE: &str = "app_sr.arb";
pub(super) const LATIN_FILE: &str = "app_sr_Latn.arb";
const COMMAND: &str = "cargo xtask generate-sr-latn";

/// The Serbian Cyrillic alphabet with the Latin spelling of each letter.
const LETTERS: &[(char, &str)] = &[
    ('а', "a"),
    ('б', "b"),
    ('в', "v"),
    ('г', "g"),
    ('д', "d"),
    ('ђ', "đ"),
    ('е', "e"),
    ('ж', "ž"),
    ('з', "z"),
    ('и', "i"),
    ('ј', "j"),
    ('к', "k"),
    ('л', "l"),
    ('љ', "lj"),
    ('м', "m"),
    ('н', "n"),
    ('њ', "nj"),
    ('о', "o"),
    ('п', "p"),
    ('р', "r"),
    ('с', "s"),
    ('т', "t"),
    ('ћ', "ć"),
    ('у', "u"),
    ('ф', "f"),
    ('х', "h"),
    ('ц', "c"),
    ('ч', "č"),
    ('џ', "dž"),
    ('ш', "š"),
];

/// The Latin words `GLOSSARY_sr.md` allows in the Cyrillic file: the product,
/// brand and store names, key names, the abbreviations Android keeps in Latin,
/// byte units and the word the delete confirmation compares against.
const LATIN_WORDS: &[&str] = &[
    "Air",
    "App",
    "Store",
    "Finder",
    "Google",
    "Play",
    "Microsoft",
    "Enter",
    "QR",
    "URL",
    "PIN",
    "GIF",
    "B",
    "kB",
    "MB",
    "GB",
    "TB",
    "PB",
    "EB",
    "ZB",
    "YB",
    "delete",
];

/// Addresses stay Latin as a whole, whatever words they contain.
const LATIN_PHRASES: &[&str] = &["https://air.ms/download"];

#[derive(Args, Debug)]
pub(crate) struct GenerateArgs {
    /// Resolve relative paths against this directory.
    #[arg(long, default_value = DEFAULT_PROJECT_ROOT)]
    project_root: String,
    /// Directory holding the ARB files.
    #[arg(long, default_value = DEFAULT_ARB_DIR)]
    arb_dir: String,
}

/// A Cyrillic file and the Latin file generated from it.
struct ScriptPair {
    cyrillic: Utf8PathBuf,
    latin: Utf8PathBuf,
}

fn script_pairs(project_root: &Utf8Path, arb_dir: &Utf8Path) -> Vec<ScriptPair> {
    let mut pairs = vec![ScriptPair {
        cyrillic: arb_dir.join(CYRILLIC_FILE),
        latin: arb_dir.join(LATIN_FILE),
    }];
    for platform in ["ios/Runner", "macos/Runner"] {
        let dir = project_root.join(platform);
        pairs.push(ScriptPair {
            cyrillic: dir.join("sr.lproj/InfoPlist.strings"),
            latin: dir.join("sr-Latn.lproj/InfoPlist.strings"),
        });
    }
    pairs
}

pub(crate) fn generate(args: GenerateArgs) -> Result<()> {
    let project_root = resolve(workspace_root().as_ref(), &args.project_root);
    let arb_dir = resolve(project_root.as_ref(), &args.arb_dir);
    for pair in script_pairs(&project_root, &arb_dir) {
        let cyrillic = fs::read_to_string(&pair.cyrillic)
            .with_context(|| format!("Failed to read {}", pair.cyrillic))?;
        let latin = transliterate(&cyrillic).map_err(|letter| {
            anyhow!(
                "{} contains '{letter}', which is not in the Serbian Cyrillic alphabet. \
                 Fix the Cyrillic file and rerun",
                pair.cyrillic
            )
        })?;
        if let Some(dir) = pair.latin.parent() {
            fs::create_dir_all(dir).with_context(|| format!("Failed to create {dir}"))?;
        }
        fs::write(&pair.latin, latin).with_context(|| format!("Failed to write {}", pair.latin))?;
        println!("Wrote {}", pair.latin);
    }
    Ok(())
}

/// Reports every Latin file that differs from what `generate-sr-latn` would
/// write. A missing Cyrillic file has nothing to sync, as in a directory that
/// holds only some of the translations.
pub(super) fn check_sync(project_root: &Utf8Path, arb_dir: &Utf8Path, report: &mut Report) {
    for pair in script_pairs(project_root, arb_dir) {
        let Ok(cyrillic) = fs::read_to_string(&pair.cyrillic) else {
            continue;
        };
        let file = relative(&pair.latin, project_root);
        let Ok(expected) = transliterate(&cyrillic) else {
            report.push(
                file,
                "-",
                format!(
                    "cannot be generated until {} is fixed",
                    relative(&pair.cyrillic, project_root)
                ),
            );
            continue;
        };
        match fs::read_to_string(&pair.latin) {
            Err(_) => report.push(file, "-", format!("missing, run `{COMMAND}`")),
            Ok(actual) if actual != expected => report.push(
                file,
                "-",
                format!("out of sync with the Cyrillic file, run `{COMMAND}`"),
            ),
            Ok(_) => {}
        }
    }
}

/// The path as the project root sees it, without a leading "./".
fn relative<'a>(path: &'a Utf8Path, project_root: &Utf8Path) -> &'a str {
    let path = path.strip_prefix(project_root).unwrap_or(path);
    path.strip_prefix(".").unwrap_or(path).as_str()
}

/// Checks the words of one message in the Cyrillic file.
pub(super) fn check_script(context: &KeyContext<'_>, text: &str, report: &mut Report) {
    if context.file != CYRILLIC_FILE {
        return;
    }
    let mut text = text.to_owned();
    for phrase in LATIN_PHRASES {
        text = text.replace(phrase, " ");
    }
    for word in text.split(|ch: char| !ch.is_alphabetic()) {
        if let Some(detail) = word_problem(word) {
            report.push(context.file, context.key, detail);
        }
    }
}

fn word_problem(word: &str) -> Option<String> {
    let has_cyrillic = word.chars().any(is_cyrillic);
    let has_other = word.chars().any(|ch| !is_cyrillic(ch));
    if has_cyrillic && has_other {
        return Some(format!(
            "mixes Cyrillic with other letters in '{word}'. The Latin file would keep the \
             non-Cyrillic letters as they are"
        ));
    }
    if has_other && !LATIN_WORDS.contains(&word) {
        return Some(format!(
            "writes '{word}' in Latin letters. Write Serbian words in Cyrillic and keep \
             Latin for the names and abbreviations GLOSSARY_sr.md lists"
        ));
    }
    if !has_cyrillic {
        return None;
    }
    let foreign = word.chars().find(|&ch| latin_letters(ch).is_none())?;
    Some(format!(
        "'{foreign}' in '{word}' is not in the Serbian Cyrillic alphabet"
    ))
}

/// Writes Serbian Cyrillic in Latin letters and leaves every other character
/// as it is. Fails with the first Cyrillic letter Serbian does not use.
fn transliterate(text: &str) -> Result<String, char> {
    let chars: Vec<char> = text.chars().collect();
    let mut latin = String::with_capacity(text.len());
    for (index, &ch) in chars.iter().enumerate() {
        if !is_cyrillic(ch) {
            latin.push(ch);
            continue;
        }
        let Some(lower) = latin_letters(ch) else {
            return Err(ch);
        };
        if !ch.is_uppercase() {
            latin.push_str(lower);
            continue;
        }
        let mut letters = lower.chars();
        latin.extend(letters.next().into_iter().flat_map(char::to_uppercase));
        if in_capitals(&chars, index) {
            latin.extend(letters.flat_map(char::to_uppercase));
        } else {
            latin.extend(letters);
        }
    }
    Ok(latin)
}

fn latin_letters(cyrillic: char) -> Option<&'static str> {
    let lower = cyrillic.to_lowercase().next()?;
    LETTERS
        .iter()
        .find(|(letter, _)| *letter == lower)
        .map(|(_, latin)| *latin)
}

/// Whether the capital at `index` stands in a word written in capitals, where
/// Љ, Њ and Џ become LJ, NJ and DŽ rather than Lj, Nj and Dž. The next letter
/// decides, and the previous one where no letter follows.
fn in_capitals(chars: &[char], index: usize) -> bool {
    let next = chars.get(index + 1).filter(|ch| ch.is_alphabetic());
    let previous = index
        .checked_sub(1)
        .and_then(|before| chars.get(before))
        .filter(|ch| ch.is_alphabetic());
    next.or(previous).is_some_and(|ch| ch.is_uppercase())
}

fn is_cyrillic(ch: char) -> bool {
    ('\u{0400}'..='\u{052F}').contains(&ch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script_findings(translation: &str) -> usize {
        let context = KeyContext {
            file: CYRILLIC_FILE,
            key: "key",
            source: "",
            translation,
        };
        let parsed = super::super::icu::parse(translation).expect("should parse");
        let mut report = Report::default();
        check_script(&context, &parsed.text, &mut report);
        report.findings.len()
    }

    #[test]
    fn transliterates_every_letter() {
        assert_eq!(
            transliterate("абвгдђежзијклљмнњопрстћуфхцчџш"),
            Ok("abvgdđežzijklljmnnjoprstćufhcčdžš".to_owned())
        );
    }

    #[test]
    fn digraphs_follow_the_case_of_their_word() {
        assert_eq!(transliterate("Љубав"), Ok("Ljubav".to_owned()));
        assert_eq!(transliterate("ЉУБАВ"), Ok("LJUBAV".to_owned()));
        assert_eq!(transliterate("Њ"), Ok("Nj".to_owned()));
        assert_eq!(transliterate("КОЊ"), Ok("KONJ".to_owned()));
        assert_eq!(transliterate("Џеп и ЏЕП"), Ok("Džep i DŽEP".to_owned()));
    }

    #[test]
    fn leaves_latin_text_and_syntax_alone() {
        assert_eq!(
            transliterate("{\n  \"key\": \"Скенирај QR код у Air {count}\"\n}"),
            Ok("{\n  \"key\": \"Skeniraj QR kod u Air {count}\"\n}".to_owned())
        );
    }

    #[test]
    fn rejects_cyrillic_letters_serbian_does_not_use() {
        assert_eq!(transliterate("щука"), Err('щ'));
        assert_eq!(transliterate("Йод"), Err('Й'));
    }

    #[test]
    fn accepts_cyrillic_words_and_listed_latin() {
        assert_eq!(script_findings("Скенирај QR код"), 0);
        assert_eq!(
            script_findings("Преузмите Air са https://air.ms/download."),
            0
        );
        assert_eq!(script_findings("Откуцајте 'delete'"), 0);
        assert_eq!(
            script_findings("{count, plural, one {{count} уређај} other {{count} уређаја}}"),
            0
        );
    }

    #[test]
    fn flags_mixed_and_unlisted_latin_words() {
        assert_eq!(script_findings("кôд"), 1);
        assert_eq!(script_findings("иcon"), 1);
        assert_eq!(script_findings("пуш notifications"), 1);
    }

    #[test]
    fn flags_cyrillic_letters_serbian_does_not_use() {
        assert_eq!(script_findings("Здравствуйте"), 1);
    }
}
