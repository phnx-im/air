// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Luxembourgish n-rule and Air.
//!
//! Luxembourgish drops a final n before most consonants, as in "an Air" next
//! to "a Kontakt trieden". The app cannot know how a placeholder starts, so
//! `GLOSSARY_lb.md` writes such a word in its bracket form before one, as in
//! "vu(n) {total}", and keeps words on -n away from it.

use super::{
    KeyContext, LINK_PLACEHOLDERS, PROTECTED_TERMS, Report, attached_prefix, icu::Argument,
    starts_ending, term_starts, word_before,
};

pub(super) const FILE: &str = "app_lb.arb";

/// The forms without n of the words `GLOSSARY_lb.md` lists under the n-rule,
/// in the order of its list, with its examples of infinitives and participles.
/// Every form with n ends in n, and the glossary rules out any word on -n
/// before a placeholder.
// spellchecker:off
const N_LESS_FORMS: &[&str] = &[
    "de",
    "e",
    "ee",
    "kee",
    "dëse",
    "dee",
    "deene",
    "mäi",
    "säi",
    "äre",
    "eise",
    "hire",
    "senge",
    "menge",
    "jidderee",
    "anere",
    "alle",
    "a",
    "u",
    "vu",
    "viru",
    "wa",
    "da",
    "scho",
    "nëmme",
    "hie",
    "wie",
    "hu",
    "si",
    "gi",
    "goufe",
    "kënne",
    "ka",
    "konnte",
    "musse",
    "wëlle",
    "solle",
    "sti",
    "schécke",
    "läsche",
    "unhuele",
    "eropgeluede",
    "ugewise",
    "opgehuewe",
    "neie",
    "leschte",
    "éischte",
    "nächste",
    "eegene",
];

/// The articles, alone or merged with a preposition, that `GLOSSARY_lb.md`
/// keeps away from Air. The article goes with a compound instead, as in "den
/// Air-Kont".
const ARTICLES: &[&str] = &[
    "de", "den", "dem", "der", "des", "e", "en", "eng", "engem", "enger", "am", "um", "vum", "zum",
    "beim", "mam", "virum",
];
// spellchecker:on

const ELIDED_ARTICLES: &[&str] = &["d'", "d’"];

/// The n-rule reads through an opening quote to the quoted text, which is why
/// the glossary writes "op „{message}“" and not "an „{message}“".
const OPENING_QUOTES: &[char] = &['„', '‚'];

const APOSTROPHES: &[char] = &['\'', '’'];

pub(super) fn check_n_rule(context: &KeyContext<'_>, arguments: &[Argument], report: &mut Report) {
    if context.file != FILE {
        return;
    }
    for argument in arguments {
        if LINK_PLACEHOLDERS.contains(&argument.name.as_str()) {
            continue;
        }
        let quoted = context.translation[..argument.offset].trim_end_matches(OPENING_QUOTES);
        let Some(word) = word_before(context.translation, quoted.len()) else {
            continue;
        };
        if follows_n_rule(word) {
            report.push(
                context.file,
                context.key,
                format!(
                    "puts '{word}' directly before placeholder '{}', but the n-rule makes the \
                     end of this word depend on how the placeholder starts. Write the bracket \
                     form, as in 'vu(n)' or 'kënne(n)', or reword where a noun or a plural on \
                     -n stands there",
                    argument.name
                ),
            );
        }
    }
}

fn follows_n_rule(word: &str) -> bool {
    let word = word.to_lowercase();
    word.ends_with('n') || N_LESS_FORMS.contains(&word.as_str())
}

pub(super) fn check_air(context: &KeyContext<'_>, report: &mut Report) {
    if context.file != FILE {
        return;
    }
    for term in PROTECTED_TERMS {
        for offset in term_starts(context.translation, term) {
            let rest = &context.translation[offset + term.len()..];
            if starts_compound(rest) {
                continue;
            }
            if takes_ending(rest) {
                report.push(
                    context.file,
                    context.key,
                    format!(
                        "gives the product name \"{term}\" an ending. Air stays bare, and a \
                         compound continues with a capital letter, as in \"Air-Kont\""
                    ),
                );
            }
            if let Some(article) = article_before(context.translation, offset) {
                report.push(
                    context.file,
                    context.key,
                    format!(
                        "puts the article '{article}' before the product name \"{term}\". Air \
                         takes no article. Write \"op Air\" or \"vun Air\", or let a compound \
                         take the article, as in \"den Air-Kont\""
                    ),
                );
            }
        }
    }
}

/// Whether `rest` continues Air as the first part of a compound, as in
/// "Air-Kont".
fn starts_compound(rest: &str) -> bool {
    rest.strip_prefix('-')
        .and_then(|compound| compound.chars().next())
        .is_some_and(char::is_uppercase)
}

/// Whether `rest` attaches an ending to Air, as in "Airs", "Air's" or
/// "Air-en".
fn takes_ending(rest: &str) -> bool {
    match rest.strip_prefix('-') {
        Some(ending) => ending.chars().next().is_some_and(char::is_lowercase),
        None => starts_ending(rest, APOSTROPHES),
    }
}

fn article_before(text: &str, offset: usize) -> Option<&str> {
    if let Some(prefix) = attached_prefix(text, offset) {
        return ELIDED_ARTICLES
            .contains(&prefix.to_lowercase().as_str())
            .then_some(prefix);
    }
    word_before(text, offset).filter(|word| ARTICLES.contains(&word.to_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate_l10n::icu;

    fn findings_in(file: &str, translation: &str) -> usize {
        let context = KeyContext {
            file,
            key: "key",
            source: "",
            translation,
        };
        let parsed = icu::parse(translation).expect("should parse");
        let mut report = Report::default();
        check_n_rule(&context, &parsed.arguments, &mut report);
        check_air(&context, &mut report);
        report.findings.len()
    }

    fn findings(translation: &str) -> usize {
        findings_in(FILE, translation)
    }

    #[test]
    fn bare_n_rule_words_do_not_stand_before_placeholders() {
        for translation in [
            "Leeft an {count} Deeg of",
            "Leeft a {count} Deeg of",
            "{current} vun {total}",
            "{current} vu {total}",
            "Geschéckt de {date}",
            "Geschéckt den {date}",
            "wann {displayName} …",
            "Wa {displayName} …",
            "Un: {first} an {second}",
            "Mir kënnen {count} Fichieren deelen",
            "Dir kënnt schécke {count}",
            "Minutten {count}",
            "Zeechen {count}",
            "Geschéckt eropgeluede {count}",
            "mat Äre {name}",
            "huet an „{message}“ reagéiert",
        ] {
            assert_eq!(findings(translation), 1, "{translation}");
        }
    }

    #[test]
    fn n_rule_words_count_inside_plural_arms_and_before_them() {
        let arms = "{count, plural, one {an {count} Dag} other {a {count} Deeg}}";
        assert_eq!(findings(arms), 2);
        assert_eq!(findings("an {count, plural, one {Dag} other {Deeg}}"), 1);
        let selector = "{kind, select, admin {{name}} other {{name}}}";
        assert_eq!(findings(selector), 0);
    }

    #[test]
    fn bracket_forms_stand_before_placeholders() {
        for translation in [
            "Leeft a(n) {count} Deeg of",
            "{current} vu(n) {total}",
            "Geschéckt de(n) {date} um {time}",
            "wa(nn) {displayName} …",
            "anere(n) {count}",
            "{count, plural, one {a(n) {count} Dag} other {a(n) {count} Deeg}}",
        ] {
            assert_eq!(findings(translation), 0, "{translation}");
        }
    }

    #[test]
    fn listed_words_stand_before_placeholders() {
        for word in [
            "Nach",
            "maximal",
            "mindestens",
            "bis zu",
            "um",
            "mat",
            "fir",
            "op",
            "no",
            "bei",
            "iwwer",
            "datt",
            "ob",
            "well",
            "wat",
            "mee",
            // spellchecker:ignore-next-line
            "oder",
            "huet",
            "hutt",
            "ass",
            "gouf",
            "kritt",
            "Un:",
            "/",
            "·",
            "Benotzer",
            "Kontakt",
            "Air-Kontakt",
            "Grupp",
            "Gruppechat",
            "Chat",
            "Gerät",
            "Benotzernumm",
            "Numm",
            "Invitatiounscode",
            "Fichier",
        ] {
            let translation = format!("{word} {{name}}");
            assert_eq!(findings(&translation), 0, "{translation}");
        }
        assert_eq!(findings("mat {emoji} op „{message}“ reagéiert"), 0);
    }

    #[test]
    fn link_placeholders_take_any_word_before_them() {
        assert_eq!(
            findings("Wann Dir e Kont uleet, akzeptéiert Dir den {termsOfUseLink}."),
            0
        );
        assert_eq!(
            findings("Fir Push-Notifikatiounen z'erlaben, {settingsLink}."),
            0
        );
        assert_eq!(findings("an {settingsLink}"), 0);
        assert_eq!(findings("an {settings}"), 1);
    }

    #[test]
    fn air_takes_no_ending() {
        for translation in ["Airs Kont", "Air's Kont", "Air’s Kont", "Air-en", "Air-s"] {
            assert_eq!(findings(translation), 1, "{translation}");
        }
    }

    #[test]
    fn air_compounds_continue_with_a_capital() {
        for translation in [
            "Air-Kont",
            "Ären Air-Kont",
            "den Air-Kont",
            "d'Air-App",
            "Neien Air-Kontakt",
            "Air- a Kontaktufroen",
        ] {
            assert_eq!(findings(translation), 0, "{translation}");
        }
    }

    #[test]
    fn air_takes_no_article() {
        for translation in [
            "den Air",
            "Den Air aktualiséieren",
            "d'Air",
            "d’Air",
            "vum Air",
            "en Air",
        ] {
            assert_eq!(findings(translation), 1, "{translation}");
        }
    }

    #[test]
    fn air_stands_bare_after_prepositions() {
        for translation in [
            "Chatte mer op Air",
            "an Air aloggen",
            "dës Versioun vun Air",
            "Air bäitrieden",
            "Air",
            "„Air“",
            "Maacht Google Play op an aktualiséiert Air.",
        ] {
            assert_eq!(findings(translation), 0, "{translation}");
        }
    }

    #[test]
    fn other_languages_keep_their_own_rules() {
        assert_eq!(findings_in("app_de.arb", "vun {total}"), 0);
        assert_eq!(findings_in("app_de.arb", "den Air"), 0);
    }
}
