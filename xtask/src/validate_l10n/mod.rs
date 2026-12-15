// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Structural checks over the ARB files.
//!
//! Flutter's `gen-l10n` accepts a translation whose placeholders do not match
//! the template and silently emits `null` in its place, so a machine
//! translation can break a screen without failing any build step. These checks
//! close that gap, and they require every template key to carry a description
//! so whoever translates it next has the context the key name alone does not
//! give. They also require a key to hold a whole sentence, because a sentence
//! split across keys pins its word order in the Dart that joins them.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

use anyhow::{Context, Result, bail, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use clap::Args;
use serde_json::{Map, Value};

use crate::util::workspace_root;

mod apple;
mod armenian;
mod icu;
mod irish;
mod luxembourgish;
pub(crate) mod serbian;

const DEFAULT_PROJECT_ROOT: &str = "app";
const DEFAULT_ARB_DIR: &str = "lib/l10n";
const DEFAULT_TEMPLATE: &str = "app_en.arb";

/// Product names that carry identity and must survive translation.
const PROTECTED_TERMS: &[&str] = &["Air"];

/// Estonian inflects product names like any other noun, as in "Airi konto"
/// or "Liitu Airiga". A protected term may end in one of these endings there.
const ESTONIAN_FILE: &str = "app_et.arb";
const ESTONIAN_CASE_ENDINGS: &[&str] = &[
    // spellchecker:ignore-next-line
    "i", "is", "ist", "isse", "ile", "il", "ilt", "iks", "ini", "ina", "ita", "iga",
];

/// Finnish inflects product names too, as in "Air-tili" next to "Liity
/// Airiin". The endings are the singular cases `GLOSSARY_fi.md` lists.
const FINNISH_FILE: &str = "app_fi.arb";
const FINNISH_CASE_ENDINGS: &[&str] = &[
    // spellchecker:ignore-next-line
    "in", "ia", "issa", "ista", "iin", "illa", "ilta", "ille", "ina", "iksi",
];

/// A description like "Label" costs a translator more than it gives.
const MIN_DESCRIPTION_LENGTH: usize = 10;

/// Sentence-final marks, each with the fullwidth form Chinese writes it as,
/// so a translation ending in 。 counts as ending in '.'.
const TERMINAL_MARKS: &[(char, char)] = &[('.', '。'), ('?', '？'), ('!', '！'), (':', '：')];

/// Greek writes the question mark as ';', which is a plain semicolon in every
/// other locale. A Latin '?' in Greek text is a mistake.
const GREEK_FILE: &str = "app_el.arb";
const GREEK_QUESTION_MARK: char = ';';

/// Turkish case endings follow how a word is read, which the app cannot know
/// for a name, a number or an emoji. A noun after the placeholder takes the
/// ending instead, as in "{name} kullanıcısını".
const TURKISH_FILE: &str = "app_tr.arb";

/// Hungarian endings follow vowel harmony, which a placeholder hides just the
/// same. A noun after the placeholder takes them, as in "a(z) {name}
/// felhasználót". After a digit Hungarian attaches the ending with a hyphen,
/// as in "{count}-ből".
const HUNGARIAN_FILE: &str = "app_hu.arb";

/// The languages that must not attach an ending to a placeholder, each with the
/// marks it writes between a word and its ending besides plain letters.
const SUFFIXING_LANGUAGES: &[(&str, &[char])] = &[
    (TURKISH_FILE, &['\'', '’']),
    (HUNGARIAN_FILE, &['-']),
    (BELARUSIAN_FILE, HYPHEN_AND_APOSTROPHES),
    (armenian::FILE, HYPHEN_AND_APOSTROPHES),
    (GEORGIAN_FILE, HYPHEN_AND_APOSTROPHES),
    (AZERBAIJANI_FILE, HYPHEN_AND_APOSTROPHES),
    (irish::FILE, HYPHEN_AND_APOSTROPHES),
    (luxembourgish::FILE, HYPHEN_AND_APOSTROPHES),
];

/// Irish mutations and the Luxembourgish article "d'" attach to the front of a
/// word, as in "hÉireann" or "d'Marie". A placeholder hides how its value
/// starts, so their glossaries attach nothing to its front either.
const PREFIX_FREE_FILES: &[&str] = &[irish::FILE, luxembourgish::FILE];

/// Placeholders for a link whose text the translator writes in a key of its
/// own. The translator knows how that text starts, so the word before them may
/// change with it, as in Irish "lenár {termsOfUseLink}" with "dTéarmaí úsáide".
const LINK_PLACEHOLDERS: &[&str] = &["termsOfUseLink", "settingsLink"];

const BULGARIAN_FILE: &str = "app_bg.arb";
const BOSNIAN_FILE: &str = "app_bs.arb";
const CROATIAN_FILE: &str = "app_hr.arb";
const MACEDONIAN_FILE: &str = "app_mk.arb";
const ROMANIAN_FILE: &str = "app_ro.arb";
const ALBANIAN_FILE: &str = "app_sq.arb";

/// The Balkan languages attach the definite article or a case ending to a
/// noun, which neither a placeholder nor Air can take. A generic noun before
/// them takes it instead, as in "korisnika {name}" or "aplicația Air". Their
/// glossaries rule out an ending after a hyphen or an apostrophe too.
const BALKAN_FILES: &[&str] = &[
    BULGARIAN_FILE,
    BOSNIAN_FILE,
    CROATIAN_FILE,
    MACEDONIAN_FILE,
    ROMANIAN_FILE,
    ALBANIAN_FILE,
    serbian::CYRILLIC_FILE,
    serbian::LATIN_FILE,
];
const HYPHEN_AND_APOSTROPHES: &[char] = &['-', '\'', '’'];

/// Belarusian, Armenian, Georgian and Azerbaijani pick an ending by how a word
/// sounds, which a placeholder hides. A generic noun next to the placeholder
/// takes the ending instead, as in "карыстальніка {name}" or "{name}
/// istifadəçisini". Belarusian and Azerbaijani keep Air bare the same way, as
/// in "праграма Air" or "Air tətbiqində".
const BELARUSIAN_FILE: &str = "app_be.arb";
const GEORGIAN_FILE: &str = "app_ka.arb";
const AZERBAIJANI_FILE: &str = "app_az.arb";

/// The languages outside the Balkans where Air takes no ending, each with an
/// example of the generic noun that takes it instead.
const UNINFLECTED_AIR_EXAMPLES: &[(&str, &str)] = &[
    (BELARUSIAN_FILE, "праграма Air"),
    (AZERBAIJANI_FILE, "Air tətbiqində"),
    (irish::FILE, "an aip Air"),
];

/// Armenian and Georgian attach a case ending to a brand name after a hyphen,
/// as Android writes "Android-ի" and "Google-ის". Air takes its endings the
/// same way, in the letters of the language.
struct HyphenatedEndings {
    file: &'static str,
    script: &'static str,
    example: &'static str,
    is_native: fn(char) -> bool,
}

const HYPHENATED_AIR_ENDINGS: &[HyphenatedEndings] = &[
    HyphenatedEndings {
        file: armenian::FILE,
        script: "Armenian",
        example: "Air-ում",
        is_native: is_armenian_letter,
    },
    HyphenatedEndings {
        file: GEORGIAN_FILE,
        script: "Georgian",
        example: "Air-ში",
        is_native: is_georgian_letter,
    },
];

/// gen-l10n passes the `=0`, `=1` and `=2` arms of a plural to intl as its
/// zero, one and two forms, and intl shows those forms for every number in the
/// same CLDR category. Where the category holds more numbers, the arm meant for
/// one number shows for others too, as 21 written like 1 in Croatian.
const BANNED_EXPLICIT_ARMS: &[(&str, &[&str])] = &[
    (BELARUSIAN_FILE, &["=1"]),
    (BOSNIAN_FILE, &["=1"]),
    (CROATIAN_FILE, &["=1"]),
    (armenian::FILE, &["=1"]),
    ("app_lt.arb", &["=1"]),
    ("app_lv.arb", &["=0", "=1"]),
    (MACEDONIAN_FILE, &["=1"]),
    ("app_sl.arb", &["=1", "=2"]),
    (serbian::CYRILLIC_FILE, &["=1"]),
    (serbian::LATIN_FILE, &["=1"]),
];

/// Plurals over at most three items, where no other number shares a CLDR
/// category with 1 or 2.
const SMALL_COUNT_KEYS: &[&str] = &["shareScreen_recipients"];

/// Romanian writes ș and ț with a comma below. The cedilla forms are an old
/// encoding fallback that spell checkers and search treat as other letters.
const ROMANIAN_CEDILLA_LETTERS: &[(char, char)] = &[('ş', 'ș'), ('ţ', 'ț'), ('Ş', 'Ș'), ('Ţ', 'Ț')];

/// Catalan contracts "de", "el" and "la" before a vowel or an h, as in "d'Anna"
/// or "l'Oriol", and before numbers such as 1 and 11. The contractions "del",
/// "al" and "pel" split the same way, as in "de l'Oriol". A placeholder hides
/// how its value starts, so none of these may stand right before one.
const CATALAN_FILE: &str = "app_ca.arb";
const CATALAN_ELIDING_WORDS: &[&str] = &[
    "de ", "el ", "la ", "del ", "al ", "pel ", "d'", "l'", "d’", "l’",
];

/// Bulgarian writes "със" and "във" before a word that starts like the
/// preposition, as in "със Стефан" and "във Варна".
const BULGARIAN_ALTERNATING_WORDS: &[&str] = &["с ", "със ", "в ", "във "];

/// Serbian, Croatian and Bosnian write "sa" and "ka" before some sounds, as in
/// "sa Sarom" and "ka Goranu".
const SERBO_CROATIAN_ALTERNATING_WORDS: &[&str] = &["s ", "sa ", "k ", "ka "];
const SERBIAN_CYRILLIC_ALTERNATING_WORDS: &[&str] = &["с ", "са ", "к ", "ка "];

/// Belarusian writes "са" before some clusters, as in "са спісу". Before a
/// number "з" stays, since only 100 to 199 start with such a cluster and no
/// count in the app gets there.
const BELARUSIAN_ALTERNATING_WORDS: &[&str] = &["з ", "са "];

/// Belarusian writes "у" as "ў" and "і" as "й" after a vowel, as in "яна ўжо
/// тут". A placeholder hides how its value ends, so no word starting with
/// either form may follow one. A closing quote between them adds no pause.
const BELARUSIAN_VOWEL_DEPENDENT_STARTS: &[char] = &['у', 'ў'];
const BELARUSIAN_VOWEL_DEPENDENT_WORDS: &[&str] = &["й"];
const BELARUSIAN_CLOSING_QUOTES: &[char] = &['»', '“'];

/// Words that change their form with the sound after them. A placeholder hides
/// how its value starts, so none of these may stand right before one, except
/// the `number_safe` ones before a number.
struct SoundDependentWords {
    file: &'static str,
    language: &'static str,
    words: &'static [&'static str],
    number_safe: &'static [&'static str],
    generic_noun: &'static str,
}

const SOUND_DEPENDENT_WORDS: &[SoundDependentWords] = &[
    SoundDependentWords {
        file: CATALAN_FILE,
        language: "Catalan",
        words: CATALAN_ELIDING_WORDS,
        number_safe: &[],
        generic_noun: "el contacte",
    },
    SoundDependentWords {
        file: BULGARIAN_FILE,
        language: "Bulgarian",
        words: BULGARIAN_ALTERNATING_WORDS,
        number_safe: &[],
        generic_noun: "потребителя",
    },
    SoundDependentWords {
        file: BOSNIAN_FILE,
        language: "Bosnian",
        words: SERBO_CROATIAN_ALTERNATING_WORDS,
        number_safe: &[],
        generic_noun: "korisnikom",
    },
    SoundDependentWords {
        file: CROATIAN_FILE,
        language: "Croatian",
        words: SERBO_CROATIAN_ALTERNATING_WORDS,
        number_safe: &[],
        generic_noun: "korisnikom",
    },
    SoundDependentWords {
        file: serbian::CYRILLIC_FILE,
        language: "Serbian",
        words: SERBIAN_CYRILLIC_ALTERNATING_WORDS,
        number_safe: &[],
        generic_noun: "корисником",
    },
    SoundDependentWords {
        file: serbian::LATIN_FILE,
        language: "Serbian",
        words: SERBO_CROATIAN_ALTERNATING_WORDS,
        number_safe: &[],
        generic_noun: "korisnikom",
    },
    SoundDependentWords {
        file: BELARUSIAN_FILE,
        language: "Belarusian",
        words: BELARUSIAN_ALTERNATING_WORDS,
        number_safe: &["з "],
        generic_noun: "карыстальнікам",
    },
];

#[derive(Args, Debug)]
pub(crate) struct ValidateArgs {
    /// Resolve relative paths against this directory.
    #[arg(long, default_value = DEFAULT_PROJECT_ROOT)]
    project_root: String,
    /// Directory holding the ARB files.
    #[arg(long, default_value = DEFAULT_ARB_DIR)]
    arb_dir: String,
    /// Template ARB file name, relative to the ARB directory.
    #[arg(long, default_value = DEFAULT_TEMPLATE)]
    template: String,
}

impl Default for ValidateArgs {
    fn default() -> Self {
        Self {
            project_root: DEFAULT_PROJECT_ROOT.to_owned(),
            arb_dir: DEFAULT_ARB_DIR.to_owned(),
            template: DEFAULT_TEMPLATE.to_owned(),
        }
    }
}

pub(crate) fn run(args: ValidateArgs) -> Result<()> {
    let project_root = resolve(workspace_root().as_ref(), &args.project_root);
    let arb_dir = resolve(project_root.as_ref(), &args.arb_dir);
    let template_path = arb_dir.join(&args.template);
    ensure!(arb_dir.is_dir(), "ARB directory not found: {arb_dir}");
    ensure!(
        template_path.exists(),
        "Template not found: {template_path}"
    );

    let template = ArbFile::load(&template_path)?;
    ensure!(
        !template.messages.is_empty(),
        "No messages found in {template_path}"
    );

    let mut report = Report::default();
    check_template(&template, &mut report);

    let locale_paths = sibling_arb_files(&arb_dir, &template_path)?;
    ensure!(
        !locale_paths.is_empty(),
        "No translations found next to {template_path}"
    );
    for path in &locale_paths {
        let locale = ArbFile::load(path)?;
        check_locale(&locale, &template, &mut report);
    }
    serbian::check_sync(&project_root, &arb_dir, &mut report);

    let arb_names: Vec<&str> = std::iter::once(&template_path)
        .chain(&locale_paths)
        .filter_map(|path| path.file_name())
        .collect();
    apple::check(&project_root, &arb_names, &mut report);

    report.finish(template.messages.len(), locale_paths.len() + 1)
}

// -- loading ---------------------------------------------------------------

/// One ARB file split into messages and their `@`-prefixed metadata.
struct ArbFile {
    name: String,
    messages: BTreeMap<String, String>,
    metadata: BTreeMap<String, Metadata>,
}

#[derive(Default)]
struct Metadata {
    description: Option<String>,
    placeholders: BTreeSet<String>,
    /// The placeholders declared with a number type.
    numbers: BTreeSet<String>,
}

impl ArbFile {
    fn load(path: &Utf8Path) -> Result<Self> {
        let raw = fs::read_to_string(path).with_context(|| format!("Failed to read {path}"))?;
        let entries: Map<String, Value> =
            serde_json::from_str(&raw).with_context(|| format!("Failed to parse {path}"))?;
        let name = path.file_name().unwrap_or(path.as_str()).to_owned();
        Self::from_entries(name, entries)
    }

    fn from_entries(name: String, entries: Map<String, Value>) -> Result<Self> {
        let mut messages = BTreeMap::new();
        let mut metadata = BTreeMap::new();
        for (key, value) in entries {
            // `@@locale` and friends configure the file, not a message.
            if key.starts_with("@@") {
                continue;
            }
            if let Some(base) = key.strip_prefix('@') {
                metadata.insert(base.to_owned(), parse_metadata(&value));
                continue;
            }
            let text = value
                .as_str()
                .with_context(|| format!("{name}: '{key}' is not a string"))?;
            messages.insert(key, text.to_owned());
        }

        Ok(Self {
            name,
            messages,
            metadata,
        })
    }

    fn declared_placeholders(&self, key: &str) -> BTreeSet<String> {
        self.metadata
            .get(key)
            .map(|entry| entry.placeholders.clone())
            .unwrap_or_default()
    }

    fn number_placeholders(&self, key: &str) -> BTreeSet<String> {
        self.metadata
            .get(key)
            .map(|entry| entry.numbers.clone())
            .unwrap_or_default()
    }
}

fn parse_metadata(value: &Value) -> Metadata {
    let Some(object) = value.as_object() else {
        return Metadata::default();
    };
    let description = object
        .get("description")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let mut placeholders = BTreeSet::new();
    let mut numbers = BTreeSet::new();
    let declarations = object.get("placeholders").and_then(Value::as_object);
    for (name, declaration) in declarations.into_iter().flatten() {
        placeholders.insert(name.clone());
        let kind = declaration.get("type").and_then(Value::as_str);
        if matches!(kind, Some("int" | "double" | "num")) {
            numbers.insert(name.clone());
        }
    }
    Metadata {
        description,
        placeholders,
        numbers,
    }
}

fn sibling_arb_files(arb_dir: &Utf8Path, template: &Utf8Path) -> Result<Vec<Utf8PathBuf>> {
    let mut paths = Vec::new();
    for entry in arb_dir
        .read_dir_utf8()
        .with_context(|| format!("Failed to list {arb_dir}"))?
    {
        let path = entry
            .with_context(|| format!("Failed to read an entry in {arb_dir}"))?
            .path()
            .to_path_buf();
        if path != template && path.extension() == Some("arb") {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

fn resolve(base: &Utf8Path, raw: &str) -> Utf8PathBuf {
    let path = Utf8PathBuf::from(raw);
    if path.is_absolute() {
        path
    } else {
        base.join(path)
    }
}

// -- reporting -------------------------------------------------------------

#[derive(Default)]
struct Report {
    findings: Vec<Finding>,
}

struct Finding {
    file: String,
    key: String,
    detail: String,
}

impl Report {
    fn push(&mut self, file: &str, key: &str, detail: impl Into<String>) {
        self.findings.push(Finding {
            file: file.to_owned(),
            key: key.to_owned(),
            detail: detail.into(),
        });
    }

    fn finish(self, message_count: usize, file_count: usize) -> Result<()> {
        if self.findings.is_empty() {
            println!(
                "✅ {message_count} message(s) across {file_count} ARB file(s) are consistent."
            );
            return Ok(());
        }

        let mut grouped: BTreeMap<&str, Vec<&Finding>> = BTreeMap::new();
        for finding in &self.findings {
            grouped.entry(&finding.file).or_default().push(finding);
        }
        for (file, findings) in grouped {
            println!("\n{file}");
            for finding in findings {
                println!("  • {}: {}", finding.key, finding.detail);
            }
        }
        bail!("\n{} localization problem(s) found.", self.findings.len());
    }
}

// -- template checks -------------------------------------------------------

fn check_template(template: &ArbFile, report: &mut Report) {
    for (key, text) in &template.messages {
        let parsed = match icu::parse(text) {
            Ok(parsed) => parsed,
            Err(error) => {
                report.push(&template.name, key, format!("invalid ICU message: {error}"));
                continue;
            }
        };
        check_description(template, key, report);
        check_declarations(template, key, &parsed.placeholders, report);
        check_choices(&template.name, key, &parsed, report);
        check_sentence(template, key, text, report);
    }
}

/// A key that holds only a placeholder, or that pads its text with spacing, is
/// a piece of a sentence the Dart side joins back together. Word order then
/// lives at the call site, where no language can change it, and the translator
/// sees a fragment with no context.
fn check_sentence(template: &ArbFile, key: &str, text: &str, report: &mut Report) {
    if let Some(name) = sole_placeholder(text) {
        report.push(
            &template.name,
            key,
            format!(
                "is only the placeholder '{name}', so it carries nothing to translate. \
                 Put the whole sentence in one key and style the placeholder where it \
                 is rendered"
            ),
        );
    } else if text.trim() != text {
        report.push(
            &template.name,
            key,
            "starts or ends with spacing, which joins it to another key. Put the \
             whole sentence in one key so each language can order it",
        );
    }
}

/// The placeholder a message consists of, where it consists of nothing else.
/// A `plural` or `select` spanning the whole message is a sentence rather than
/// a fragment of one, so the arms it opens rule it out.
fn sole_placeholder(text: &str) -> Option<&str> {
    let inner = text.trim().strip_prefix('{')?.strip_suffix('}')?;
    if inner.contains(['{', '}', ',']) {
        return None;
    }
    Some(inner)
}

fn check_description(template: &ArbFile, key: &str, report: &mut Report) {
    let description = template
        .metadata
        .get(key)
        .and_then(|entry| entry.description.as_deref())
        .map(str::trim)
        .unwrap_or_default();

    if description.is_empty() {
        report.push(
            &template.name,
            key,
            format!(
                "missing a description. Add \"@{key}\" with a \"description\" \
                 saying what the string is and where it appears"
            ),
        );
    } else if description.chars().count() < MIN_DESCRIPTION_LENGTH {
        report.push(
            &template.name,
            key,
            format!("description \"{description}\" is too short to give a translator context"),
        );
    }
}

/// Every placeholder the template interpolates has to be declared, otherwise
/// `gen-l10n` types it as `Object` and no type carries into the Dart call site.
fn check_declarations(template: &ArbFile, key: &str, used: &BTreeSet<String>, report: &mut Report) {
    let declared = template.declared_placeholders(key);
    for name in used.difference(&declared) {
        report.push(
            &template.name,
            key,
            format!("placeholder '{name}' is used but not declared in \"@{key}\".placeholders"),
        );
    }
    for name in declared.difference(used) {
        report.push(
            &template.name,
            key,
            format!("placeholder '{name}' is declared but never used in the message"),
        );
    }
}

// -- locale checks ---------------------------------------------------------

fn check_locale(locale: &ArbFile, template: &ArbFile, report: &mut Report) {
    check_no_metadata(locale, report);
    for key in template.messages.keys() {
        if !locale.messages.contains_key(key) {
            report.push(&locale.name, key, "missing translation");
        }
    }
    for key in locale.messages.keys() {
        if !template.messages.contains_key(key) {
            report.push(
                &locale.name,
                key,
                "not present in the template. Remove it or add the key to the template",
            );
        }
    }

    for (key, translation) in &locale.messages {
        let Some(source) = template.messages.get(key) else {
            continue;
        };
        let parsed = match icu::parse(translation) {
            Ok(parsed) => parsed,
            Err(error) => {
                report.push(&locale.name, key, format!("invalid ICU message: {error}"));
                continue;
            }
        };
        check_choices(&locale.name, key, &parsed, report);
        check_explicit_arms(&locale.name, key, &parsed, report);
        let context = KeyContext {
            file: &locale.name,
            key,
            source,
            translation,
        };
        // A template that does not parse is reported against the template
        // itself, so comparing against it here would only add noise.
        if let Ok(source_parsed) = icu::parse(source) {
            check_placeholder_parity(
                &context,
                &source_parsed.placeholders,
                &parsed.placeholders,
                report,
            );
        }
        check_protected_terms(&context, report);
        check_uninflected_terms(&context, report);
        check_hyphenated_terms(&context, report);
        check_line_breaks(&context, report);
        check_terminal_punctuation(&context, report);
        armenian::check_end_mark(&context, report);
        armenian::check_ascii_marks(&context, &parsed.text, report);
        check_greek_question_marks(&context, report);
        check_placeholder_suffixes(&context, &parsed.placeholders, report);
        check_placeholder_prefixes(&context, &parsed.arguments, report);
        let numbers = template.number_placeholders(key);
        check_sound_dependent_words(&context, &numbers, report);
        check_belarusian_words_after_placeholders(&context, report);
        irish::check_mutation_triggers(&context, &parsed.arguments, report);
        irish::check_air(&context, report);
        luxembourgish::check_n_rule(&context, &parsed.arguments, report);
        luxembourgish::check_air(&context, report);
        check_catalan_middle_dot(&context, report);
        check_romanian_comma_below(&context, report);
        serbian::check_script(&context, &parsed.text, report);
    }
}

struct KeyContext<'a> {
    file: &'a str,
    key: &'a str,
    source: &'a str,
    translation: &'a str,
}

/// The check that catches the failure `gen-l10n` renders as a literal `null`.
fn check_placeholder_parity(
    context: &KeyContext<'_>,
    expected: &BTreeSet<String>,
    used: &BTreeSet<String>,
    report: &mut Report,
) {
    for name in used.difference(expected) {
        report.push(
            context.file,
            context.key,
            format!(
                "uses placeholder '{name}', which the template does not define. \
                 gen-l10n renders it as the text \"null\""
            ),
        );
    }
    for name in expected.difference(used) {
        report.push(
            context.file,
            context.key,
            format!("drops placeholder '{name}' that the template interpolates"),
        );
    }
}

/// `gen-l10n` reads placeholder types from the template, so metadata in a
/// translation is dead weight at best. At worst it declares a placeholder the
/// template does not have, which is how the literal `null` reached production.
fn check_no_metadata(locale: &ArbFile, report: &mut Report) {
    for key in locale.metadata.keys() {
        report.push(
            &locale.name,
            key,
            "translations carry no metadata. Describe the message and declare \
             its placeholders in the template instead",
        );
    }
}

fn check_choices(file: &str, key: &str, parsed: &icu::ParsedMessage, report: &mut Report) {
    for choice in &parsed.choices {
        let unknown = choice.unknown_selectors();
        if !unknown.is_empty() {
            report.push(
                file,
                key,
                format!(
                    "'{}' on '{}' has unrecognised arm(s): {}. Use a CLDR category or '=N'",
                    choice.kind,
                    choice.name,
                    unknown.join(", ")
                ),
            );
        }
        if !choice.has_catch_all() {
            report.push(
                file,
                key,
                format!(
                    "'{}' on '{}' has no 'other' arm, so unmatched values render empty",
                    choice.kind, choice.name
                ),
            );
        }
    }
}

fn check_explicit_arms(file: &str, key: &str, parsed: &icu::ParsedMessage, report: &mut Report) {
    if SMALL_COUNT_KEYS.contains(&key) {
        return;
    }
    let Some((_, banned)) = BANNED_EXPLICIT_ARMS.iter().find(|(name, _)| *name == file) else {
        return;
    };
    for choice in parsed
        .choices
        .iter()
        .filter(|choice| choice.kind == "plural")
    {
        for selector in &choice.selectors {
            if !banned.contains(&selector.as_str()) {
                continue;
            }
            let Some(category) = cldr_category(selector) else {
                continue;
            };
            report.push(
                file,
                key,
                format!(
                    "has a '{selector}' arm, which intl also shows for other numbers in the \
                     CLDR '{category}' category of this language. Write a '{category}' arm \
                     with the number instead"
                ),
            );
        }
    }
}

/// The CLDR category gen-l10n passes an explicit arm to intl as.
fn cldr_category(selector: &str) -> Option<&'static str> {
    match selector {
        "=0" => Some("zero"),
        "=1" => Some("one"),
        "=2" => Some("two"),
        _ => None,
    }
}

fn check_protected_terms(context: &KeyContext<'_>, report: &mut Report) {
    let endings = match context.file {
        ESTONIAN_FILE => ESTONIAN_CASE_ENDINGS,
        FINNISH_FILE => FINNISH_CASE_ENDINGS,
        _ => &[],
    };
    for term in PROTECTED_TERMS {
        if contains_word(context.source, term, &[])
            && !contains_word(context.translation, term, endings)
        {
            report.push(
                context.file,
                context.key,
                format!("drops the product name \"{term}\" that the source uses"),
            );
        }
    }
}

fn check_uninflected_terms(context: &KeyContext<'_>, report: &mut Report) {
    let Some(example) = uninflected_air_example(context.file) else {
        return;
    };
    for term in PROTECTED_TERMS {
        if text_after_term(context.translation, term)
            .any(|rest| starts_ending(rest, HYPHEN_AND_APOSTROPHES))
        {
            report.push(
                context.file,
                context.key,
                format!(
                    "gives the product name \"{term}\" an ending. Let a generic noun next to \
                     it take the case or article, as in \"{example}\""
                ),
            );
        }
    }
}

fn uninflected_air_example(file: &str) -> Option<&'static str> {
    if BALKAN_FILES.contains(&file) {
        return Some("aplikacija Air");
    }
    UNINFLECTED_AIR_EXAMPLES
        .iter()
        .find(|(name, _)| *name == file)
        .map(|(_, example)| *example)
}

fn check_hyphenated_terms(context: &KeyContext<'_>, report: &mut Report) {
    let Some(language) = HYPHENATED_AIR_ENDINGS
        .iter()
        .find(|language| language.file == context.file)
    else {
        return;
    };
    for term in PROTECTED_TERMS {
        if text_after_term(context.translation, term)
            .any(|rest| starts_foreign_ending(rest, language.is_native))
        {
            report.push(
                context.file,
                context.key,
                format!(
                    "gives the product name \"{term}\" an ending that is not a hyphen and {} \
                     letters. Attach it as in \"{}\"",
                    language.script, language.example
                ),
            );
        }
    }
}

/// The text after each occurrence of `term` that starts a word.
fn text_after_term<'a>(text: &'a str, term: &'a str) -> impl Iterator<Item = &'a str> {
    term_starts(text, term).map(move |offset| &text[offset + term.len()..])
}

/// The offset of each occurrence of `term` that starts a word.
fn term_starts<'a>(text: &'a str, term: &'a str) -> impl Iterator<Item = usize> + 'a {
    text.match_indices(term).filter_map(move |(offset, _)| {
        let boundary_before = text[..offset]
            .chars()
            .next_back()
            .is_none_or(|ch| !ch.is_alphanumeric());
        boundary_before.then_some(offset)
    })
}

/// The word that ends before `offset` with only whitespace in between, as "an"
/// in "an {count}". Nothing is returned where no whitespace separates them, as
/// in "d'{name}" or "“{message}”".
fn word_before(text: &str, offset: usize) -> Option<&str> {
    let before = &text[..offset];
    let trimmed = before.trim_end();
    if trimmed.len() == before.len() {
        return None;
    }
    let rest = trimmed.trim_end_matches(char::is_alphabetic);
    let word = &trimmed[rest.len()..];
    (!word.is_empty()).then_some(word)
}

/// What is attached to the front of the word at `offset`, letters as in "hAir"
/// or letters and a hyphen or an apostrophe as in "n-Air" and "d'{name}".
fn attached_prefix(text: &str, offset: usize) -> Option<&str> {
    let before = &text[..offset];
    let stem = before
        .strip_suffix(HYPHEN_AND_APOSTROPHES)
        .unwrap_or(before);
    let rest = stem.trim_end_matches(char::is_alphabetic);
    (rest.len() < stem.len()).then(|| &before[rest.len()..])
}

/// Whether `rest` starts with an ending, directly as in "Airot" or after one of
/// `marks` as in "Air-ul" or "Air’i".
fn starts_ending(rest: &str, marks: &[char]) -> bool {
    let mut chars = rest.chars();
    match chars.next() {
        Some(ch) if ch.is_alphabetic() => true,
        Some(ch) if marks.contains(&ch) => chars.next().is_some_and(char::is_alphabetic),
        Some(_) | None => false,
    }
}

/// Whether `rest` starts with an ending other than a hyphen followed by letters
/// that `is_native` accepts.
fn starts_foreign_ending(rest: &str, is_native: fn(char) -> bool) -> bool {
    match rest.strip_prefix('-') {
        Some(ending) => ending
            .chars()
            .take_while(|ch| ch.is_alphabetic())
            .any(|ch| !is_native(ch)),
        None => starts_ending(rest, &['\'', '’']),
    }
}

/// The Armenian capital and small letters, the ligature "և" included.
fn is_armenian_letter(ch: char) -> bool {
    ('\u{0531}'..='\u{0556}').contains(&ch) || ('\u{0560}'..='\u{0588}').contains(&ch)
}

/// The Georgian Mkhedruli letters. Georgian has no letter case, and the
/// Mtavruli capitals are a display style.
fn is_georgian_letter(ch: char) -> bool {
    ('\u{10D0}'..='\u{10FF}').contains(&ch)
}

/// Match a term only as a whole word so "Air" does not hit inside "Airport",
/// while still matching the compounds translations build, such as "Air-Konto".
/// The word may end in one of `endings`, for languages that inflect names.
fn contains_word(haystack: &str, term: &str, endings: &[&str]) -> bool {
    let mut rest = haystack;
    while let Some(offset) = rest.find(term) {
        let before = rest[..offset].chars().next_back();
        let boundary_before = before.is_none_or(|ch| !ch.is_alphanumeric());
        rest = &rest[offset + term.len()..];
        let inflected = endings
            .iter()
            .any(|ending| rest.strip_prefix(ending).is_some_and(starts_at_boundary));
        if boundary_before && (starts_at_boundary(rest) || inflected) {
            return true;
        }
    }
    false
}

fn starts_at_boundary(text: &str) -> bool {
    text.chars().next().is_none_or(|ch| !ch.is_alphanumeric())
}

/// Paragraph breaks are layout, not prose, so they have to survive intact.
fn check_line_breaks(context: &KeyContext<'_>, report: &mut Report) {
    let source = context.source.matches('\n').count();
    let translation = context.translation.matches('\n').count();
    if source != translation {
        report.push(
            context.file,
            context.key,
            format!("has {translation} line break(s) but the source has {source}"),
        );
    }
}

/// Gaining or losing sentence-final punctuation usually means a question became
/// a label, or a title picked up prose punctuation it should not have.
fn check_terminal_punctuation(context: &KeyContext<'_>, report: &mut Report) {
    // Armenian replaces the marks, which `armenian::check_end_mark` checks.
    if context.file == armenian::FILE {
        return;
    }
    let source = context.source.trim_end();
    let translation = context.translation.trim_end();
    // A trailing placeholder carries its own punctuation, so skip those.
    if source.ends_with('}') || translation.ends_with('}') {
        return;
    }
    let source_mark = terminal_mark(source);
    let translation_mark =
        if context.file == GREEK_FILE && translation.ends_with(GREEK_QUESTION_MARK) {
            Some(GREEK_QUESTION_MARK)
        } else {
            terminal_mark(translation)
        };
    if source_mark.map(ascii_mark) == translation_mark.map(ascii_mark) {
        return;
    }
    let detail = match (source_mark, translation_mark) {
        (Some(expected), None) => {
            format!("source ends with '{expected}' but the translation ends without punctuation")
        }
        (None, Some(found)) => {
            format!("ends with '{found}' but the source ends without punctuation")
        }
        (Some(expected), Some(found)) => {
            format!("ends with '{found}' but the source ends with '{expected}'")
        }
        (None, None) => return,
    };
    report.push(context.file, context.key, detail);
}

fn terminal_mark(text: &str) -> Option<char> {
    text.chars().last().filter(|ch| {
        TERMINAL_MARKS
            .iter()
            .any(|(ascii, wide)| ascii == ch || wide == ch)
    })
}

/// The ASCII form of a terminal mark, so its fullwidth twin and the Greek
/// question mark compare equal.
fn ascii_mark(mark: char) -> char {
    if mark == GREEK_QUESTION_MARK {
        return '?';
    }
    TERMINAL_MARKS
        .iter()
        .find(|(_, wide)| *wide == mark)
        .map_or(mark, |(ascii, _)| *ascii)
}

fn check_greek_question_marks(context: &KeyContext<'_>, report: &mut Report) {
    if context.file == GREEK_FILE && context.translation.contains('?') {
        report.push(
            context.file,
            context.key,
            "contains '?' but Greek writes the question mark as ';'",
        );
    }
}

fn check_placeholder_suffixes(
    context: &KeyContext<'_>,
    placeholders: &BTreeSet<String>,
    report: &mut Report,
) {
    let Some(marks) = ending_marks(context.file) else {
        return;
    };
    for name in placeholders {
        if placeholder_takes_suffix(context.translation, name, marks) {
            report.push(
                context.file,
                context.key,
                format!(
                    "attaches a suffix to placeholder '{name}'. Put a generic noun next to \
                     the placeholder and attach the suffix to the noun"
                ),
            );
        }
    }
}

fn check_placeholder_prefixes(
    context: &KeyContext<'_>,
    arguments: &[icu::Argument],
    report: &mut Report,
) {
    if !PREFIX_FREE_FILES.contains(&context.file) {
        return;
    }
    for argument in arguments {
        if let Some(prefix) = attached_prefix(context.translation, argument.offset) {
            report.push(
                context.file,
                context.key,
                format!(
                    "attaches '{prefix}' to the front of placeholder '{}'. Put a generic noun \
                     before the placeholder and let the noun take the change",
                    argument.name
                ),
            );
        }
    }
}

/// The marks a language writes between a word and its ending besides plain
/// letters, for the languages that must not attach an ending to a placeholder.
fn ending_marks(file: &str) -> Option<&'static [char]> {
    if BALKAN_FILES.contains(&file) {
        return Some(HYPHEN_AND_APOSTROPHES);
    }
    SUFFIXING_LANGUAGES
        .iter()
        .find(|(name, _)| *name == file)
        .map(|(_, marks)| *marks)
}

/// Whether `{name}` is directly followed by a letter or one of `marks`, as in
/// "{name}i", "{name}'i" and "{count}-ből".
fn placeholder_takes_suffix(text: &str, name: &str, marks: &[char]) -> bool {
    let reference = format!("{{{name}}}");
    text.match_indices(&reference).any(|(offset, _)| {
        text[offset + reference.len()..]
            .chars()
            .next()
            .is_some_and(|ch| ch.is_alphabetic() || marks.contains(&ch))
    })
}

/// `numbers` holds the placeholders the template declares as numbers.
fn check_sound_dependent_words(
    context: &KeyContext<'_>,
    numbers: &BTreeSet<String>,
    report: &mut Report,
) {
    let Some(language) = SOUND_DEPENDENT_WORDS
        .iter()
        .find(|language| language.file == context.file)
    else {
        return;
    };
    for (offset, _) in context.translation.match_indices('{') {
        let before = context.translation[..offset].to_lowercase();
        let Some(word) = language
            .words
            .iter()
            .find(|word| ends_with_word(&before, word))
        else {
            continue;
        };
        let name = context.translation[offset + 1..]
            .split([',', '}'])
            .next()
            .unwrap_or_default()
            .trim();
        if language.number_safe.contains(word) && numbers.contains(name) {
            continue;
        }
        report.push(
            context.file,
            context.key,
            format!(
                "puts '{}' before a placeholder, but {} changes this word with the sound \
                 that follows. Put a generic noun such as '{}' before the placeholder or \
                 reword",
                word.trim_end(),
                language.language,
                language.generic_noun
            ),
        );
    }
}

/// Whether `text` ends in `word` with no letter or digit running into it.
fn ends_with_word(text: &str, word: &str) -> bool {
    text.strip_suffix(word).is_some_and(|rest| {
        rest.chars()
            .next_back()
            .is_none_or(|ch| !ch.is_alphanumeric())
    })
}

fn check_belarusian_words_after_placeholders(context: &KeyContext<'_>, report: &mut Report) {
    if context.file != BELARUSIAN_FILE {
        return;
    }
    for (offset, _) in context.translation.match_indices('}') {
        let after = context.translation[offset + 1..].trim_start_matches(BELARUSIAN_CLOSING_QUOTES);
        let Some(rest) = after.strip_prefix(' ') else {
            continue;
        };
        let word = rest
            .split(|ch: char| !ch.is_alphabetic())
            .next()
            .unwrap_or_default();
        let lower = word.to_lowercase();
        if lower.starts_with(BELARUSIAN_VOWEL_DEPENDENT_STARTS)
            || BELARUSIAN_VOWEL_DEPENDENT_WORDS.contains(&lower.as_str())
        {
            report.push(
                context.file,
                context.key,
                format!(
                    "puts '{word}' right after a placeholder, but Belarusian writes 'у' as 'ў' \
                     and 'і' as 'й' after a vowel. Reword so the word does not follow the \
                     placeholder, as in 'У вас ужо ёсць кантакт {{displayName}}.'"
                ),
            );
        }
    }
}

/// Catalan writes the ela geminada with a middle dot, as in "cancel·la". A
/// period in its place is a common typing mistake.
fn check_catalan_middle_dot(context: &KeyContext<'_>, report: &mut Report) {
    if context.file == CATALAN_FILE && context.translation.to_lowercase().contains("l.l") {
        report.push(
            context.file,
            context.key,
            "writes 'l.l' but the ela geminada takes the middle dot, as in 'l·l'",
        );
    }
}

fn check_romanian_comma_below(context: &KeyContext<'_>, report: &mut Report) {
    if context.file != ROMANIAN_FILE {
        return;
    }
    for (cedilla, comma) in ROMANIAN_CEDILLA_LETTERS {
        if context.translation.contains(*cedilla) {
            report.push(
                context.file,
                context.key,
                format!("writes '{cedilla}' with a cedilla, Romanian takes '{comma}'"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn findings_for(file: &str, source: &str, translation: &str) -> usize {
        let context = KeyContext {
            file,
            key: "key",
            source,
            translation,
        };
        let mut report = Report::default();
        check_terminal_punctuation(&context, &mut report);
        check_greek_question_marks(&context, &mut report);
        check_uninflected_terms(&context, &mut report);
        check_hyphenated_terms(&context, &mut report);
        check_sound_dependent_words(&context, &BTreeSet::new(), &mut report);
        check_belarusian_words_after_placeholders(&context, &mut report);
        check_catalan_middle_dot(&context, &mut report);
        check_romanian_comma_below(&context, &mut report);
        report.findings.len()
    }

    fn sound_findings_with_number(file: &str, translation: &str) -> usize {
        let context = KeyContext {
            file,
            key: "key",
            source: "",
            translation,
        };
        let numbers = BTreeSet::from(["total".to_owned()]);
        let mut report = Report::default();
        check_sound_dependent_words(&context, &numbers, &mut report);
        report.findings.len()
    }

    fn arm_findings(file: &str, key: &str, translation: &str) -> usize {
        let parsed = icu::parse(translation).expect("should parse");
        let mut report = Report::default();
        check_explicit_arms(file, key, &parsed, &mut report);
        report.findings.len()
    }

    fn suffix_findings(file: &str, translation: &str) -> usize {
        let context = KeyContext {
            file,
            key: "key",
            source: "",
            translation,
        };
        let placeholders = BTreeSet::from(["name".to_owned()]);
        let mut report = Report::default();
        check_placeholder_suffixes(&context, &placeholders, &mut report);
        report.findings.len()
    }

    #[test]
    fn turkish_suffixes_go_on_a_noun() {
        assert_eq!(
            suffix_findings(TURKISH_FILE, "{name} kullanıcısını engelle"),
            0
        );
        assert_eq!(
            suffix_findings(TURKISH_FILE, "{name}, {name} kullanıcısını ekledi"),
            0
        );
        assert_eq!(suffix_findings(TURKISH_FILE, "“{name}” mesajına"), 0);
        assert_eq!(
            suffix_findings(TURKISH_FILE, "{name, plural, other {{name} kişi}}"),
            0
        );
        assert_eq!(suffix_findings(TURKISH_FILE, "{name}'i engelle"), 1);
        assert_eq!(suffix_findings(TURKISH_FILE, "{name}’i engelle"), 1);
        assert_eq!(suffix_findings(TURKISH_FILE, "{name}i engelle"), 1);
        assert_eq!(suffix_findings(TURKISH_FILE, "{name} ve {name}'den"), 1);
    }

    #[test]
    fn hungarian_suffixes_go_on_a_noun() {
        assert_eq!(
            suffix_findings(HUNGARIAN_FILE, "Letiltja a(z) {name} felhasználót?"),
            0
        );
        assert_eq!(suffix_findings(HUNGARIAN_FILE, "„{name}” csoport"), 0);
        assert_eq!(suffix_findings(HUNGARIAN_FILE, "{name}, {name} és"), 0);
        assert_eq!(suffix_findings(HUNGARIAN_FILE, "{name}-nak"), 1);
        assert_eq!(suffix_findings(HUNGARIAN_FILE, "{name}nak"), 1);
        assert_eq!(suffix_findings(HUNGARIAN_FILE, "{name} és {name}-ből"), 1);
    }

    #[test]
    fn balkan_endings_go_on_a_generic_noun() {
        assert_eq!(
            suffix_findings(CROATIAN_FILE, "Blokiraj korisnika {name}?"),
            0
        );
        assert_eq!(suffix_findings(ROMANIAN_FILE, "{name}-ul"), 1);
        assert_eq!(suffix_findings(ALBANIAN_FILE, "{name}’i"), 1);
        assert_eq!(suffix_findings(BULGARIAN_FILE, "{name}-а"), 1);
        assert_eq!(suffix_findings(serbian::LATIN_FILE, "{name}a"), 1);
    }

    #[test]
    fn caucasus_and_belarusian_endings_go_on_a_generic_noun() {
        assert_eq!(
            suffix_findings(BELARUSIAN_FILE, "Заблакіраваць карыстальніка {name}?"),
            0
        );
        assert_eq!(
            suffix_findings(AZERBAIJANI_FILE, "{name} istifadəçisini"),
            0
        );
        assert_eq!(suffix_findings(armenian::FILE, "{name} օգտատիրոջը"), 0);
        assert_eq!(suffix_findings(GEORGIAN_FILE, "{name} მომხმარებელმა"), 0);
        assert_eq!(suffix_findings(BELARUSIAN_FILE, "{name}а"), 1);
        assert_eq!(suffix_findings(AZERBAIJANI_FILE, "{name}'i"), 1);
        assert_eq!(suffix_findings(armenian::FILE, "{name}-ին"), 1);
        assert_eq!(suffix_findings(GEORGIAN_FILE, "{name}-მა"), 1);
    }

    #[test]
    fn suffixes_on_placeholders_pass_outside_the_listed_languages() {
        assert_eq!(suffix_findings("app_de.arb", "{name}s Kontakt"), 0);
    }

    #[test]
    fn irish_and_luxembourgish_attach_nothing_after_placeholders() {
        assert_eq!(suffix_findings(irish::FILE, "{name}'s"), 1);
        assert_eq!(suffix_findings(irish::FILE, "{name}-anna"), 1);
        assert_eq!(suffix_findings(luxembourgish::FILE, "{name}s Kontakt"), 1);
        assert_eq!(suffix_findings(luxembourgish::FILE, "{name}’s Kontakt"), 1);
        assert_eq!(suffix_findings(luxembourgish::FILE, "{name}-en"), 1);
        assert_eq!(
            suffix_findings(luxembourgish::FILE, "de Benotzer {name} huet"),
            0
        );
    }

    fn prefix_findings(file: &str, translation: &str) -> usize {
        let context = KeyContext {
            file,
            key: "key",
            source: "",
            translation,
        };
        let parsed = icu::parse(translation).expect("should parse");
        let mut report = Report::default();
        check_placeholder_prefixes(&context, &parsed.arguments, &mut report);
        report.findings.len()
    }

    #[test]
    fn irish_and_luxembourgish_attach_nothing_before_placeholders() {
        for translation in [
            "le h{name}",
            "i n-{name}",
            "an t-{name}",
            "d'{name}",
            "m’{name}",
            "{count, plural, other {h{count}}}",
        ] {
            assert_eq!(
                prefix_findings(irish::FILE, translation),
                1,
                "{translation}"
            );
        }
        assert_eq!(prefix_findings(luxembourgish::FILE, "d'{name}"), 1);
        assert_eq!(prefix_findings(irish::FILE, "ar “{message}”"), 0);
        assert_eq!(prefix_findings(irish::FILE, "le {name}"), 0);
        assert_eq!(prefix_findings(irish::FILE, "-{name}"), 0);
        assert_eq!(prefix_findings(luxembourgish::FILE, "„{message}“"), 0);
        assert_eq!(prefix_findings(luxembourgish::FILE, "{a}/{b}"), 0);
        assert_eq!(prefix_findings("app_fr.arb", "d'{name}"), 0);
    }

    #[test]
    fn words_before_need_whitespace_in_between() {
        fn before_brace(text: &str) -> Option<&str> {
            word_before(text, text.find('{').expect("should have a brace"))
        }
        assert_eq!(before_brace("le {x}"), Some("le"));
        assert_eq!(before_brace("an t-úsáideoir {x}"), Some("úsáideoir"));
        assert_eq!(before_brace("a(n) {x}"), None);
        assert_eq!(before_brace("d'{x}"), None);
        assert_eq!(before_brace(" {x}"), None);
    }

    #[test]
    fn balkan_files_keep_air_without_an_ending() {
        let source = "Open Air";
        assert_eq!(
            findings_for(CROATIAN_FILE, source, "Otvori aplikaciju Air"),
            0
        );
        assert_eq!(findings_for(ROMANIAN_FILE, source, "Deschideți Air-ul"), 1);
        assert_eq!(findings_for(ALBANIAN_FILE, source, "Hap Air’in"), 1);
        assert_eq!(findings_for(MACEDONIAN_FILE, source, "Отвори го Airот"), 1);
        assert_eq!(findings_for(BULGARIAN_FILE, source, "„Air“ е отворен"), 0);
        assert_eq!(findings_for("app_de.arb", source, "Air-Konto öffnen"), 0);
    }

    #[test]
    fn belarusian_and_azerbaijani_keep_air_without_an_ending() {
        let source = "Open Air";
        assert_eq!(findings_for(BELARUSIAN_FILE, source, "у Air"), 0);
        assert_eq!(findings_for(BELARUSIAN_FILE, source, "праграма Air"), 0);
        assert_eq!(findings_for(BELARUSIAN_FILE, source, "у Air-е"), 1);
        assert_eq!(findings_for(AZERBAIJANI_FILE, source, "Air tətbiqində"), 0);
        assert_eq!(findings_for(AZERBAIJANI_FILE, source, "Air'də"), 1);
        assert_eq!(findings_for(AZERBAIJANI_FILE, source, "Air-da"), 1);
    }

    #[test]
    fn irish_keeps_air_without_an_ending() {
        let source = "Open Air";
        assert_eq!(findings_for(irish::FILE, source, "Oscail an aip Air"), 0);
        assert_eq!(findings_for(irish::FILE, source, "Airanna"), 1);
        assert_eq!(findings_for(irish::FILE, source, "Air-anna"), 1);
        assert_eq!(findings_for(irish::FILE, source, "Air'a"), 1);
    }

    #[test]
    fn armenian_and_georgian_hyphenate_endings_on_air() {
        let source = "on Air";
        assert_eq!(findings_for(armenian::FILE, source, "Air-ում"), 0);
        assert_eq!(findings_for(armenian::FILE, source, "Air հաշիվ"), 0);
        assert_eq!(findings_for(armenian::FILE, source, "Միանալ Air-ին։"), 0);
        assert_eq!(findings_for(armenian::FILE, source, "Airում"), 1);
        assert_eq!(findings_for(armenian::FILE, source, "Air’ում"), 1);
        assert_eq!(findings_for(armenian::FILE, source, "Air-ში"), 1);
        assert_eq!(findings_for(armenian::FILE, source, "Air-um"), 1);
        assert_eq!(findings_for(GEORGIAN_FILE, source, "Air-ში"), 0);
        assert_eq!(findings_for(GEORGIAN_FILE, source, "Air ანგარიში"), 0);
        assert_eq!(findings_for(GEORGIAN_FILE, source, "Airში"), 1);
        assert_eq!(findings_for(GEORGIAN_FILE, source, "Air-ում"), 1);
        assert_eq!(findings_for("app_de.arb", source, "Air-Konto"), 0);
    }

    #[test]
    fn belarusian_vowel_dependent_words_do_not_follow_placeholders() {
        let source = "{name} already";
        assert_eq!(findings_for(BELARUSIAN_FILE, source, "{name} ужо"), 1);
        assert_eq!(findings_for(BELARUSIAN_FILE, source, "{name} ўжо"), 1);
        assert_eq!(findings_for(BELARUSIAN_FILE, source, "{date} у {time}"), 1);
        assert_eq!(findings_for(BELARUSIAN_FILE, source, "«{name}» у чаце"), 1);
        assert_eq!(
            findings_for(BELARUSIAN_FILE, source, "{first} й {second}"),
            1
        );
        assert_eq!(
            findings_for(BELARUSIAN_FILE, source, "{first} і {second}"),
            0
        );
        assert_eq!(findings_for(BELARUSIAN_FILE, source, "{date} а {time}"), 0);
        assert_eq!(findings_for(BELARUSIAN_FILE, source, "{name}, у вас"), 0);
        assert_eq!(
            findings_for(BELARUSIAN_FILE, source, "У вас ужо ёсць {name}"),
            0
        );
        assert_eq!(findings_for("app_uk.arb", source, "{name} у чаті"), 0);
    }

    #[test]
    fn belarusian_z_stays_before_numbers_only() {
        let source = "Uploading {current} of {total}";
        assert_eq!(
            findings_for(BELARUSIAN_FILE, source, "з карыстальнікам {name}"),
            0
        );
        assert_eq!(findings_for(BELARUSIAN_FILE, source, "з {name}"), 1);
        assert_eq!(findings_for(BELARUSIAN_FILE, source, "са {name}"), 1);
        assert_eq!(
            sound_findings_with_number(BELARUSIAN_FILE, "{current} з {total}"),
            0
        );
        assert_eq!(
            sound_findings_with_number(BELARUSIAN_FILE, "{current} са {total}"),
            1
        );
        assert_eq!(
            sound_findings_with_number(BELARUSIAN_FILE, "{current} з {name}"),
            1
        );
    }

    #[test]
    fn number_placeholders_come_from_the_declared_types() {
        let metadata = parse_metadata(&serde_json::json!({
            "description": "Upload progress of a share",
            "placeholders": {
                "current": {"type": "int"},
                "size": {"type": "double"},
                "name": {"type": "String"},
                "plain": {}
            }
        }));
        let file = ArbFile {
            name: "app_en.arb".to_owned(),
            messages: BTreeMap::new(),
            metadata: BTreeMap::from([("key".to_owned(), metadata)]),
        };
        assert_eq!(
            file.number_placeholders("key"),
            BTreeSet::from(["current".to_owned(), "size".to_owned()])
        );
        assert_eq!(file.declared_placeholders("key").len(), 4);
        assert!(file.number_placeholders("missing").is_empty());
    }

    #[test]
    fn locale_checks_know_which_placeholders_are_numbers() {
        let template_json = serde_json::json!({
            "progress": "Uploading {current} of {total}",
            "@progress": {
                "description": "Upload progress of a share",
                "placeholders": {"current": {"type": "int"}, "total": {"type": "int"}}
            },
            "chat": "Chat with {name}",
            "@chat": {
                "description": "Title of a chat",
                "placeholders": {"name": {"type": "String"}}
            }
        });
        let template = arb_file("app_en.arb", &template_json);
        let locale = arb_file(
            BELARUSIAN_FILE,
            &serde_json::json!({
                "progress": "Запампоўка {current} з {total}",
                "chat": "Чат з {name}"
            }),
        );
        let mut report = Report::default();
        check_locale(&locale, &template, &mut report);
        let keys: Vec<&str> = report
            .findings
            .iter()
            .map(|finding| finding.key.as_str())
            .collect();
        assert_eq!(keys, ["chat"]);
    }

    fn arb_file(name: &str, json: &Value) -> ArbFile {
        let entries = json.as_object().expect("should be an object").clone();
        ArbFile::from_entries(name.to_owned(), entries).expect("should load")
    }

    #[test]
    fn explicit_arms_are_banned_where_the_category_holds_more_numbers() {
        let one = "{count, plural, =1 {Jedan uređaj} other {{count} uređaja}}";
        assert_eq!(arm_findings(CROATIAN_FILE, "key", one), 1);
        assert_eq!(arm_findings(serbian::LATIN_FILE, "key", one), 1);
        assert_eq!(arm_findings("app_de.arb", "key", one), 0);
        assert_eq!(
            arm_findings(CROATIAN_FILE, "shareScreen_recipients", one),
            0
        );
        let zero = "{count, plural, =0 {Nema uređaja} other {{count} uređaja}}";
        assert_eq!(arm_findings(CROATIAN_FILE, "key", zero), 0);
        assert_eq!(arm_findings("app_lv.arb", "key", zero), 1);
        let two = "{count, plural, =2 {Dve napravi} other {{count} naprav}}";
        assert_eq!(arm_findings("app_sl.arb", "key", two), 1);
        let belarusian = "{count, plural, =1 {Адна прылада} other {{count} прылады}}";
        assert_eq!(arm_findings(BELARUSIAN_FILE, "key", belarusian), 1);
        let armenian = "{count, plural, =1 {Մեկ սարք} other {{count} սարք}}";
        assert_eq!(arm_findings(armenian::FILE, "key", armenian), 1);
        let georgian = "{count, plural, =1 {ერთი მოწყობილობა} other {{count} მოწყობილობა}}";
        assert_eq!(arm_findings(GEORGIAN_FILE, "key", georgian), 0);
        let irish = "{count, plural, =0 {Níl aon ghléas} =1 {Gléas amháin} =2 {Dhá ghléas} \
                     other {{count} gléas}}";
        assert_eq!(arm_findings(irish::FILE, "key", irish), 0);
        let luxembourgish = "{count, plural, =0 {Keng Geräter} =1 {Ee Gerät} other {{count} \
                             Geräter}}";
        assert_eq!(arm_findings(luxembourgish::FILE, "key", luxembourgish), 0);
    }

    #[test]
    fn sound_dependent_words_stay_away_from_placeholders() {
        let source = "Chat with {name}";
        assert_eq!(findings_for(CROATIAN_FILE, source, "Razgovor s {name}"), 1);
        assert_eq!(findings_for(BOSNIAN_FILE, source, "Razgovor sa {name}"), 1);
        assert_eq!(
            findings_for(CROATIAN_FILE, source, "Razgovor s korisnikom {name}"),
            0
        );
        assert_eq!(
            findings_for(serbian::CYRILLIC_FILE, source, "Ћаскање са {name}"),
            1
        );
        assert_eq!(findings_for(BULGARIAN_FILE, source, "Чат със {name}"), 1);
        assert_eq!(
            findings_for(BULGARIAN_FILE, source, "Чат с потребителя {name}"),
            0
        );
        assert_eq!(
            findings_for(MACEDONIAN_FILE, source, "Разговор со {name}"),
            0
        );
    }

    #[test]
    fn romanian_takes_the_comma_below() {
        assert_eq!(findings_for(ROMANIAN_FILE, "Delete", "Ștergeți"), 0);
        assert_eq!(findings_for(ROMANIAN_FILE, "Delete", "Ştergeţi"), 2);
        assert_eq!(findings_for("app_tr.arb", "Delete", "Şimdi sil"), 0);
    }

    #[test]
    fn word_matching_respects_boundaries() {
        assert!(contains_word("New Air contact", "Air", &[]));
        assert!(contains_word("Neuer Air-Kontakt", "Air", &[]));
        assert!(contains_word("Air", "Air", &[]));
        assert!(!contains_word("Airport shuttle", "Air", &[]));
        assert!(!contains_word("Nouveau contact", "Air", &[]));
    }

    #[test]
    fn word_matching_finds_later_occurrences() {
        assert!(contains_word("Airport near Air HQ", "Air", &[]));
    }

    #[test]
    fn word_matching_accepts_listed_endings_only() {
        assert!(contains_word("Liitu Airiga", "Air", ESTONIAN_CASE_ENDINGS));
        assert!(contains_word("Airile", "Air", ESTONIAN_CASE_ENDINGS));
        assert!(contains_word("Airi konto", "Air", ESTONIAN_CASE_ENDINGS));
        assert!(!contains_word("Airport", "Air", ESTONIAN_CASE_ENDINGS));
        assert!(!contains_word("Liitu Airiga", "Air", &[]));
    }

    #[test]
    fn word_matching_accepts_finnish_endings() {
        assert!(contains_word("Liity Airiin", "Air", FINNISH_CASE_ENDINGS));
        assert!(contains_word("Airissa", "Air", FINNISH_CASE_ENDINGS));
        assert!(contains_word("Päivitä Air", "Air", FINNISH_CASE_ENDINGS));
        assert!(contains_word("Air-tili", "Air", FINNISH_CASE_ENDINGS));
        assert!(!contains_word("Airport", "Air", FINNISH_CASE_ENDINGS));
        assert!(!contains_word("Liitu Airiga", "Air", FINNISH_CASE_ENDINGS));
    }

    #[test]
    fn fullwidth_marks_match_their_ascii_forms() {
        assert_eq!(terminal_mark("已复制到剪贴板。").map(ascii_mark), Some('.'));
        assert_eq!(terminal_mark("确定要关闭吗？").map(ascii_mark), Some('?'));
        assert_eq!(terminal_mark("请检查该网址：").map(ascii_mark), Some(':'));
        assert_eq!(terminal_mark("Copied to clipboard."), Some('.'));
        assert_eq!(terminal_mark("已复制到剪贴板"), None);
    }

    #[test]
    fn greek_questions_end_with_a_semicolon() {
        assert_eq!(
            findings_for(GREEK_FILE, "Delete chat?", "Διαγραφή συνομιλίας;"),
            0
        );
        assert_eq!(
            findings_for(GREEK_FILE, "Delete chat?", "Διαγραφή συνομιλίας?"),
            1
        );
        assert_eq!(
            findings_for(GREEK_FILE, "Delete chat.", "Διαγραφή συνομιλίας;"),
            1
        );
        assert_eq!(
            findings_for(GREEK_FILE, "Delete chat", "Διαγραφή συνομιλίας;"),
            1
        );
    }

    #[test]
    fn semicolons_end_no_question_outside_greek() {
        assert_eq!(
            findings_for("app_fr.arb", "Delete chat?", "Supprimer la discussion ;"),
            1
        );
        assert_eq!(
            findings_for("app_fr.arb", "Delete chat?", "Supprimer la discussion ?"),
            0
        );
    }

    #[test]
    fn catalan_rejects_eliding_words_before_placeholders() {
        let source = "Messages from {name}";
        assert_eq!(findings_for(CATALAN_FILE, source, "Missatges de {name}"), 1);
        assert_eq!(findings_for(CATALAN_FILE, source, "Missatges d'{name}"), 1);
        assert_eq!(findings_for(CATALAN_FILE, source, "Missatges d’{name}"), 1);
        assert_eq!(findings_for(CATALAN_FILE, source, "El {name} escriu"), 1);
        assert_eq!(findings_for(CATALAN_FILE, source, "Obriu l'{name}"), 1);
        assert_eq!(
            findings_for(CATALAN_FILE, source, "Missatges del {name}"),
            1
        );
        assert_eq!(findings_for(CATALAN_FILE, source, "Envia al {name}"), 1);
        assert_eq!(findings_for(CATALAN_FILE, source, "Enviat pel {name}"), 1);
        assert_eq!(
            findings_for(CATALAN_FILE, source, "Fins al final {name}"),
            0
        );
        assert_eq!(
            findings_for(CATALAN_FILE, source, "Missatges del contacte {name}"),
            0
        );
        assert_eq!(findings_for(CATALAN_FILE, source, "Fins a {name}"), 0);
        assert_eq!(findings_for(CATALAN_FILE, source, "El model {name}"), 0);
        assert_eq!(findings_for("app_es.arb", source, "Mensajes de {name}"), 0);
    }

    #[test]
    fn catalan_ela_geminada_takes_the_middle_dot() {
        assert_eq!(findings_for(CATALAN_FILE, "Cancel", "Cancel·la"), 0);
        assert_eq!(findings_for(CATALAN_FILE, "Cancel", "Cancel.la"), 1);
        assert_eq!(findings_for(CATALAN_FILE, "Cancel", "Sol.licitud"), 1);
        assert_eq!(findings_for("app_fr.arb", "Cancel", "Cancel.la"), 0);
    }

    #[test]
    fn bare_placeholders_are_fragments() {
        assert_eq!(sole_placeholder("{user1}"), Some("user1"));
        assert_eq!(sole_placeholder(" {user1} "), Some("user1"));
    }

    #[test]
    fn whole_messages_are_not_fragments() {
        assert_eq!(sole_placeholder("{user1} added {user2}"), None);
        assert_eq!(sole_placeholder("Copied to clipboard"), None);
        assert_eq!(
            sole_placeholder("{count, plural, one {{count} device} other {{count} devices}}"),
            None
        );
    }
}
