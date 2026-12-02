// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Armenian punctuation.
//!
//! Armenian ends a sentence with the verjaket '։' where English writes '.', '?'
//! or '!', and marks a question or an exclamation on a word inside the
//! sentence instead. The but '՝' stands where English writes a colon.

use std::collections::BTreeSet;

use super::{KeyContext, Report};

pub(super) const FILE: &str = "app_hy.arb";

/// Each English end mark with the Armenian mark that replaces it. An ellipsis
/// stays as the template writes it, so it comes before the period.
const END_MARKS: &[(&str, &str)] = &[
    ("...", "..."),
    (".", "։"),
    ("?", "։"),
    ("!", "։"),
    (":", "՝"),
];

/// Every mark a translation may end with, Armenian or left over from English.
const FOUND_MARKS: &[&str] = &["...", "։", "՝", ".", "?", "!", ":"];

pub(super) fn check_end_mark(context: &KeyContext<'_>, report: &mut Report) {
    if context.file != FILE {
        return;
    }
    let source = context.source.trim_end();
    let translation = context.translation.trim_end();
    // A trailing placeholder carries its own punctuation, so skip those.
    if source.ends_with('}') || translation.ends_with('}') {
        return;
    }
    let expected = END_MARKS
        .iter()
        .find(|(english, _)| source.ends_with(english));
    let found = FOUND_MARKS
        .iter()
        .find(|mark| translation.ends_with(**mark));
    if expected.map(|(_, armenian)| armenian) == found {
        return;
    }
    let detail = match (expected, found) {
        (Some((english, armenian)), None) => format!(
            "source ends with '{english}', which Armenian writes as '{armenian}', but the \
             translation ends without punctuation"
        ),
        (Some((english, armenian)), Some(found)) => format!(
            "ends with '{found}' but Armenian writes '{armenian}' where the source ends with \
             '{english}'"
        ),
        (None, Some(found)) => {
            format!("ends with '{found}' but the source ends without punctuation")
        }
        (None, None) => return,
    };
    report.push(context.file, context.key, detail);
}

/// Flags the ASCII end marks inside `text`, the literal text of the message.
/// Plural arms end inside the message too.
pub(super) fn check_ascii_marks(context: &KeyContext<'_>, text: &str, report: &mut Report) {
    if context.file != FILE {
        return;
    }
    let chars: Vec<char> = text.trim_end().chars().collect();
    // `check_end_mark` owns the last mark of a message that ends in text.
    let checked = if context.translation.trim_end().ends_with('}') {
        chars.len()
    } else {
        chars.len().saturating_sub(1)
    };
    let marks: BTreeSet<char> = (0..checked)
        .filter(|&index| ends_sentence(&chars, index))
        .map(|index| chars[index])
        .collect();
    for mark in marks {
        report.push(context.file, context.key, ascii_mark_problem(mark));
    }
}

/// Whether the ASCII mark at `index` ends a sentence. A question or an
/// exclamation mark always does. A period or a colon does before a space or
/// at the end, unless it belongs to an ellipsis.
fn ends_sentence(chars: &[char], index: usize) -> bool {
    match chars[index] {
        '?' | '!' => true,
        '.' | ':' => {
            let next = chars.get(index + 1);
            let previous = index.checked_sub(1).and_then(|before| chars.get(before));
            let in_ellipsis = next == Some(&'.') || previous == Some(&'.');
            !in_ellipsis && next.is_none_or(|ch| ch.is_whitespace())
        }
        _ => false,
    }
}

fn ascii_mark_problem(mark: char) -> String {
    match mark {
        '?' => "contains '?'. Armenian ends the question with '։' and puts '՞' on the \
                word asked about"
            .to_owned(),
        '!' => "contains '!'. Armenian ends the sentence with '։' and puts '՛' or '՜' \
                on the stressed word"
            .to_owned(),
        ':' => "ends a label with ':'. Armenian writes '՝'".to_owned(),
        _ => format!("ends a sentence with '{mark}'. Armenian writes '։'"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate_l10n::icu;

    fn end_mark_findings(source: &str, translation: &str) -> usize {
        let context = KeyContext {
            file: FILE,
            key: "key",
            source,
            translation,
        };
        let mut report = Report::default();
        check_end_mark(&context, &mut report);
        report.findings.len()
    }

    fn ascii_findings(translation: &str) -> usize {
        let context = KeyContext {
            file: FILE,
            key: "key",
            source: "",
            translation,
        };
        let text = icu::parse(translation).expect("should parse").text;
        let mut report = Report::default();
        check_ascii_marks(&context, &text, &mut report);
        report.findings.len()
    }

    #[test]
    fn english_end_marks_map_to_armenian_ones() {
        assert_eq!(
            end_mark_findings("Message deleted.", "Հաղորդագրությունը ջնջվեց։"),
            0
        );
        assert_eq!(end_mark_findings("Delete chat?", "Ջնջե՞լ զրույցը։"), 0);
        assert_eq!(end_mark_findings("Ready!", "Պատրա՛ստ է։"), 0);
        assert_eq!(end_mark_findings("Check the URL:", "Ստուգեք URL-ը՝"), 0);
        assert_eq!(end_mark_findings("Connecting...", "Միանում է..."), 0);
        assert_eq!(end_mark_findings("Sending…", "Ուղարկվում է…"), 0);
        assert_eq!(end_mark_findings("Delete", "Ջնջել"), 0);
    }

    #[test]
    fn english_end_marks_in_armenian_are_mistakes() {
        assert_eq!(
            end_mark_findings("Message deleted.", "Հաղորդագրությունը ջնջվեց."),
            1
        );
        assert_eq!(end_mark_findings("Delete chat?", "Ջնջե՞լ զրույցը?"), 1);
        assert_eq!(end_mark_findings("Delete chat?", "Ջնջե՞լ զրույցը:"), 1);
        assert_eq!(end_mark_findings("Check the URL:", "Ստուգեք URL-ը։"), 1);
        assert_eq!(end_mark_findings("Connecting...", "Միանում է։"), 1);
        assert_eq!(
            end_mark_findings("Message deleted.", "Հաղորդագրությունը ջնջվեց"),
            1
        );
        assert_eq!(end_mark_findings("Delete", "Ջնջել։"), 1);
    }

    #[test]
    fn a_trailing_placeholder_on_either_side_skips_the_end_mark() {
        assert_eq!(
            end_mark_findings("Delete {name}", "Ջնջել {name} օգտատիրոջը։"),
            0
        );
        assert_eq!(
            end_mark_findings("Blocked {name}.", "Արգելափակված է՝ {name}"),
            0
        );
    }

    #[test]
    fn findings_name_the_armenian_replacement() {
        assert!(ascii_mark_problem('?').contains('՞'));
        assert!(ascii_mark_problem('!').contains('՛'));
        assert!(ascii_mark_problem(':').contains('՝'));
        assert!(ascii_mark_problem('.').contains('։'));
    }

    #[test]
    fn ascii_marks_inside_a_message_are_mistakes() {
        assert_eq!(ascii_findings("Իսկապե՞ս ուզում եք ջնջել։ Այդ դեպքում"), 0);
        assert_eq!(ascii_findings("Ում՝ {first}"), 0);
        assert_eq!(ascii_findings("Բացեք https://air.ms/download հասցեն"), 0);
        assert_eq!(ascii_findings("Միանում է... խնդրում"), 0);
        assert_eq!(ascii_findings("Իսկապե՞ս ուզում եք ջնջել? Այդ դեպքում"), 1);
        assert_eq!(ascii_findings("Ջնջվեց. {viewDevicesAction}"), 1);
        assert_eq!(ascii_findings("Կոդ: {code}"), 1);
    }

    #[test]
    fn the_last_mark_of_a_message_is_left_to_the_end_mark_check() {
        assert_eq!(ascii_findings("Պատրաստ է!"), 0);
        assert_eq!(ascii_findings("Ջնջվեց. Պատրաստ է!"), 1);
    }

    #[test]
    fn plural_arms_end_with_armenian_marks() {
        let good = "{count, plural, =0 {Կապված սարքեր չկան։} other {Կապված սարքեր՝ {count}։}}";
        assert_eq!(ascii_findings(good), 0);
        let bad = "{count, plural, =0 {Կապված սարքեր չկան։} other {Կապված սարքեր՝ {count}.}}";
        assert_eq!(ascii_findings(bad), 1);
        let first_arm = "{count, plural, =0 {Կապված սարքեր չկան.} other {{count} սարք}}";
        assert_eq!(ascii_findings(first_arm), 1);
    }
}
