// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Irish initial mutations.
//!
//! Irish changes how a word starts after certain words, as "le" turns "Áine"
//! into "le hÁine" and "i" turns "Gaillimh" into "i nGaillimh". The app cannot
//! mutate a name or a number in a placeholder, and Air never mutates, so
//! `GLOSSARY_ga.md` keeps every such word away from both.

use super::{
    KeyContext, LINK_PLACEHOLDERS, PROTECTED_TERMS, Report, attached_prefix, icu::Argument,
    word_before,
};

pub(super) const FILE: &str = "app_ga.arb";

/// The words `GLOSSARY_ga.md` lists as changing the next word, in the order of
/// its table rows (lenition, h before a vowel, eclipsis), then its compound
/// forms and the forms that alternate with the next sound. The t-prefix and
/// elision rows add no new word. The article after a preposition, as in "ag
/// an", ends in "an". "d'" and "m'" attach to the next word, which the prefix
/// check catches.
// spellchecker:off
const MUTATION_TRIGGERS: &[&str] = &[
    "do", "de", "ó", "faoi", "ar", "roimh", "trí", "thar", "um", "mar", "gan", "idir", "a", "mo",
    "aon", "dhá", "chéad", "ní", "níor", "ba", "má", "sa", "den", "don", "an", "le", "go", "na",
    "ná", "chomh", "cá", "dé", "ceithre", "sé", "i", "ár", "bhur", "faoin", "ón", "seacht", "ocht",
    "naoi", "deich", "nach", "dá", "mura", "sula", "lena", "lenár", "ina", "inár", "faoina", "óna",
    "trína", "dár", "in", "san",
];

/// The words `GLOSSARY_ga.md` rules out directly before Air, with every form
/// of the article it names. "i" becomes "in" before a vowel, as in "in Air".
const BANNED_BEFORE_AIR: &[&str] = &[
    "le", "go", "do", "de", "mo", "na", "ná", "chomh", "a", "ár", "bhur", "ba", "an", "sa", "san",
    "sna", "den", "don", "ón", "faoin", "i",
];
// spellchecker:on

pub(super) fn check_mutation_triggers(
    context: &KeyContext<'_>,
    arguments: &[Argument],
    report: &mut Report,
) {
    if context.file != FILE {
        return;
    }
    for argument in arguments {
        if LINK_PLACEHOLDERS.contains(&argument.name.as_str()) {
            continue;
        }
        let Some(word) = word_before(context.translation, argument.offset) else {
            continue;
        };
        if MUTATION_TRIGGERS.contains(&word.to_lowercase().as_str()) {
            report.push(
                context.file,
                context.key,
                format!(
                    "puts '{word}' directly before placeholder '{}', but Irish changes how the \
                     next word starts after it. Put a generic noun such as 'an t-úsáideoir' \
                     before the placeholder and let it take the change, or use a word that \
                     changes nothing, such as 'ag', 'chuig' or 'go dtí'",
                    argument.name
                ),
            );
        }
    }
}

/// Endings on Air are left to `check_uninflected_terms`.
pub(super) fn check_air(context: &KeyContext<'_>, report: &mut Report) {
    if context.file != FILE {
        return;
    }
    for term in PROTECTED_TERMS {
        for (offset, _) in context.translation.match_indices(term) {
            if let Some(prefix) = attached_prefix(context.translation, offset) {
                report.push(
                    context.file,
                    context.key,
                    format!(
                        "gives the product name \"{term}\" the prefix '{prefix}'. Air never \
                         mutates. Let a generic noun take the change, as in \"leis an aip Air\""
                    ),
                );
            } else if let Some(word) = word_before(context.translation, offset)
                .filter(|word| BANNED_BEFORE_AIR.contains(&word.to_lowercase().as_str()))
            {
                report.push(
                    context.file,
                    context.key,
                    format!(
                        "puts '{word}' directly before the product name \"{term}\", which would \
                         mutate it. Write \"in Air\" for \"i Air\", or let a generic noun take \
                         the change, as in \"leis an aip Air\""
                    ),
                );
            }
        }
    }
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
        check_mutation_triggers(&context, &parsed.arguments, &mut report);
        check_air(&context, &mut report);
        report.findings.len()
    }

    fn findings(translation: &str) -> usize {
        findings_in(FILE, translation)
    }

    #[test]
    fn triggers_do_not_stand_before_placeholders() {
        assert_eq!(findings("Teachtaireacht le {displayName}"), 1);
        assert_eq!(findings("Ó {displayName}"), 1);
        assert_eq!(findings("an gléas atá ag an {device}"), 1);
        assert_eq!(findings("Rachaidh sé in éag i {count} lá"), 1);
        assert_eq!(findings("in {count} lá"), 1);
        assert_eq!(findings("sa {groupName}"), 1);
        assert_eq!(findings("Ní {count}"), 1);
        assert_eq!(findings("lenár {displayName}"), 1);
        assert_eq!(findings("Dé {date}"), 1);
        assert_eq!(findings("le\u{a0}{count}"), 1);
    }

    #[test]
    fn triggers_count_inside_plural_arms_and_before_them() {
        let arms = "{count, plural, one {le {count} duine} other {ó {count} duine}}";
        assert_eq!(findings(arms), 2);
        assert_eq!(findings("le {count, plural, one {aon} other {{count}}}"), 1);
        let selector = "{kind, select, mo {{name}} other {{name}}}";
        assert_eq!(findings(selector), 0);
    }

    #[test]
    fn safe_words_stand_before_placeholders() {
        let safe = [
            "D'athraigh {user} ainm an ghrúpa {old_name} go dtí {new_name}",
            "Rachaidh sé in éag i gceann {count} lá",
            "an gléas atá ag {displayName}",
            "Sheol tú iarratas teagmhála chuig {displayName}.",
            "Chuir {user1} {user2} leis an ngrúpa.",
            "Thug {user} freagairt {emoji} ar “{message}”",
            "Is é {maxSize} an méid is mó",
            "an t-úsáideoir {displayName}",
            "Chuig: {first} agus {second}",
            "Ag uaslódáil {current} as {total}…",
            "Níorbh fhéidir {count} mír a chomhroinnt.",
        ];
        for translation in safe {
            assert_eq!(findings(translation), 0, "{translation}");
        }
    }

    #[test]
    fn link_placeholders_take_any_word_before_them() {
        assert_eq!(
            findings("Trí chuntas a chruthú, glacann tú lenár {termsOfUseLink}."),
            0
        );
        assert_eq!(findings("do {settingsLink}"), 0);
        assert_eq!(findings("lenár {termsOfUse}"), 1);
    }

    #[test]
    fn air_takes_no_prefix() {
        for translation in [
            "le hAir", "na h-Air", "i nAir", "i n-Air", "an tAir", "an t-Air", "d'Air", "m'Air",
            "d’Air",
        ] {
            assert_eq!(findings(translation), 1, "{translation}");
        }
    }

    #[test]
    fn mutating_words_do_not_stand_before_air() {
        for translation in [
            "Cuirfear in iúl do Air",
            "Le Air",
            "i Air",
            "an Air",
            "leis an Air",
            "a Air",
            "san Air",
        ] {
            assert_eq!(findings(translation), 1, "{translation}");
        }
    }

    #[test]
    fn air_stands_bare_after_safe_words() {
        for translation in [
            "Sínigh isteach in Air ar dtús chun inneachar a chomhroinnt.",
            "Teastaíonn ainm taispeána ó Air",
            "an aip Air",
            "leis an aip Air",
            "Scrios an cuntas Air",
            "Nuashonraigh Air.",
            "Air",
            "“Air”",
        ] {
            assert_eq!(findings(translation), 0, "{translation}");
        }
    }

    #[test]
    fn other_languages_keep_their_own_rules() {
        assert_eq!(findings_in("app_de.arb", "le {displayName}"), 0);
        assert_eq!(findings_in("app_de.arb", "le hAir"), 0);
    }
}
