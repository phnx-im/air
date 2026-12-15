// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{collections::VecDeque, iter::Peekable, ops::Range, ptr, sync::LazyLock};

use aircommon::identifiers::UserId;
use aircoreclient::MARKDOWN_OPTIONS;
use flutter_rust_bridge::frb;
use linkify::{LinkFinder, LinkKind};
use pulldown_cmark::{CowStr, Event, LinkType, Parser, Tag, TagEnd};

use super::types::UiUserId;

const MAX_DEPTH: usize = 50;

const IMAGE_PREVIEW: &str = "🖼️";

static LINK_FINDER: LazyLock<LinkFinder> = LazyLock::new(|| {
    let mut finder = LinkFinder::new();
    finder.kinds(&[LinkKind::Url]);
    finder
});

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum Error {
    #[error("expected more events")]
    ExpectedMoreEvents,
    #[error("expected specific tag")]
    ExpectedSpecificTag,
    #[error("table content not in table")]
    TableContentNotInTable,
    #[error("list item not in list")]
    ListItemNotInList,
    #[error("metadata blocks not supported")]
    MetadataBlocksNotSupported,
    #[error("footnotes not supported")]
    FootnotesNotSupported,
    #[error("definition lists not supported")]
    DefinitionListsNotSupported,
    #[error("block element inline")]
    BlockElementInline,
    #[error("HTML not in block")]
    HtmlNotInBlock,
    #[error("math not supported")]
    MathNotSupported,
    #[error("depth limit reached")]
    DepthLimitReached,
    #[error("invalid UTF-8")]
    InvalidUtf8,
}

type ParseResult<T> = std::result::Result<T, Error>;

/// Returns the mimi user URI for the given user id.
#[frb(sync)]
pub fn user_mention_uri(user_id: UiUserId) -> String {
    UserId::from(user_id).uri()
}

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
#[frb(dart_metadata = ("freezed"))]
pub struct MessageContent {
    pub elements: Vec<RangedBlockElement>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
#[frb(dart_metadata = ("freezed"))]
pub struct RangedInlineElement {
    pub start: u32,
    pub end: u32,
    pub element: InlineElement,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
#[frb(dart_metadata = ("freezed"))]
pub struct RangedBlockElement {
    pub start: u32,
    pub end: u32,
    pub element: BlockElement,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
#[frb(dart_metadata = ("freezed"))]
pub struct RangedCodeBlock {
    pub start: u32,
    pub end: u32,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq)]
#[frb(dart_metadata = ("freezed"))]
pub struct RangedEvent<'a> {
    pub start: u32,
    pub end: u32,
    pub event: Event<'a>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
#[frb(dart_metadata = ("freezed"))]
pub enum BlockElement {
    Paragraph(Vec<RangedInlineElement>),
    Heading(Vec<RangedInlineElement>),
    Quote(Vec<RangedBlockElement>),
    UnorderedList(Vec<Vec<RangedBlockElement>>), // Each item has multiple block elements
    OrderedList(u64, Vec<Vec<RangedBlockElement>>), // Each item has multiple block elements
    Table {
        head: Vec<Vec<RangedBlockElement>>,
        rows: Vec<Vec<Vec<RangedBlockElement>>>,
    },
    HorizontalRule,

    /// If code blocks are indented, each line is a separate String
    CodeBlock(Vec<RangedCodeBlock>),

    Error(String),
}

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
#[frb(dart_metadata = ("freezed"))]
pub enum InlineElement {
    Text(String),
    Code(String),
    Link {
        dest_url: String,
        children: Vec<RangedInlineElement>,
    },
    Bold(Vec<RangedInlineElement>),
    Italic(Vec<RangedInlineElement>),
    Strikethrough(Vec<RangedInlineElement>),
    Spoiler(Vec<RangedInlineElement>),
    Image(String),
    TaskListMarker(bool),
    UserMention {
        user_id: UiUserId,
        hint: String,
    },
    //RoomMention(String),
    //Video,
    //Audio,
    //Voice,
    //Meeting,
    //File,
}

impl MessageContent {
    pub fn error(message: String) -> Self {
        Self {
            elements: vec![RangedBlockElement {
                start: 0,
                end: u32::try_from(message.chars().count()).unwrap_or(u32::MAX),
                element: BlockElement::Error(message),
            }],
        }
    }

    #[frb(sync)]
    pub fn parse_markdown_raw(string: Vec<u8>) -> ParseResult<Self> {
        Self::try_parse_markdown(&String::from_utf8(string).map_err(|_| Error::InvalidUtf8)?)
    }

    pub fn parse_markdown(string: &str) -> Self {
        Self::try_parse_markdown(string)
            .unwrap_or_else(|e| Self::error(format!("Invalid message: {e}")))
    }

    fn try_parse_markdown(string: &str) -> ParseResult<Self> {
        let parsed = Parser::new_ext(string, MARKDOWN_OPTIONS).into_offset_iter();
        let mut result = Vec::new();
        let iter = parsed.map(|(event, range)| RangedEvent {
            start: u32::try_from(range.start).unwrap_or(u32::MAX),
            end: u32::try_from(range.end).unwrap_or(u32::MAX),
            event,
        });
        let mut iter = Autolinks::new(string, iter).peekable();

        while iter.peek().is_some() {
            result.push(parse_block_element(&mut iter, string, 1)?);
        }

        Ok(Self { elements: result })
    }

    /// Flattened markdown text with a fallback to the raw markdown if the text
    /// is empty.
    ///
    /// Mentions stay parts of their own.
    pub(crate) fn preview(&self, markdown: &str) -> Option<Vec<PreviewPart>> {
        let mut preview = Preview::default();
        preview.push_blocks(&self.elements, "\n");
        preview.trim();
        if !preview.parts.is_empty() {
            return Some(preview.parts);
        }
        let markdown = markdown.trim();
        (!markdown.is_empty()).then(|| vec![PreviewPart::Text(markdown.to_owned())])
    }

    /// [`Self::preview`] as text, with each mention as the sender's hint.
    pub(crate) fn preview_text(&self, markdown: &str) -> Option<String> {
        let parts = self.preview(markdown)?;
        Some(join_preview(&parts, |_, hint| hint.to_owned()))
    }
}

/// A run of a message preview.
///
/// A mention stays apart from the text around it. The UI names a mention of a
/// chat member by its local display name, like the message bubble does.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
#[frb(dart_metadata = ("freezed"))]
pub enum PreviewPart {
    Text(String),
    Mention { user_id: UiUserId, hint: String },
}

/// Joins preview parts into text, writing each mention with `mention`.
pub(crate) fn join_preview(
    parts: &[PreviewPart],
    mut mention: impl FnMut(&UiUserId, &str) -> String,
) -> String {
    let mut text = String::new();
    for part in parts {
        match part {
            PreviewPart::Text(value) => text.push_str(value),
            PreviewPart::Mention { user_id, hint } => text.push_str(&mention(user_id, hint)),
        }
    }
    text
}

/// Preview parts under construction, with adjacent text merged.
#[derive(Default)]
#[frb(ignore)]
struct Preview {
    parts: Vec<PreviewPart>,
}

impl Preview {
    fn push_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        match self.parts.last_mut() {
            Some(PreviewPart::Text(last)) => last.push_str(text),
            Some(PreviewPart::Mention { .. }) | None => {
                self.parts.push(PreviewPart::Text(text.to_owned()));
            }
        }
    }

    fn push_part(&mut self, part: PreviewPart) {
        match (self.parts.last_mut(), part) {
            (Some(PreviewPart::Text(last)), PreviewPart::Text(text)) => last.push_str(&text),
            (_, part) => self.parts.push(part),
        }
    }

    /// Appends the text of block elements as lines joined by `separator`.
    fn push_blocks(&mut self, blocks: &[RangedBlockElement], separator: &str) {
        for block in blocks {
            match &block.element {
                BlockElement::Paragraph(inlines) | BlockElement::Heading(inlines) => {
                    if !inlines_are_blank(inlines) {
                        self.push_separator(separator);
                        self.push_inlines(inlines);
                    }
                }
                BlockElement::Quote(blocks) => self.push_blocks(blocks, separator),
                BlockElement::UnorderedList(items) | BlockElement::OrderedList(_, items) => {
                    for item in items {
                        self.push_blocks(item, separator);
                    }
                }
                BlockElement::Table { head, rows } => {
                    self.push_line(Preview::table_row(head), separator);
                    for row in rows {
                        self.push_line(Preview::table_row(row), separator);
                    }
                }
                BlockElement::HorizontalRule => (),
                BlockElement::CodeBlock(code_lines) => {
                    for code_line in code_lines {
                        self.push_text_line(&code_line.value, separator);
                    }
                }
                BlockElement::Error(message) => self.push_text_line(message, separator),
            }
        }
    }

    fn push_inlines(&mut self, inlines: &[RangedInlineElement]) {
        for inline in inlines {
            match &inline.element {
                InlineElement::Text(value) | InlineElement::Code(value) => self.push_text(value),
                InlineElement::Link {
                    dest_url: _,
                    children,
                }
                | InlineElement::Bold(children)
                | InlineElement::Italic(children)
                | InlineElement::Strikethrough(children)
                | InlineElement::Spoiler(children) => self.push_inlines(children),
                InlineElement::Image(_) => self.push_text(IMAGE_PREVIEW),
                InlineElement::UserMention { user_id, hint } => {
                    self.parts.push(PreviewPart::Mention {
                        user_id: user_id.clone(),
                        hint: hint.clone(),
                    });
                }
                InlineElement::TaskListMarker(_) => (),
            }
        }
    }

    /// Appends `line` after `separator`, unless the line is blank.
    fn push_line(&mut self, line: Preview, separator: &str) {
        if line.is_blank() {
            return;
        }
        self.push_separator(separator);
        for part in line.parts {
            self.push_part(part);
        }
    }

    /// Appends `line` after `separator`, unless the line is blank.
    fn push_text_line(&mut self, line: &str, separator: &str) {
        if line.trim().is_empty() {
            return;
        }
        self.push_separator(separator);
        self.push_text(line);
    }

    /// Appends `separator`, unless this is the first line.
    fn push_separator(&mut self, separator: &str) {
        if !self.parts.is_empty() {
            self.push_text(separator);
        }
    }

    fn table_row(cells: &[Vec<RangedBlockElement>]) -> Self {
        let mut row = Self::default();
        for cell in cells {
            row.push_blocks(cell, " ");
        }
        row
    }

    /// A mention is never blank, even with an empty hint, since the UI may
    /// name it.
    fn is_blank(&self) -> bool {
        self.parts.iter().all(|part| match part {
            PreviewPart::Text(text) => text.trim().is_empty(),
            PreviewPart::Mention { .. } => false,
        })
    }

    /// Trims whitespace at both ends.
    fn trim(&mut self) {
        if let Some(PreviewPart::Text(first)) = self.parts.first_mut() {
            let leading = first.len() - first.trim_start().len();
            first.drain(..leading);
        }
        if let Some(PreviewPart::Text(last)) = self.parts.last_mut() {
            last.truncate(last.trim_end().len());
        }
        self.parts.retain(|part| match part {
            PreviewPart::Text(text) => !text.is_empty(),
            PreviewPart::Mention { .. } => true,
        });
    }

    /// The text of the preview, with each mention as the sender's hint.
    fn into_hint_text(self) -> String {
        join_preview(&self.parts, |_, hint| hint.to_owned())
    }
}

/// Whether inline elements would make a blank line, as [`Preview::is_blank`]
/// decides it.
fn inlines_are_blank(inlines: &[RangedInlineElement]) -> bool {
    inlines.iter().all(|inline| match &inline.element {
        InlineElement::Text(value) | InlineElement::Code(value) => value.trim().is_empty(),
        InlineElement::Link {
            dest_url: _,
            children,
        }
        | InlineElement::Bold(children)
        | InlineElement::Italic(children)
        | InlineElement::Strikethrough(children)
        | InlineElement::Spoiler(children) => inlines_are_blank(children),
        InlineElement::Image(_) | InlineElement::UserMention { .. } => false,
        InlineElement::TaskListMarker(_) => true,
    })
}

/// Flattened text of inline elements, with each mention as the sender's hint.
fn inline_text(inlines: &[RangedInlineElement]) -> String {
    let mut preview = Preview::default();
    preview.push_inlines(inlines);
    preview.into_hint_text()
}

fn parse_block_element<'a, I>(
    iter: &mut Peekable<I>,
    source: &str,
    depth: usize,
) -> ParseResult<RangedBlockElement>
where
    I: Iterator<Item = RangedEvent<'a>>,
{
    if depth > MAX_DEPTH {
        return Err(Error::DepthLimitReached);
    }

    let peek = iter.peek().ok_or(Error::ExpectedMoreEvents)?;
    let block = match &peek.event {
        Event::Start(Tag::Paragraph) => {
            let start = iter.next().ok_or(Error::ExpectedMoreEvents)?;
            let value = BlockElement::Paragraph(parse_inline_elements(iter, depth + 1)?);
            let end = iter.next().ok_or(Error::ExpectedMoreEvents)?;

            if end.event != Event::End(TagEnd::Paragraph) {
                return Err(Error::ExpectedSpecificTag);
            }

            RangedBlockElement {
                start: start.start,
                end: end.end,
                element: value,
            }
        }
        Event::Start(Tag::Heading { level, .. }) => {
            let level = *level;
            let start = iter.next().ok_or(Error::ExpectedMoreEvents)?;
            let inline = parse_inline_elements(iter, depth + 1)?;
            let end = iter.next().ok_or(Error::ExpectedMoreEvents)?;

            if end.event != Event::End(TagEnd::Heading(level)) {
                return Err(Error::ExpectedSpecificTag);
            }

            // pulldown-cmark follows CommonMark, where a paragraph followed
            // by a line of `-` or `=` is a Setext heading. In a chat
            // composer that is surprising: typing `-` to start a list
            // silently promotes the line above to a heading. So we only keep
            // ATX headings (`# ...`) and render Setext headings as plain
            // paragraphs.
            let is_atx = source
                .get(start.start as usize..start.end as usize)
                .is_some_and(|s| s.trim_start().starts_with('#'));
            let element = if is_atx {
                BlockElement::Heading(inline)
            } else {
                BlockElement::Paragraph(inline)
            };

            RangedBlockElement {
                start: start.start,
                end: end.end,
                element,
            }
        }
        Event::Start(Tag::List(number)) => {
            let number = *number;
            let start = iter.next().ok_or(Error::ExpectedMoreEvents)?;
            let value = match number {
                Some(s) => BlockElement::OrderedList(s, parse_list_items(iter, source, depth + 1)?),
                None => BlockElement::UnorderedList(parse_list_items(iter, source, depth + 1)?),
            };
            let end = iter.next().ok_or(Error::ExpectedMoreEvents)?;

            if end.event != Event::End(TagEnd::List(number.is_some())) {
                return Err(Error::ExpectedSpecificTag);
            }

            RangedBlockElement {
                start: start.start,
                end: end.end,
                element: value,
            }
        }
        Event::Start(Tag::Table(_alignments)) => {
            let start = iter.next().ok_or(Error::ExpectedMoreEvents)?;
            let value = parse_table_content(iter, source, depth + 1)?;
            let end = iter.next().ok_or(Error::ExpectedMoreEvents)?;

            if end.event != Event::End(TagEnd::Table) {
                return Err(Error::ExpectedSpecificTag);
            }

            RangedBlockElement {
                start: start.start,
                end: end.end,
                element: value,
            }
        }
        Event::Start(Tag::BlockQuote(_)) => {
            let start = iter.next().ok_or(Error::ExpectedMoreEvents)?;
            let mut quote_blocks = Vec::new();
            let end;
            loop {
                let peek = iter.peek().ok_or(Error::ExpectedMoreEvents)?;
                if matches!(peek.event, Event::End(TagEnd::BlockQuote(..))) {
                    end = iter.next().ok_or(Error::ExpectedMoreEvents)?;
                    break;
                }
                quote_blocks.push(parse_block_element(iter, source, depth + 1)?);
            }

            RangedBlockElement {
                start: start.start,
                end: end.end,
                element: BlockElement::Quote(quote_blocks),
            }
        }
        Event::Start(Tag::CodeBlock(_code_block_kind)) => {
            let start = iter.next().ok_or(Error::ExpectedMoreEvents)?;
            let mut value = Vec::new();

            while let Some(RangedEvent {
                start,
                end,
                event: Event::Text(text),
            }) = iter.next_if(|event| matches!(event.event, Event::Text(_)))
            {
                // Drop the trailing newline, otherwise code blocks end with an empty line
                let mut value_line = text.into_string();
                if value_line.ends_with('\n') {
                    value_line.pop();
                }
                value.push(RangedCodeBlock {
                    start,
                    end,
                    value: value_line,
                });
            }

            // A code block cannot contain any other data
            let end = iter.next().ok_or(Error::ExpectedMoreEvents)?;

            if end.event != Event::End(TagEnd::CodeBlock) {
                return Err(Error::ExpectedSpecificTag);
            }

            RangedBlockElement {
                start: start.start,
                end: end.end,
                element: BlockElement::CodeBlock(value),
            }
        }
        Event::Rule => {
            let item = iter.next().ok_or(Error::ExpectedMoreEvents)?;
            let value = BlockElement::HorizontalRule;

            RangedBlockElement {
                start: item.start,
                end: item.end,
                element: value,
            }
        }

        // Create implicit paragraph for inline elements
        Event::Start(Tag::Emphasis)
        | Event::Start(Tag::Strong)
        | Event::Start(Tag::Strikethrough)
        | Event::Start(Tag::Link { .. })
        | Event::Start(Tag::Image { .. })
        | Event::Text(_)
        | Event::InlineHtml(_)
        | Event::Code(_)
        | Event::TaskListMarker(_)
        | Event::SoftBreak
        | Event::HardBreak => {
            let inner = parse_inline_elements(iter, depth + 1)?;
            RangedBlockElement {
                start: inner[0].start,
                end: inner[inner.len() - 1].end,
                element: BlockElement::Paragraph(inner),
            }
        }

        // The rest are invalid events
        Event::InlineMath(_) | Event::DisplayMath(_) => {
            return Err(Error::MathNotSupported);
        }

        Event::Start(Tag::HtmlBlock) => {
            let start = iter.next().ok_or(Error::ExpectedMoreEvents)?;
            let value = parse_inline_elements(iter, depth + 1)?;

            let end = iter.next().ok_or(Error::ExpectedMoreEvents)?;

            if end.event != Event::End(TagEnd::HtmlBlock) {
                return Err(Error::ExpectedSpecificTag);
            }

            RangedBlockElement {
                start: start.start,
                end: end.end,
                element: BlockElement::Paragraph(value),
            }
        }

        Event::Html(_) => {
            return Err(Error::HtmlNotInBlock);
        }

        Event::Start(Tag::Item) => return Err(Error::ListItemNotInList),

        Event::Start(Tag::FootnoteDefinition(_)) | Event::FootnoteReference(_) => {
            return Err(Error::FootnotesNotSupported);
        }

        Event::Start(Tag::Superscript | Tag::Subscript) => return Err(Error::MathNotSupported),

        Event::Start(Tag::DefinitionList)
        | Event::Start(Tag::DefinitionListTitle)
        | Event::Start(Tag::DefinitionListDefinition) => {
            return Err(Error::DefinitionListsNotSupported);
        }

        Event::Start(Tag::TableHead)
        | Event::Start(Tag::TableRow)
        | Event::Start(Tag::TableCell) => return Err(Error::TableContentNotInTable),

        Event::Start(Tag::MetadataBlock(_)) => {
            return Err(Error::MetadataBlocksNotSupported);
        }

        Event::End(_) => return Err(Error::ExpectedSpecificTag),
    };

    Ok(block)
}

fn parse_inline_elements<'a, I>(
    iter: &mut Peekable<I>,
    depth: usize,
) -> ParseResult<Vec<RangedInlineElement>>
where
    I: Iterator<Item = RangedEvent<'a>>,
{
    if depth > MAX_DEPTH {
        return Err(Error::DepthLimitReached);
    }

    let mut result = Vec::new();
    loop {
        let peek = iter.peek().ok_or(Error::ExpectedMoreEvents)?;
        match &peek.event {
            Event::Start(Tag::Emphasis) => {
                let start = iter.next().ok_or(Error::ExpectedMoreEvents)?;
                let value = InlineElement::Italic(parse_inline_elements(iter, depth + 1)?);
                let end = iter.next().ok_or(Error::ExpectedMoreEvents)?;

                if end.event != Event::End(TagEnd::Emphasis) {
                    return Err(Error::ExpectedSpecificTag);
                }

                result.push(RangedInlineElement {
                    start: start.start,
                    end: end.end,
                    element: value,
                });
            }

            Event::Start(Tag::Strong) => {
                let start = iter.next().ok_or(Error::ExpectedMoreEvents)?;
                let value = InlineElement::Bold(parse_inline_elements(iter, depth + 1)?);
                let end = iter.next().ok_or(Error::ExpectedMoreEvents)?;

                if end.event != Event::End(TagEnd::Strong) {
                    return Err(Error::ExpectedSpecificTag);
                }

                result.push(RangedInlineElement {
                    start: start.start,
                    end: end.end,
                    element: value,
                });
            }
            Event::Start(Tag::Strikethrough) => {
                let start = iter.next().ok_or(Error::ExpectedMoreEvents)?;
                let value = InlineElement::Strikethrough(parse_inline_elements(iter, depth + 1)?);
                let end = iter.next().ok_or(Error::ExpectedMoreEvents)?;

                if end.event != Event::End(TagEnd::Strikethrough) {
                    return Err(Error::ExpectedSpecificTag);
                }

                result.push(RangedInlineElement {
                    start: start.start,
                    end: end.end,
                    element: value,
                });
            }

            Event::Start(Tag::Link { .. }) => {
                let RangedEvent {
                    start,
                    event: Event::Start(Tag::Link { dest_url, .. }),
                    ..
                } = iter.next().ok_or(Error::ExpectedMoreEvents)?
                else {
                    return Err(Error::ExpectedSpecificTag);
                };
                let children = parse_inline_elements(iter, depth + 1)?;
                let value = match UserId::parse_uri(&dest_url) {
                    Some(user_id) => InlineElement::UserMention {
                        user_id: user_id.into(),
                        hint: inline_text(&children),
                    },
                    None => InlineElement::Link {
                        dest_url: dest_url.into_string(),
                        children,
                    },
                };

                let RangedEvent {
                    end,
                    event: Event::End(TagEnd::Link),
                    ..
                } = iter.next().ok_or(Error::ExpectedMoreEvents)?
                else {
                    return Err(Error::ExpectedSpecificTag);
                };

                result.push(RangedInlineElement {
                    start,
                    end,
                    element: value,
                });
            }

            Event::Start(Tag::Image { .. }) => {
                let RangedEvent {
                    start,
                    event: Event::Start(Tag::Image { dest_url, .. }),
                    ..
                } = iter.next().ok_or(Error::ExpectedMoreEvents)?
                else {
                    return Err(Error::ExpectedSpecificTag);
                };

                let value = InlineElement::Image(dest_url.into_string());
                let _description = parse_inline_elements(iter, depth + 1)?;

                let RangedEvent {
                    end,
                    event: Event::End(TagEnd::Image),
                    ..
                } = iter.next().ok_or(Error::ExpectedMoreEvents)?
                else {
                    return Err(Error::ExpectedSpecificTag);
                };

                result.push(RangedInlineElement {
                    start,
                    end,
                    element: value,
                });
            }

            // Single events
            Event::Text(_)
            | Event::Code(_)
            | Event::InlineHtml(_)
            | Event::SoftBreak
            | Event::HardBreak
            | Event::TaskListMarker(_) => {
                let RangedEvent { start, end, event } =
                    iter.next().ok_or(Error::ExpectedMoreEvents)?;
                let element = match event {
                    // Inline HTML is shown as text
                    Event::Text(text) | Event::InlineHtml(text) => {
                        InlineElement::Text(text.into_string())
                    }
                    Event::Code(code) => InlineElement::Code(code.into_string()),
                    Event::SoftBreak | Event::HardBreak => InlineElement::Text("\n".to_owned()),
                    Event::TaskListMarker(checked) => InlineElement::TaskListMarker(checked),
                    _ => return Err(Error::ExpectedSpecificTag),
                };
                result.push(RangedInlineElement {
                    start,
                    end,
                    element,
                });
            }

            // This is the end of the container
            Event::End(_) => return Ok(result),

            // If a block element starts, this inline element has ended
            Event::Start(Tag::Paragraph)
            | Event::Start(Tag::Heading { .. })
            | Event::Start(Tag::BlockQuote(_))
            | Event::Start(Tag::CodeBlock(_))
            | Event::Start(Tag::List(_))
            | Event::Start(Tag::Table(_))
            | Event::Start(Tag::HtmlBlock)
            | Event::Rule
            | Event::Html(_) => return Ok(result),

            // The rest are invalid events
            Event::Start(Tag::TableHead)
            | Event::Start(Tag::TableRow)
            | Event::Start(Tag::TableCell) => return Err(Error::TableContentNotInTable),

            Event::Start(Tag::MetadataBlock(_)) => {
                return Err(Error::MetadataBlocksNotSupported);
            }

            Event::Start(Tag::Item) => return Err(Error::ListItemNotInList),

            Event::Start(Tag::FootnoteDefinition(_)) | Event::FootnoteReference(_) => {
                return Err(Error::FootnotesNotSupported);
            }

            Event::Start(Tag::Superscript | Tag::Subscript) => return Err(Error::MathNotSupported),

            Event::Start(Tag::DefinitionList)
            | Event::Start(Tag::DefinitionListTitle)
            | Event::Start(Tag::DefinitionListDefinition) => {
                return Err(Error::DefinitionListsNotSupported);
            }

            Event::InlineMath(_) | Event::DisplayMath(_) => {
                return Err(Error::MathNotSupported);
            }
        }
    }
}

fn parse_list_items<'a, I>(
    iter: &mut Peekable<I>,
    source: &str,
    depth: usize,
) -> ParseResult<Vec<Vec<RangedBlockElement>>>
where
    I: Iterator<Item = RangedEvent<'a>>,
{
    if depth > MAX_DEPTH {
        return Err(Error::DepthLimitReached);
    }

    let mut items = Vec::new();

    loop {
        let peek = iter.peek().ok_or(Error::ExpectedMoreEvents)?;
        match peek.event {
            Event::Start(Tag::Item) => {
                iter.next().ok_or(Error::ExpectedMoreEvents)?;
                let mut item_blocks = Vec::new();
                loop {
                    let peek = iter.peek().ok_or(Error::ExpectedMoreEvents)?;
                    if peek.event == Event::End(TagEnd::Item) {
                        iter.next().ok_or(Error::ExpectedMoreEvents)?;
                        break;
                    }
                    item_blocks.push(parse_block_element(iter, source, depth + 1)?);
                }
                items.push(item_blocks);
            }

            // This is the end of the container
            Event::End(_) => return Ok(items),

            _ => return Err(Error::ExpectedSpecificTag),
        }
    }
}

fn parse_table_content<'a, I>(
    iter: &mut Peekable<I>,
    source: &str,
    depth: usize,
) -> ParseResult<BlockElement>
where
    I: Iterator<Item = RangedEvent<'a>>,
{
    if depth > MAX_DEPTH {
        return Err(Error::DepthLimitReached);
    }

    if !matches!(
        iter.next(),
        Some(RangedEvent {
            event: Event::Start(Tag::TableHead),
            ..
        })
    ) {
        return Err(Error::ExpectedSpecificTag);
    }

    let table_head = parse_table_cells(iter, source, depth + 1)?;

    if !matches!(
        iter.next(),
        Some(RangedEvent {
            event: Event::End(TagEnd::TableHead),
            ..
        })
    ) {
        return Err(Error::ExpectedSpecificTag);
    }

    let mut table_rows = Vec::new();

    loop {
        let peek = iter.peek().ok_or(Error::ExpectedMoreEvents)?;
        match peek.event {
            Event::Start(Tag::TableRow) => {
                iter.next().ok_or(Error::ExpectedMoreEvents)?;
                let cells = parse_table_cells(iter, source, depth + 1)?;
                table_rows.push(cells);
                if !matches!(
                    iter.next(),
                    Some(RangedEvent {
                        event: Event::End(TagEnd::TableRow),
                        ..
                    })
                ) {
                    return Err(Error::ExpectedSpecificTag);
                }
            }

            // This is the end of the container
            Event::End(TagEnd::Table) => break,

            _ => return Err(Error::ExpectedSpecificTag),
        }
    }

    Ok(BlockElement::Table {
        head: table_head,
        rows: table_rows,
    })
}

fn parse_table_cells<'a, I>(
    iter: &mut Peekable<I>,
    source: &str,
    depth: usize,
) -> ParseResult<Vec<Vec<RangedBlockElement>>>
where
    I: Iterator<Item = RangedEvent<'a>>,
{
    if depth > MAX_DEPTH {
        return Err(Error::DepthLimitReached);
    }

    let mut cells = Vec::new();

    loop {
        let peek = iter.peek().ok_or(Error::ExpectedMoreEvents)?;
        match peek.event {
            Event::Start(Tag::TableCell) => {
                iter.next().ok_or(Error::ExpectedMoreEvents)?;
                let mut cell_blocks = Vec::new();
                loop {
                    let peek = iter.peek().ok_or(Error::ExpectedMoreEvents)?;

                    if peek.event == Event::End(TagEnd::TableCell) {
                        iter.next().ok_or(Error::ExpectedMoreEvents)?;
                        break;
                    }
                    cell_blocks.push(parse_block_element(iter, source, depth + 1)?);
                }
                cells.push(cell_blocks);
            }

            // This is the end of the container
            Event::End(TagEnd::TableHead) | Event::End(TagEnd::TableRow) => return Ok(cells),

            _ => return Err(Error::ExpectedSpecificTag),
        }
    }
}

/// Turns bare URLs in text events into link events.
///
/// Merges consecutive text events first, since the parser splits text at
/// potential delimiters like `_`. Lines of HTML blocks become text. Text in
/// code blocks is passed through, text in links and images is not linkified.
struct Autolinks<'a, I: Iterator<Item = RangedEvent<'a>>> {
    source: &'a str,
    inner: Peekable<I>,
    pending: VecDeque<RangedEvent<'a>>,
    in_code_block: bool,
    in_html_block: bool,
    link_depth: usize,
}

impl<'a, I: Iterator<Item = RangedEvent<'a>>> Autolinks<'a, I> {
    fn new(source: &'a str, inner: I) -> Self {
        Self {
            source,
            inner: inner.peekable(),
            pending: VecDeque::new(),
            in_code_block: false,
            in_html_block: false,
            link_depth: 0,
        }
    }

    fn text(&mut self, start: u32, mut end: u32, mut text: CowStr<'a>) -> RangedEvent<'a> {
        let in_html_block = self.in_html_block;
        let is_text = |next: &RangedEvent| match next.event {
            Event::Text(_) => true,
            Event::Html(_) => in_html_block,
            _ => false,
        };
        while let Some(next) = self.inner.next_if(is_text) {
            if let Event::Text(next_text) | Event::Html(next_text) = next.event {
                text = match self.join_in_source(
                    &text,
                    start as usize..end as usize,
                    &next_text,
                    next.start as usize..next.end as usize,
                ) {
                    Some(joined) => CowStr::Borrowed(joined),
                    None => {
                        let mut merged = text.into_string();
                        merged.push_str(&next_text);
                        merged.into()
                    }
                };
            }
            end = next.end;
        }

        if self.link_depth == 0 {
            self.split_links(start, end, text)
        } else {
            RangedEvent {
                start,
                end,
                event: Event::Text(text),
            }
        }
    }

    /// Queues text and link events of `text` and returns the first of them.
    fn split_links(&mut self, start: u32, end: u32, text: CowStr<'a>) -> RangedEvent<'a> {
        let event = |range: Range<usize>, event| RangedEvent {
            start: start + range.start as u32,
            end: start + range.end as u32,
            event,
        };

        let links = LINK_FINDER
            .links(&text)
            .filter(|link| is_http_url(link.as_str()));

        let mut last_end = 0;
        for link in links {
            if link.start() > last_end {
                let before = slice(&text, last_end..link.start());
                self.pending
                    .push_back(event(last_end..link.start(), Event::Text(before)));
            }
            let range = link.start()..link.end();
            let url = slice(&text, range.clone());
            self.pending.extend([
                event(
                    range.clone(),
                    Event::Start(Tag::Link {
                        link_type: LinkType::Autolink,
                        dest_url: url.clone(),
                        title: "".into(),
                        id: "".into(),
                    }),
                ),
                event(range.clone(), Event::Text(url)),
                event(range, Event::End(TagEnd::Link)),
            ]);
            last_end = link.end();
        }

        if last_end == 0 {
            return RangedEvent {
                start,
                end,
                event: Event::Text(text),
            };
        }
        if last_end < text.len() {
            let after = slice(&text, last_end..text.len());
            self.pending.push_back(RangedEvent {
                start: start + last_end as u32,
                end,
                event: Event::Text(after),
            });
        }
        self.pending.pop_front().expect("at least one link")
    }

    /// Joins the strings a and b if they are adjacent slices of the source.
    fn join_in_source(
        &self,
        a: &CowStr<'a>,
        a_range: Range<usize>,
        b: &CowStr<'a>,
        b_range: Range<usize>,
    ) -> Option<&'a str> {
        let (CowStr::Borrowed(a), CowStr::Borrowed(b)) = (a, b) else {
            return None;
        };
        // Checks if range is inside source and text is the same slice as source.
        let is_source =
            |text: &str, range| self.source.get(range).is_some_and(|s| ptr::eq(text, s));
        (a_range.end == b_range.start
            && is_source(a, a_range.clone())
            && is_source(b, b_range.clone()))
        .then(|| &self.source[a_range.start..b_range.end])
    }
}

fn is_http_url(url: &str) -> bool {
    url.split_once("://").is_some_and(|(scheme, _)| {
        scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
    })
}

impl<'a, I: Iterator<Item = RangedEvent<'a>>> Iterator for Autolinks<'a, I> {
    type Item = RangedEvent<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(event) = self.pending.pop_front() {
            return Some(event);
        }

        let event = self.inner.next()?;
        match event.event {
            Event::Text(text) if !self.in_code_block => {
                return Some(self.text(event.start, event.end, text));
            }
            Event::Html(text) if self.in_html_block => {
                return Some(self.text(event.start, event.end, text));
            }
            Event::Start(Tag::CodeBlock(_)) => self.in_code_block = true,
            Event::End(TagEnd::CodeBlock) => self.in_code_block = false,
            Event::Start(Tag::HtmlBlock) => self.in_html_block = true,
            Event::End(TagEnd::HtmlBlock) => self.in_html_block = false,
            Event::Start(Tag::Link { .. } | Tag::Image { .. }) => self.link_depth += 1,
            Event::End(TagEnd::Link | TagEnd::Image) => {
                self.link_depth = self.link_depth.saturating_sub(1)
            }
            _ => {}
        }
        Some(event)
    }
}

/// Slices `text` without copying if it is borrowed from the input.
fn slice<'a>(text: &CowStr<'a>, range: Range<usize>) -> CowStr<'a> {
    match text {
        CowStr::Borrowed(text) => CowStr::Borrowed(&text[range]),
        text => text[range].to_owned().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setext_headings_become_paragraphs() {
        for input in ["foo\n-", "foo\n---", "foo\n=", "foo\nBar\n---"] {
            let content = MessageContent::try_parse_markdown(input).unwrap();
            assert!(
                matches!(
                    content.elements.as_slice(),
                    [RangedBlockElement {
                        element: BlockElement::Paragraph(_),
                        ..
                    }]
                ),
                "expected paragraph for {input:?}",
            );
        }
    }

    #[test]
    fn atx_headings_are_kept() {
        for input in ["# foo", "   ## foo", "### foo ###"] {
            let content = MessageContent::try_parse_markdown(input).unwrap();
            assert!(
                matches!(
                    content.elements.as_slice(),
                    [RangedBlockElement {
                        element: BlockElement::Heading(_),
                        ..
                    }]
                ),
                "expected heading for {input:?}",
            );
        }
    }

    #[test]
    fn lone_dash_is_still_a_list() {
        for input in ["-", "- ", "- salad"] {
            let content = MessageContent::try_parse_markdown(input).unwrap();
            assert!(
                matches!(
                    content.elements.as_slice(),
                    [RangedBlockElement {
                        element: BlockElement::UnorderedList(_),
                        ..
                    }]
                ),
                "expected list for {input:?}",
            );
        }
    }

    #[test]
    fn nested_images() {
        MessageContent::try_parse_markdown(r#"![hey *ho*](url)"#).unwrap();
        MessageContent::try_parse_markdown(r#"![![Bad link](img.jpg)](url)"#).unwrap();
    }

    #[test]
    fn raw_html() {
        MessageContent::try_parse_markdown(
            r#"<div><div><p><s>Oh no! Unclosed html tags!

But it ends after the paragraph"#,
        )
        .unwrap();
    }

    #[test]
    fn indented_code_block() {
        MessageContent::try_parse_markdown(
            r#"
    asdf
    asdf"#,
        )
        .unwrap();
    }

    #[test]
    fn max_depth() {
        // Test max depth using nested quotes
        MessageContent::try_parse_markdown(&">".repeat(MAX_DEPTH)).unwrap();
        assert_eq!(
            MessageContent::try_parse_markdown(&">".repeat(MAX_DEPTH + 1)),
            Err(Error::DepthLimitReached)
        );
    }

    #[test]
    fn text_in_html_block() {
        MessageContent::try_parse_markdown(">a<a>").unwrap();
    }

    #[test]
    fn inline_html() {
        MessageContent::try_parse_markdown("|>\n|-\n<Y>").unwrap();
    }

    fn parse_links(input: &str) -> Vec<RangedInlineElement> {
        let content = MessageContent::try_parse_markdown(input).unwrap();
        match content.elements.as_slice() {
            [] => Vec::new(),
            [paragraph] => match &paragraph.element {
                BlockElement::Paragraph(inline_elements) => inline_elements.clone(),
                other => panic!("Expected a Paragraph block element, got {other:?}"),
            },
            other => panic!("Expected at most one block element, got {other:?}"),
        }
    }

    #[track_caller]
    fn is_text(elem: &RangedInlineElement, expected: &str, range: (u32, u32)) {
        match &elem.element {
            InlineElement::Text(t) => {
                assert_eq!(t, expected);
                assert_eq!((elem.start, elem.end), range);
            }
            _ => panic!("Expected Text, got {:?}", elem.element),
        }
    }

    #[track_caller]
    fn is_link(elem: &RangedInlineElement, expected: &str, range: (u32, u32)) {
        match &elem.element {
            InlineElement::Link { dest_url, children } => {
                assert_eq!(dest_url, expected);
                assert_eq!((elem.start, elem.end), range);
                assert_eq!(children.len(), 1);
                if let InlineElement::Text(child_text) = &children[0].element {
                    assert_eq!(child_text, expected);
                } else {
                    panic!("Child of Link should be Text");
                }
            }
            _ => panic!("Expected Link, got {:?}", elem.element),
        }
    }

    #[test]
    fn collect_links_no_links() {
        let elems = parse_links("hello world");
        assert_eq!(elems.len(), 1);
        is_text(&elems[0], "hello world", (0, 11));
    }

    #[test]
    fn collect_links_single() {
        let elems = parse_links("Visit https://example.com now!");
        assert_eq!(elems.len(), 3);

        is_text(&elems[0], "Visit ", (0, 6));
        is_link(&elems[1], "https://example.com", (6, 25));
        is_text(&elems[2], " now!", (25, 30));
    }

    #[test]
    fn collect_links_multiple() {
        let elems = parse_links("A https://a.com and https://b.com.");
        assert_eq!(elems.len(), 5);

        is_text(&elems[0], "A ", (0, 2));
        is_link(&elems[1], "https://a.com", (2, 15));
        is_text(&elems[2], " and ", (15, 20));
        is_link(&elems[3], "https://b.com", (20, 33)); // note: regex includes trailing '.' due to \S+
        is_text(&elems[4], ".", (33, 34));
    }

    #[test]
    fn collect_links_at_start() {
        let elems = parse_links("https://example.com start");
        assert_eq!(elems.len(), 2);

        is_link(&elems[0], "https://example.com", (0, 19));
        is_text(&elems[1], " start", (19, 25));
    }

    #[test]
    fn collect_links_at_end() {
        let elems = parse_links("end https://example.com");
        assert_eq!(elems.len(), 2);

        is_text(&elems[0], "end ", (0, 4));
        is_link(&elems[1], "https://example.com", (4, 23));
    }

    #[test]
    fn collect_links_adjacent() {
        let elems = parse_links("https://a.comhttps://b.com");
        assert_eq!(elems.len(), 2);
        is_link(&elems[0], "https://a.comhttps", (0, 18));
        is_text(&elems[1], "://b.com", (18, 26));
    }

    #[test]
    fn extract_link_empty_string() {
        let elems = parse_links("");
        assert!(elems.is_empty());
    }

    #[test]
    fn collect_links_emoji() {
        let elems = parse_links("Check this 🌐 https://example.com 🚀!");
        assert_eq!(elems.len(), 3);
        is_text(&elems[0], "Check this 🌐 ", (0, 16));
        is_link(&elems[1], "https://example.com", (16, 35));
        is_text(&elems[2], " 🚀!", (35, 41));
    }

    #[test]
    fn collect_links_case_insensitive() {
        let elems = parse_links("HTTPS://Example.com hTtPs://EXAMPLE.COM");
        assert_eq!(elems.len(), 3);
        is_link(&elems[0], "HTTPS://Example.com", (0, 19));
        is_text(&elems[1], " ", (19, 20));
        is_link(&elems[2], "hTtPs://EXAMPLE.COM", (20, 39));
    }

    #[test]
    fn collect_links_trailing_punctuation() {
        let text = "Check this link: https://example.com, and this one: http://example.org!";
        let elems = parse_links(text);
        assert_eq!(elems.len(), 5);
        is_text(&elems[0], "Check this link: ", (0, 17));
        is_link(&elems[1], "https://example.com", (17, 36));
        is_text(&elems[2], ", and this one: ", (36, 52));
        is_link(&elems[3], "http://example.org", (52, 70));
        is_text(&elems[4], "!", (70, 71));
    }

    #[test]
    fn collect_links_balanced_closing_paren() {
        let elems = parse_links("See https://en.wikipedia.org/wiki/Foo_(bar) now");
        assert_eq!(elems.len(), 3);
        is_text(&elems[0], "See ", (0, 4));
        is_link(
            &elems[1],
            "https://en.wikipedia.org/wiki/Foo_(bar)",
            (4, 43),
        );
        is_text(&elems[2], " now", (43, 47));
    }

    #[test]
    fn collect_links_not_inside_link_text() {
        let elems = parse_links("[see https://a.com](https://b.com)");
        assert_eq!(elems.len(), 1);
        match &elems[0].element {
            InlineElement::Link { dest_url, children } => {
                assert_eq!(dest_url, "https://b.com");
                assert_eq!(children.len(), 1);
                is_text(&children[0], "see https://a.com", (1, 18));
            }
            other => panic!("Expected Link, got {other:?}"),
        }
    }

    #[test]
    fn collect_links_in_html_block() {
        let elems = parse_links("<div> https://a.com");
        assert_eq!(elems.len(), 2);
        is_text(&elems[0], "<div> ", (0, 6));
        is_link(&elems[1], "https://a.com", (6, 19));
    }

    #[test]
    fn collect_links_unbalanced_closing_paren() {
        let elems = parse_links("(see https://example.com)");
        assert_eq!(elems.len(), 3);
        is_text(&elems[0], "(see ", (0, 5));
        is_link(&elems[1], "https://example.com", (5, 24));
        is_text(&elems[2], ")", (24, 25));
    }

    #[test]
    fn autolink_with_underscores() {
        let text = "https://example.com/path/_suffix";
        let message_content = MessageContent::try_parse_markdown(text).unwrap();

        // Expecting one block element: a paragraph
        assert_eq!(message_content.elements.len(), 1);
        let paragraph = message_content.elements.first().unwrap();

        match &paragraph.element {
            BlockElement::Paragraph(inline_elements) => {
                assert_eq!(inline_elements.len(), 1);
                is_link(&inline_elements[0], text, (0, text.len() as u32));
            }
            _ => panic!("Expected a Paragraph block element"),
        }
    }

    /// Untrimmed preview text, with each mention as its hint.
    fn content_text(content: &MessageContent) -> String {
        let mut preview = Preview::default();
        preview.push_blocks(&content.elements, "\n");
        preview.into_hint_text()
    }

    fn plain_text(markdown: &str) -> String {
        content_text(&MessageContent::try_parse_markdown(markdown).unwrap())
    }

    #[test]
    fn plain_text_keeps_link_text_only() {
        assert_eq!(
            plain_text("I've written up an [introduction to MLS](https://ratchet.ing/mls-intro)"),
            "I've written up an introduction to MLS",
        );
    }

    #[test]
    fn plain_text_keeps_bare_urls() {
        assert_eq!(
            plain_text("see https://example.com/a_b"),
            "see https://example.com/a_b"
        );
    }

    #[test]
    fn plain_text_drops_inline_markers() {
        assert_eq!(
            plain_text("**bold** _italic_ ~~struck~~ `code` <b>"),
            "bold italic struck code <b>",
        );
    }

    #[test]
    fn plain_text_puts_blocks_on_lines() {
        let markdown =
            "# Title\n\n> quoted\n\n- one\n- [x] two\n  - nested\n\n3. three\n\n---\n\nend";
        assert_eq!(
            plain_text(markdown),
            "Title\nquoted\none\ntwo\nnested\nthree\nend"
        );
    }

    #[test]
    fn plain_text_keeps_soft_breaks() {
        assert_eq!(plain_text("first\nsecond"), "first\nsecond");
    }

    #[test]
    fn plain_text_of_code_blocks() {
        assert_eq!(
            plain_text("```rust\nlet a = 1;\nlet b = 2;\n```"),
            "let a = 1;\nlet b = 2;"
        );
        assert_eq!(plain_text("    indented"), "indented");
    }

    #[test]
    fn plain_text_of_tables() {
        assert_eq!(
            plain_text("| a | b |\n|---|---|\n| 1 |   |\n| **2** | 3 |\n|   | 4 |"),
            "a b\n1\n2 3\n4",
        );
    }

    #[test]
    fn plain_text_replaces_images() {
        assert_eq!(
            plain_text("look ![a *cat*](https://example.com/cat.png) here"),
            "look 🖼️ here"
        );
    }

    #[test]
    fn plain_text_skips_empty_blocks() {
        assert_eq!(plain_text("start\n\n#\n\nend"), "start\nend");
    }

    #[test]
    fn plain_text_of_rule_only_is_empty() {
        assert_eq!(plain_text("---"), "");
    }

    #[test]
    fn plain_text_of_error() {
        assert_eq!(
            content_text(&MessageContent::error("Invalid message".to_owned())),
            "Invalid message"
        );
    }

    const ALICE_URI: &str = "mimi://example.com/u/00000000-0000-0000-0000-000000000001";
    const BOB_URI: &str = "mimi://example.com/u/00000000-0000-0000-0000-000000000002";

    fn parse_paragraph(input: &str) -> Vec<RangedInlineElement> {
        let content = MessageContent::try_parse_markdown(input).unwrap();
        assert_eq!(content.elements.len(), 1);
        match &content.elements[0].element {
            BlockElement::Paragraph(inline_elements) => inline_elements.clone(),
            other => panic!("Expected a Paragraph block element, got {other:?}"),
        }
    }

    fn is_mention(elem: &RangedInlineElement, expected_uri: &str, expected_hint: &str) {
        match &elem.element {
            InlineElement::UserMention { user_id, hint } => {
                let user_id: UserId = user_id.clone().into();
                assert_eq!(user_id.uri(), expected_uri);
                assert_eq!(hint, expected_hint);
            }
            other => panic!("Expected UserMention, got {other:?}"),
        }
    }

    #[test]
    fn mention_alone() {
        let elems = parse_paragraph(&format!("[@Alice]({ALICE_URI})"));
        assert_eq!(elems.len(), 1);
        is_mention(&elems[0], ALICE_URI, "@Alice");
    }

    #[test]
    fn mention_in_text() {
        let elems = parse_paragraph(&format!("Kudos to [@Alice]({ALICE_URI}) for the release!"));
        assert_eq!(elems.len(), 3);
        is_text(&elems[0], "Kudos to ", (0, 9));
        is_mention(&elems[1], ALICE_URI, "@Alice");
        is_text(&elems[2], " for the release!", (76, 93));
    }

    #[test]
    fn mention_inside_bold() {
        let elems = parse_paragraph(&format!("**[@Alice]({ALICE_URI})**"));
        assert_eq!(elems.len(), 1);
        match &elems[0].element {
            InlineElement::Bold(children) => {
                assert_eq!(children.len(), 1);
                is_mention(&children[0], ALICE_URI, "@Alice");
            }
            other => panic!("Expected Bold, got {other:?}"),
        }
    }

    #[test]
    fn adjacent_mentions() {
        let elems = parse_paragraph(&format!("[@Alice]({ALICE_URI})[@Bob]({BOB_URI})"));
        assert_eq!(elems.len(), 2);
        is_mention(&elems[0], ALICE_URI, "@Alice");
        is_mention(&elems[1], BOB_URI, "@Bob");
    }

    #[test]
    fn mention_hint_with_nested_formatting() {
        let elems = parse_paragraph(&format!("[@**Alice** ~~Smith~~]({ALICE_URI})"));
        assert_eq!(elems.len(), 1);
        is_mention(&elems[0], ALICE_URI, "@Alice Smith");
    }

    #[test]
    fn mimi_link_with_non_user_path_stays_link() {
        for uri in [
            "mimi://example.com/attachment/x",
            "mimi://example.com/u/not-a-uuid",
            "mimi://example.com/u/00000000-0000-0000-0000-000000000001/extra",
        ] {
            let elems = parse_paragraph(&format!("[text]({uri})"));
            assert_eq!(elems.len(), 1);
            match &elems[0].element {
                InlineElement::Link { dest_url, .. } => assert_eq!(dest_url, uri),
                other => panic!("Expected Link, got {other:?}"),
            }
        }
    }

    #[test]
    fn mention_in_code_stays_code() {
        let elems = parse_paragraph(&format!("`[@Alice]({ALICE_URI})`"));
        assert_eq!(elems.len(), 1);
        assert!(matches!(&elems[0].element, InlineElement::Code(_)));
    }

    fn user(uri: &str) -> UiUserId {
        UserId::parse_uri(uri).unwrap().into()
    }

    fn mention(uri: &str, hint: &str) -> PreviewPart {
        PreviewPart::Mention {
            user_id: user(uri),
            hint: hint.to_owned(),
        }
    }

    fn text(value: &str) -> PreviewPart {
        PreviewPart::Text(value.to_owned())
    }

    fn preview(markdown: &str) -> Option<Vec<PreviewPart>> {
        MessageContent::try_parse_markdown(markdown)
            .unwrap()
            .preview(markdown)
    }

    #[test]
    fn preview_keeps_mentions_apart() {
        let markdown = format!("Kudos to [@Alice]({ALICE_URI})!\n\n> and **[@Bob]({BOB_URI})**");
        assert_eq!(
            preview(&markdown),
            Some(vec![
                text("Kudos to "),
                mention(ALICE_URI, "@Alice"),
                text("!\nand "),
                mention(BOB_URI, "@Bob"),
            ])
        );
    }

    #[test]
    fn preview_trims_text_around_mentions() {
        let markdown = format!("\u{2003}hi [@Alice]({ALICE_URI})\u{2003}");
        assert_eq!(
            preview(&markdown),
            Some(vec![text("hi "), mention(ALICE_URI, "@Alice")])
        );
    }

    #[test]
    fn preview_of_mention_with_empty_hint_is_not_blank() {
        let markdown = format!("[]({ALICE_URI})");
        assert_eq!(preview(&markdown), Some(vec![mention(ALICE_URI, "")]));
    }

    #[test]
    fn preview_of_mention_in_table() {
        let markdown = format!("| who | what |\n|---|---|\n| [@Bob]({BOB_URI}) | x |");
        assert_eq!(
            preview(&markdown),
            Some(vec![
                text("who what\n"),
                mention(BOB_URI, "@Bob"),
                text(" x"),
            ])
        );
    }

    #[test]
    fn preview_text_shows_mention_hints() {
        let markdown = format!("hi [@Alice]({ALICE_URI})");
        let content = MessageContent::try_parse_markdown(&markdown).unwrap();
        assert_eq!(
            content.preview_text(&markdown).as_deref(),
            Some("hi @Alice")
        );
    }

    #[test]
    fn join_preview_names_mentions() {
        let parts = [
            mention(ALICE_URI, "@Mallory"),
            text(" and "),
            mention(BOB_URI, "@Bob"),
        ];
        let alice = user(ALICE_URI);
        let joined = join_preview(&parts, |user_id, hint| {
            if *user_id == alice {
                "@Alice".to_owned()
            } else {
                hint.to_owned()
            }
        });
        assert_eq!(joined, "@Alice and @Bob");
    }
}
