// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{collections::BTreeMap, fs};

use anyhow::{Context, Result};
use askama::Template;
use camino::{Utf8Path, Utf8PathBuf};
use clap::Args;
use serde::Deserialize;
use xshell::{Shell, cmd};

use crate::util::workspace_root;

const DEFAULT_OUTPUT: &str = "app/lib/features/emoji/emoji_data.dart";

/// Emojibase release the source files are downloaded from.
const EMOJIBASE_VERSION: &str = "17.0.0";

/// Where downloaded Emojibase files are cached, relative to the workspace
/// root. Ignored by git.
const EMOJIBASE_CACHE_DIR: &str = "xtask/emojibase";

/// Variation selector 16, requests the emoji presentation of a code point.
const VS16: &str = "FE0F";

/// Categories to omit from the generated output. "Component" only holds the
/// standalone skin-tone / hair modifiers, which aren't pickable emojis.
const EXCLUDED_CATEGORIES: &[&str] = &["Component"];

/// Category names in `group` id order. This is the canonical Unicode emoji
/// group ordering (see `emoji-test.txt`), which the source dataset's `group`
/// field indexes into.
const GROUP_NAMES: &[&str] = &[
    "Smileys & Emotion",
    "People & Body",
    "Component",
    "Animals & Nature",
    "Food & Drink",
    "Travel & Places",
    "Activities",
    "Objects",
    "Symbols",
    "Flags",
];

/// Skin-tone modifier code points, in `tone` id order (1-based in the source
/// data, so index with `tone - 1`).
const TONE_MODIFIERS: [&str; 5] = ["1F3FB", "1F3FC", "1F3FD", "1F3FE", "1F3FF"];

#[derive(Args, Debug)]
pub(crate) struct GenerateEmojiArgs {
    /// Path to the Emojibase `data.raw.json`. Defaults to a cached copy,
    /// downloaded on first use.
    #[arg(long)]
    emoji_data_path: Option<Utf8PathBuf>,
    /// Path to the Emojibase `shortcodes/emojibase.raw.json`, keyed by the same
    /// `hexcode` format as `emoji_data_path`. Defaults to a cached copy,
    /// downloaded on first use.
    #[arg(long)]
    shortcodes_path: Option<Utf8PathBuf>,
    /// Destination Dart file. Relative paths resolve against the workspace root.
    #[arg(long, default_value = DEFAULT_OUTPUT)]
    output: Utf8PathBuf,
}

/// A single entry from the source dataset. Only the fields we emit are kept;
/// the rest of the (large) schema is ignored by serde.
#[derive(Debug, Deserialize)]
struct SourceEmoji {
    /// Hyphen-separated hex code points, e.g. `0023-FE0F-20E3`.
    ///
    /// Emojibase leaves out the VS16 of a single code point, see
    /// [`Presentation`].
    hexcode: String,
    /// Default presentation of the code point(s).
    #[serde(rename = "type")]
    presentation: Presentation,
    /// Id into [`GROUP_NAMES`]. Absent for building-block entries (e.g. the
    /// regional-indicator letters flags are composed from), which aren't
    /// pickable emojis.
    #[serde(default)]
    group: Option<u32>,
    /// Canonical ordering across the whole dataset. Always present alongside
    /// `group`.
    #[serde(default)]
    order: Option<u32>,
    /// Extra search keywords.
    #[serde(default)]
    tags: Vec<String>,
    /// Skin-tone variants. Empty for emojis that don't support skin tones.
    #[serde(default)]
    skins: Vec<SourceVariation>,
}

#[derive(Debug, Deserialize)]
struct SourceVariation {
    /// Full code-point sequence of this variant, e.g. `1F385-1F3FB`.
    hexcode: String,
    /// Skin-tone modifier id(s): a single tone, or a pair for two-person
    /// emojis with mismatched tones.
    tone: Tone,
}

/// Default presentation of an emoji, Emojibase's `type`.
///
/// A code point that defaults to text, like U+2764 (heart), needs a VS16 to
/// render as an emoji. Without it, a font with a monochrome glyph for the code
/// point may draw it before the emoji font is consulted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "u8")]
enum Presentation {
    Text,
    Emoji,
}

impl From<u8> for Presentation {
    fn from(value: u8) -> Self {
        if value == 0 { Self::Text } else { Self::Emoji }
    }
}

/// Maps a `hexcode` to its canonical shortcode plus any aliases.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum Shortcodes {
    One(String),
    Many(Vec<String>),
}

impl Shortcodes {
    fn into_vec(self) -> Vec<String> {
        match self {
            Shortcodes::One(code) => vec![code],
            Shortcodes::Many(codes) => codes,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Tone {
    Single(u8),
    Multiple(Vec<u8>),
}

impl Tone {
    /// Hyphen-separated hex modifier code point(s), e.g. `1F3FB` or
    /// `1F3FB-1F3FC`, matching the format used as the skin-variation key in
    /// the generated Dart map.
    fn hex_key(&self) -> String {
        let modifier = |tone: u8| TONE_MODIFIERS[usize::from(tone - 1)];
        match self {
            Tone::Single(tone) => modifier(*tone).to_string(),
            Tone::Multiple(tones) => tones
                .iter()
                .map(|t| modifier(*t))
                .collect::<Vec<_>>()
                .join("-"),
        }
    }
}

/// What we emit per emoji.
struct OutEmoji {
    /// Dart escape sequence for the code points, e.g. `\u{0023}\u{FE0F}\u{20E3}`.
    escape: String,
    shortcode: String,
    search_tags: Vec<String>,
    order: u32,
    /// `(tone-modifier escape, variant glyph escape)` pairs, in source order.
    skin_variations: Vec<(String, String)>,
}

/// Render context for `templates/emoji_data.dart.jinja`.
#[derive(Template)]
#[template(path = "emoji_data.dart.jinja", escape = "none")]
struct EmojiDataTemplate {
    categories: Vec<TemplateCategory>,
    shortcodes: Vec<TemplateShortcode>,
}

struct TemplateCategory {
    /// Dart string literal for the category name, e.g. `'Smileys & Emotion'`.
    name: String,
    emojis: Vec<TemplateEmoji>,
}

struct TemplateEmoji {
    /// Dart escape sequence for the glyph (no surrounding quotes).
    escape: String,
    short_name: String,
    variations: Vec<TemplateVariation>,
}

struct TemplateVariation {
    /// Tone-modifier escape sequence (no surrounding quotes).
    tone: String,
    /// Variant glyph escape sequence (no surrounding quotes).
    glyph: String,
}

struct TemplateShortcode {
    /// Dart string literal for the short code, e.g. `'grinning'`.
    code: String,
    refs: Vec<TemplateRef>,
}

struct TemplateRef {
    category_id: usize,
    index: usize,
}

pub(crate) fn run(args: GenerateEmojiArgs) -> Result<()> {
    let shell = Shell::new()?;
    let cache_dir = workspace_root()
        .join(EMOJIBASE_CACHE_DIR)
        .join(EMOJIBASE_VERSION);

    let emoji_data_path = match args.emoji_data_path {
        Some(path) => path,
        None => cached_download(&shell, &cache_dir, "data.raw.json")?,
    };
    let shortcodes_path = match args.shortcodes_path {
        Some(path) => path,
        None => cached_download(&shell, &cache_dir, "shortcodes/emojibase.raw.json")?,
    };

    let raw = fs::read_to_string(&emoji_data_path)
        .with_context(|| format!("reading emoji source {emoji_data_path}"))?;
    let source: Vec<SourceEmoji> = serde_json::from_str(&raw).context("parsing emoji dataset")?;

    let raw = fs::read_to_string(&shortcodes_path)
        .with_context(|| format!("reading shortcodes {shortcodes_path}"))?;
    let shortcode_map: BTreeMap<String, Shortcodes> =
        serde_json::from_str(&raw).context("parsing shortcodes")?;

    // Group by category. BTreeMap keeps a stable iteration order while we
    // collect; categories are re-ordered below by their canonical order.
    let mut by_category: BTreeMap<String, Vec<OutEmoji>> = BTreeMap::new();
    for entry in source {
        // Entries without a group (e.g. the regional-indicator letters flags
        // are built from) aren't standalone pickable emojis.
        let Some(group) = entry.group else {
            continue;
        };
        let category = GROUP_NAMES
            .get(group as usize)
            .with_context(|| format!("unknown group id {group} for {}", entry.hexcode))?;
        if EXCLUDED_CATEGORIES.contains(category) {
            continue;
        }
        let order = entry
            .order
            .with_context(|| format!("emoji {} has a group but no order", entry.hexcode))?;
        let shortcodes = shortcode_map
            .get(&entry.hexcode)
            .with_context(|| format!("no shortcodes for {}", entry.hexcode))?
            .clone()
            .into_vec();
        let canonical_shortcode = normalize_shortcode(
            shortcodes
                .first()
                .with_context(|| format!("emoji {} has no shortcode", entry.hexcode))?,
        );

        let mut search_tags = shortcodes;
        for tag in &entry.tags {
            let tag = tag.to_lowercase();
            if !search_tags.iter().any(|s| s.eq_ignore_ascii_case(&tag)) {
                search_tags.push(tag);
            }
        }
        by_category
            .entry(category.to_string())
            .or_default()
            .push(OutEmoji {
                escape: to_dart_escape(&qualified_hexcode(&entry)),
                shortcode: canonical_shortcode,
                search_tags,
                order,
                skin_variations: entry
                    .skins
                    .iter()
                    .map(|skin| {
                        (
                            to_dart_escape(&skin.tone.hex_key()),
                            to_dart_escape(&skin.hexcode),
                        )
                    })
                    .collect(),
            });
    }

    // Sort emojis within each category, and order the categories themselves by
    // the smallest order they contain (the dataset's natural grouping).
    let mut categories: Vec<(String, Vec<OutEmoji>)> = by_category.into_iter().collect();
    for (_, emojis) in &mut categories {
        emojis.sort_by_key(|e| e.order);
    }
    categories.sort_by_key(|(_, emojis)| emojis.iter().map(|e| e.order).min().unwrap_or(u32::MAX));

    // Word -> every (category id, index) whose shortcode contains that word.
    // Shortcodes are split on '-' and '_' (e.g. "keycap_star", "medium-light")
    // so each constituent word is independently searchable, and a word can
    // resolve to several emojis.
    let mut shortcode_refs: BTreeMap<String, Vec<(usize, usize)>> = Default::default();
    let mut duplicate_refs = 0usize;
    for (category_id, (_, group)) in categories.iter().enumerate() {
        for (index, emoji) in group.iter().enumerate() {
            for name in &emoji.search_tags {
                for word in split_shortcode(name.clone()) {
                    let refs = shortcode_refs.entry(word.clone()).or_default();
                    if refs.contains(&(category_id, index)) {
                        duplicate_refs += 1;
                    } else {
                        refs.push((category_id, index));
                    }
                }
            }
        }
    }

    let template = EmojiDataTemplate {
        categories: categories
            .iter()
            .map(|(name, group)| TemplateCategory {
                name: dart_string(name),
                emojis: group
                    .iter()
                    .map(|emoji| TemplateEmoji {
                        escape: emoji.escape.clone(),
                        short_name: emoji.shortcode.clone(),
                        variations: emoji
                            .skin_variations
                            .iter()
                            .map(|(tone, glyph)| TemplateVariation {
                                tone: tone.clone(),
                                glyph: glyph.clone(),
                            })
                            .collect(),
                    })
                    .collect(),
            })
            .collect(),
        shortcodes: shortcode_refs
            .iter()
            .map(|(code, refs)| TemplateShortcode {
                code: dart_string(code),
                refs: refs
                    .iter()
                    .map(|(category_id, index)| TemplateRef {
                        category_id: *category_id,
                        index: *index,
                    })
                    .collect(),
            })
            .collect(),
    };
    let mut dart = template.render().context("rendering emoji template")?;
    // Askama strips the template's trailing newline; dartfmt wants one.
    if !dart.ends_with('\n') {
        dart.push('\n');
    }

    let output = if args.output.is_absolute() {
        args.output.clone()
    } else {
        workspace_root().join(&args.output)
    };
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {parent}"))?;
    }
    fs::write(&output, dart).with_context(|| format!("writing {output}"))?;

    let emoji_count: usize = categories.iter().map(|(_, g)| g.len()).sum();
    println!(
        "Wrote {emoji_count} emojis across {} categories, {} shortcodes \
         ({duplicate_refs} duplicate refs skipped) to {output}",
        categories.len(),
        shortcode_refs.len(),
    );

    cmd!(shell, "dart format {output}").run()?;

    Ok(())
}

/// Returns the cached copy of the Emojibase file at `path`, downloading it
/// first if it's missing.
///
/// `path` is relative to the `en` data folder of the Emojibase release.
fn cached_download(shell: &Shell, cache_dir: &Utf8Path, path: &str) -> Result<Utf8PathBuf> {
    let dest = cache_dir.join(path);
    if dest.exists() {
        return Ok(dest);
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {parent}"))?;
    }

    let url = format!(
        "https://raw.githubusercontent.com/milesj/emojibase/\
         emojibase-data%40{EMOJIBASE_VERSION}/packages/data/en/{path}"
    );
    // Download next to the destination and rename once complete, so an
    // interrupted download isn't picked up as the cached copy next time.
    let partial = Utf8PathBuf::from(format!("{dest}.part"));
    println!("Downloading {url}");
    cmd!(shell, "curl -fsSL --retry 3 -o {partial} {url}")
        .quiet()
        .run()
        .with_context(|| format!("downloading {url}"))?;
    fs::rename(&partial, &dest).with_context(|| format!("moving {partial} to {dest}"))?;
    Ok(dest)
}

/// The code points to emit for `entry`, with a VS16 appended to a code point
/// that defaults to text presentation.
///
/// Only text-default emojis get one: appending it to an emoji-default one like
/// U+1F44D (thumbs up) is valid, but keyboards don't, and reactions compare
/// glyphs as strings.
fn qualified_hexcode(entry: &SourceEmoji) -> String {
    let has_vs16 = entry.hexcode.split('-').any(|cp| cp == VS16);
    if entry.presentation == Presentation::Text && !has_vs16 {
        format!("{}-{VS16}", entry.hexcode)
    } else {
        entry.hexcode.clone()
    }
}

/// Convert dashes into underscores, but avoid replacing shortcodes like :+1: or :-1:
fn normalize_shortcode(code: &str) -> String {
    if code.is_empty() {
        return code.to_owned();
    }
    let (first, rest) = code.split_at(1);
    first.to_string() + &rest.replace("-", "_")
}

/// Splits a shortcode into its constituent lowercase words on '-' and '_',
/// e.g. `"keycap_star"` -> `["keycap", "star"]`, so each word is
/// independently searchable.
fn split_shortcode(name: String) -> Vec<String> {
    name.split(['-', '_'])
        .filter(|word| !word.is_empty())
        .map(|word| word.to_lowercase())
        .collect()
}

/// Converts `0023-FE0F-20E3` into `\u{0023}\u{FE0F}\u{20E3}`.
fn to_dart_escape(unified: &str) -> String {
    unified
        .split('-')
        .map(|cp| format!("\\u{{{cp}}}"))
        .collect()
}

/// Escapes a short name for use inside a single-quoted Dart string literal.
fn dart_string(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('$', "\\$");
    format!("'{escaped}'")
}
