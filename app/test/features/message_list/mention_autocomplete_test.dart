// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/core/core.dart';
import 'package:air/features/message_list/mention_autocomplete.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../helpers.dart';

void main() {
  final alice = 1.userId();
  final bob = 2.userId();
  final carol = 3.userId();

  UiUserProfile profile(UiUserId userId, String displayName) =>
      UiUserProfile(userId: userId, displayName: displayName);

  final profiles = {
    alice: profile(alice, 'Alice'),
    bob: profile(bob, 'Bob Smith'),
    carol: profile(carol, 'Carol'),
  };

  String testUri(UiUserId userId) => 'mimi://${userId.domain}/u/${userId.uuid}';

  MentionAutocompleteStrategy buildStrategy() => MentionAutocompleteStrategy(
    getMembers: () => [alice, bob, carol],
    getProfile: (userId) => profiles[userId]!,
    getOwnUserId: () => alice,
    mentionUri: testUri,
  );

  TextEditingValue value(String text, [int? caret]) => TextEditingValue(
    text: text,
    selection: TextSelection.collapsed(offset: caret ?? text.length),
  );

  group('MentionAutocompleteStrategy', () {
    group('findTrigger', () {
      test('triggers on @ at start of input', () {
        final trigger = buildStrategy().findTrigger(value('@bo'));
        expect(trigger, isNotNull);
        expect(trigger!.start, 0);
        expect(trigger.end, 3);
        expect(trigger.query, 'bo');
      });

      test('triggers on bare @ with empty query', () {
        final trigger = buildStrategy().findTrigger(value('@'));
        expect(trigger, isNotNull);
        expect(trigger!.query, '');
      });

      test('triggers on @ after whitespace', () {
        final trigger = buildStrategy().findTrigger(value('hello @Bo'));
        expect(trigger, isNotNull);
        expect(trigger!.start, 6);
        expect(trigger.query, 'Bo');
      });

      test('does not trigger on word-interior @ (email addresses)', () {
        expect(buildStrategy().findTrigger(value('user@example.com')), isNull);
      });

      test('does not trigger when query contains whitespace', () {
        expect(buildStrategy().findTrigger(value('@bob smith')), isNull);
      });

      test('does not trigger when caret is before the query', () {
        expect(buildStrategy().findTrigger(value('hi @bob', 2)), isNull);
      });

      test('does not trigger on expanded selection', () {
        const expanded = TextEditingValue(
          text: '@bob',
          selection: TextSelection(baseOffset: 0, extentOffset: 4),
        );
        expect(buildStrategy().findTrigger(expanded), isNull);
      });
    });

    group('suggestionsFor', () {
      test('filters case-insensitively and sorts alphabetically', () async {
        final suggestions = await buildStrategy().suggestionsFor('o');
        expect(suggestions.map((s) => s.displayName), ['Bob Smith', 'Carol']);
      });

      test('excludes the local user', () async {
        final suggestions = await buildStrategy().suggestionsFor('');
        expect(suggestions.map((s) => s.userId), isNot(contains(alice)));
        expect(suggestions, hasLength(2));
      });

      test('matches anywhere in the display name', () async {
        final suggestions = await buildStrategy().suggestionsFor('smith');
        expect(suggestions.map((s) => s.displayName), ['Bob Smith']);
      });

      Future<List<String>> suggest(List<String> names, String query) async {
        final profilesById = {alice: profiles[alice]!};
        for (final (i, name) in names.indexed) {
          final userId = (i + 2).userId();
          profilesById[userId] = profile(userId, name);
        }
        final strategy = MentionAutocompleteStrategy(
          getMembers: () => [...profilesById.keys],
          getProfile: (userId) => profilesById[userId]!,
          getOwnUserId: () => alice,
          mentionUri: testUri,
        );
        final suggestions = await strategy.suggestionsFor(query);
        return [for (final s in suggestions) s.displayName];
      }

      test('groups by name start, word start, then inside', () async {
        final names = [
          'Emma',
          'Tomasz Malinowski',
          'Matteo',
          'Jean-Marc',
          'Tomás',
          'Anna Marković',
          'Magnus',
          'Ingrid',
        ];

        expect(await suggest(names, 'ma'), [
          'Magnus',
          'Matteo',
          'Anna Marković',
          'Jean-Marc',
          'Tomasz Malinowski',
          'Emma',
          'Tomás',
        ]);
      });

      test('ignores accents in names and in the query', () async {
        final names = ['Anja Junker', 'Jürgen', 'René', 'Łukasz', 'Søren'];

        expect(await suggest(names, 'ju'), ['Jürgen', 'Anja Junker']);
        expect(await suggest(names, 'rene'), ['René']);
        expect(await suggest(['Rene'], 'rené'), ['Rene']);
        expect(await suggest(names, 'lu'), ['Łukasz']);
        expect(await suggest(names, 'sor'), ['Søren']);
        expect(await suggest(['Άννα'], 'αν'), ['Άννα']);
      });

      test('treats final sigma as sigma', () async {
        expect(await suggest(['ΓΙΩΡΓΟΣ'], 'γιώργος'), ['ΓΙΩΡΓΟΣ']);
        expect(await suggest(['Οδυσσέας'], 'ΟΔΥΣΣΕΑΣ'), ['Οδυσσέας']);
      });

      test('breaks words at underscores but not at digits', () async {
        expect(await suggest(['Annamaria', 'Sofia_Maria'], 'maria'), [
          'Sofia_Maria',
          'Annamaria',
        ]);
        expect(await suggest(['Jonas1995', 'Marta 95'], '95'), [
          'Marta 95',
          'Jonas1995',
        ]);
      });

      test('orders names that fold the same by their spelling', () async {
        expect(await suggest(['emile', 'Émile', 'Emile'], 'em'), [
          'Emile',
          'emile',
          'Émile',
        ]);
      });

      test('ignores combining marks', () async {
        const decomposed = 'Ju\u0308rgen';

        expect(await suggest([decomposed], 'jur'), [decomposed]);
      });

      test('lists every member alphabetically for a bare @', () async {
        expect(await suggest(['Zoe', 'Eva', 'Émile', 'bob'], ''), [
          'bob',
          'Émile',
          'Eva',
          'Zoe',
        ]);
      });

      test('shows every match', () async {
        final names = [for (var i = 0; i < 12; i++) 'Member $i'];

        expect(await suggest(names, 'mem'), hasLength(12));
      });
    });

    group('applySuggestion', () {
      test('replaces the trigger with a mention link and a space', () {
        final strategy = buildStrategy();
        final trigger = strategy.findTrigger(value('hello @bo'))!;
        final suggestion = profiles[bob]!;

        final result = strategy.applySuggestion(
          value('hello @bo'),
          trigger,
          suggestion,
        );

        expect(result.text, 'hello [@Bob Smith](${testUri(bob)}) ');
        expect(result.selection.baseOffset, result.text.length);
      });

      test('reuses the whitespace already after the trigger', () {
        final strategy = buildStrategy();
        final before = value('@bo and more', 3);
        final trigger = strategy.findTrigger(before)!;

        final result = strategy.applySuggestion(
          before,
          trigger,
          profiles[bob]!,
        );

        final mention = '[@Bob Smith](${testUri(bob)})';
        expect(result.text, '$mention and more');
        expect(result.selection.baseOffset, mention.length + 1);
      });

      test('re-resolves the display name at apply time', () {
        // The profile may finish loading between building the suggestion
        // (placeholder name) and applying it.
        var name = 'Sneaky Tapir';
        final strategy = MentionAutocompleteStrategy(
          getMembers: () => [bob],
          getProfile: (_) => profile(bob, name),
          getOwnUserId: () => alice,
          mentionUri: testUri,
        );
        final trigger = strategy.findTrigger(value('@sn'))!;
        final suggestion = profile(bob, name);
        name = 'Bob Smith';

        final result = strategy.applySuggestion(
          value('@sn'),
          trigger,
          suggestion,
        );

        expect(result.text, '[@Bob Smith](${testUri(bob)}) ');
      });

      test('escapes markdown link text characters in display names', () {
        final tricky = profile(carol, r'Carol [x] \o/');
        final strategy = MentionAutocompleteStrategy(
          getMembers: () => [carol],
          getProfile: (_) => tricky,
          getOwnUserId: () => alice,
          mentionUri: testUri,
        );
        final trigger = strategy.findTrigger(value('@ca'))!;

        final result = strategy.applySuggestion(value('@ca'), trigger, tricky);

        expect(
          result.text,
          r'[@Carol \[x\] \\o/]'
          '(${testUri(carol)}) ',
        );
      });
    });
  });
}
