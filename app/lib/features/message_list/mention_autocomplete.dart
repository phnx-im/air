// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';

import 'package:air/core/api/markdown.dart';
import 'package:air/core/core.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/mention_picker/mention_picker.dart';
import 'package:air/ds/patterns/mention_picker/mention_picker_tokens.dart';
import 'package:air/features/message_list/widgets/suggestion_overlay.dart';
import 'package:air/features/message_list/widgets/text_autocomplete.dart';
import 'package:air/features/user/avatar.dart';
import 'package:material_ui/material_ui.dart';

/// Autocompletes `@` mentions of chat members in the composer.
///
/// The selected member is inserted as a markdown link to their mimi user URI
/// (`[@Display Name](mimi://<domain>/u/<uuid>)`) followed by a space, which the
/// message renderer shows as a mention pill.
class MentionAutocompleteStrategy
    implements TextAutocompleteStrategy<UiUserProfile> {
  MentionAutocompleteStrategy({
    required this.getMembers,
    required this.getProfile,
    required this.getOwnUserId,
    this.mentionUri = _defaultMentionUri,
  });

  /// Returns the members of the current chat.
  final List<UiUserId> Function() getMembers;

  /// Resolves the profile of a member.
  final UiUserProfile Function(UiUserId userId) getProfile;

  /// Returns the local user's id (excluded from suggestions).
  final UiUserId Function() getOwnUserId;

  /// Formats the mention link destination; injectable for tests.
  final String Function(UiUserId userId) mentionUri;

  static String _defaultMentionUri(UiUserId userId) =>
      userMentionUri(userId: userId);

  /// Returns a trigger when the caret sits after an `@` mention query.
  @override
  AutocompleteTrigger? findTrigger(TextEditingValue value) {
    // Only operate when the caret is collapsed and inside the text.
    if (!value.selection.isValid || !value.selection.isCollapsed) {
      return null;
    }
    final caret = value.selection.baseOffset;
    if (caret <= 0 || caret > value.text.length) {
      return null;
    }
    // Only trigger on an `@` immediately left of the caret with no whitespace
    // in between. The `@` must sit at the start of the text or be preceded by
    // whitespace, so word-interior `@`s (e.g. email addresses) don't match.
    final untilCaret = value.text.substring(0, caret);
    final match = RegExp(r'(^|\s)(@[^\s@]*)$').firstMatch(untilCaret);
    final fragment = match?.group(2);
    if (fragment == null) {
      return null;
    }
    final start = match!.end - fragment.length;
    // An empty query is valid: a bare `@` lists all members.
    return AutocompleteTrigger(
      start: start,
      end: caret,
      query: fragment.substring(1),
    );
  }

  /// Filter chat members by display name, excluding the local user.
  ///
  /// Matching ignores case and accents. Names that start with the query come
  /// first, then names with a later word that starts with it, then names that
  /// contain it elsewhere. Each group is in alphabetical order.
  @override
  FutureOr<List<UiUserProfile>> suggestionsFor(String query) {
    final ownUserId = getOwnUserId();
    final foldedQuery = _fold(query);
    final matches =
        <({_MatchKind kind, String foldedName, UiUserProfile profile})>[];
    for (final userId in getMembers()) {
      if (userId == ownUserId) continue;
      final profile = getProfile(userId);
      final foldedName = _fold(profile.displayName);
      final kind = _matchKind(foldedName, foldedQuery);
      if (kind != null) {
        matches.add((kind: kind, foldedName: foldedName, profile: profile));
      }
    }
    matches.sort((a, b) {
      final byKind = a.kind.index.compareTo(b.kind.index);
      if (byKind != 0) return byKind;
      final byName = a.foldedName.compareTo(b.foldedName);
      if (byName != 0) return byName;
      return a.profile.displayName.compareTo(b.profile.displayName);
    });
    return [for (final match in matches) match.profile];
  }

  /// Replace the `@query` text with a markdown mention link and put the caret
  /// after the space that follows it.
  @override
  TextEditingValue applySuggestion(
    TextEditingValue value,
    AutocompleteTrigger trigger,
    UiUserProfile suggestion,
  ) {
    final uri = mentionUri(suggestion.userId);
    // Re-resolve the profile: it may have finished loading after the
    // suggestion was built.
    final name = _escapeLinkText(getProfile(suggestion.userId).displayName);
    final mention = '[@$name]($uri)';
    // A mention picked in front of existing whitespace reuses it instead of
    // adding a second space.
    final followedBySpace = value.text
        .substring(trigger.end)
        .startsWith(RegExp(r'\s'));
    final newText = value.text.replaceRange(
      trigger.start,
      trigger.end,
      followedBySpace ? mention : '$mention ',
    );
    final newSelection = TextSelection.collapsed(
      offset: trigger.start + mention.length + 1,
    );
    return TextEditingValue(text: newText, selection: newSelection);
  }

  /// Style the overlay as the mention picker card.
  @override
  SuggestionOverlayStyle overlayStyle(BuildContext context) {
    return SuggestionOverlayStyle(
      backgroundColor: MentionPickerTokens.background(
        SemanticPalette.of(context),
      ),
      borderRadius: BorderRadius.circular(MentionPickerTokens.radius),
      elevation: MentionPickerTokens.elevation,
      minWidth: MentionPickerTokens.width,
      maxWidth: MentionPickerTokens.width,
      // Shows every suggestion while there is room above the field. The
      // overlay caps the height to that room and scrolls beyond it.
      maxHeight: double.infinity,
      padding: MentionPickerTokens.padding,
      itemSpacing: MentionPickerTokens.rowGap,
    );
  }

  /// Render each member suggestion row with avatar and display name.
  @override
  Widget buildSuggestionItem(
    BuildContext context,
    UiUserProfile suggestion,
    bool isHighlighted,
  ) {
    final tokens = MentionPickerTokens.current;
    return MentionPickerRow(
      tokens: tokens,
      avatar: UserAvatar(profile: suggestion, size: tokens.avatarSize),
      name: suggestion.displayName,
      highlighted: isHighlighted,
    );
  }

  /// Escapes characters that would break out of a markdown link text.
  String _escapeLinkText(String text) =>
      text.replaceAllMapped(RegExp(r'[\\\[\]]'), (match) => '\\${match[0]}');
}

/// Where the query matches a display name, in the order the picker shows them.
enum _MatchKind { nameStart, wordStart, inside }

_MatchKind? _matchKind(String name, String query) {
  final first = name.indexOf(query);
  if (first == -1) return null;
  if (first == 0) return .nameStart;
  // A later occurrence may start a word even when the first one does not.
  for (var i = first; i != -1; i = name.indexOf(query, i + 1)) {
    if (!_wordCharacter.hasMatch(name[i - 1])) return .wordStart;
  }
  return .inside;
}

final _wordCharacter = RegExp(r'[\p{L}\p{N}]', unicode: true);

/// Lowercases [text] and replaces accented letters by their base letter.
String _fold(String text) {
  final folded = StringBuffer();
  for (final rune in text.toLowerCase().runes) {
    // Decomposed text writes an accent as a combining mark after the letter.
    if (rune >= 0x0300 && rune <= 0x036F) continue;
    folded.write(_baseLetters[rune] ?? String.fromCharCode(rune));
  }
  return folded.toString();
}

/// Accented lowercase letters, keyed by their base letter.
///
/// It covers European languages written in Latin or Greek script. Letters with
/// a stroke, like "ł" and "ø", have no Unicode decomposition but read as
/// accented letters to most people. The Greek final sigma "ς" folds to "σ",
/// since "Σ" can lowercase to either.
const _accentedLetters = {
  'a': 'àáâãäåāăą',
  'c': 'çćĉċč',
  'd': 'ďđ',
  'e': 'èéêëēĕėęě',
  'g': 'ĝğġģ',
  'h': 'ĥħ',
  'i': 'ìíîïĩīĭįı',
  'j': 'ĵ',
  'k': 'ķ',
  'l': 'ĺļľŀł',
  'n': 'ñńņň',
  'o': 'òóôõöøōŏő',
  'r': 'ŕŗř',
  's': 'śŝşšș',
  't': 'ţťŧț',
  'u': 'ùúûüũūŭůűų',
  'w': 'ŵ',
  'y': 'ýÿŷ',
  'z': 'źżž',
  'α': 'ά',
  'ε': 'έ',
  'η': 'ή',
  'ι': 'ίϊΐ',
  'ο': 'ό',
  'σ': 'ς',
  'υ': 'ύϋΰ',
  'ω': 'ώ',
};

final _baseLetters = {
  for (final MapEntry(key: base, value: accented) in _accentedLetters.entries)
    for (final rune in accented.runes) rune: base,
};
