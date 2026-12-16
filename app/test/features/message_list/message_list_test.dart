// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:typed_data';

import 'package:air/features/chat/chat_details_cubit.dart';
import 'package:air/core/api/markdown.dart';
import 'package:air/core/core.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/features/message_list/message_list_view.dart';
import 'package:air/features/message_list/message_list_cubit.dart';
import 'package:air/features/message_list/message_cubit.dart';
import 'package:air/features/message_list/scroll_to_bottom_controller.dart';
import 'package:air/features/message_list/widgets/user_mention_pill.dart';
import 'package:air/ds/patterns/message_meta/message_meta.dart';
import 'package:air/ds/patterns/reaction_bar/reaction_bar.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/features/user/users_cubit.dart';
import 'package:air/features/you/linked_devices_cubit.dart';
import 'package:air/util/time/time_labels.dart';
import 'package:bloc_test/bloc_test.dart';
import 'package:flutter/gestures.dart';
import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';

import '../chat_list/chat_list_content_test.dart';
import '../../helpers.dart';
import '../../mocks.dart';

// NB: do not forget to adjust this, when you add more content to render
const highTestSize = Size(1080, 4500);

final chatId = 1.chatId();

final firstMessageContent = textContent('Hello Alice from Bob');

final firstDeletedMessageContent = UiMimiContent(
  topicId: Uint8List(0),
  attachments: [],

  replaces: Uint8List(0),
);

final veryLongMimiContent = textContent(
  '''Nice to see you both here! 👋

This is a message with multiple lines. It should be properly displayed in the message bubble and split between multiple lines.''',
);

final messages = [
  UiChatMessage(
    id: 1.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:00:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 2.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: 'Hello Alice from Bob',
          topicId: Uint8List(0),
          content: simpleMessage('Hello Alice from Bob'),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 2.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:01:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 3.userId(),
        sent: true,
        edited: true,
        content: UiMimiContent(
          plainBody: 'Hello Alice. This is a long message that should not be truncated but properly split into multiple lines.',
          topicId: Uint8List(0),
          content: simpleMessage(
            'Hello Alice. This is a long message that should not be truncated but properly split into multiple lines.',
          ),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 100.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:04:01.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 3.userId(),
        sent: true,
        edited: false,
        content: richContent,
      ),
    ),
    status: UiMessageStatus.delivered,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 3.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:02:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: true,
        content: UiMimiContent(
          plainBody: 'Hello Bob and Eve',
          topicId: Uint8List(0),
          content: simpleMessage('Hello Bob and Eve'),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 4.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:03:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: 'How are you doing?',
          topicId: Uint8List(0),
          content: simpleMessage('How are you doing?'),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 5.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:03:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: veryLongMimiContent,
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 7.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:08:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: richContent,
      ),
    ),
    status: UiMessageStatus.delivered,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 8.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:13:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          topicId: Uint8List(0),
          plainBody: "This is a delivered message",
          content: simpleMessage("This is a delivered message"),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.delivered,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 9.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:18:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          topicId: Uint8List(0),
          plainBody: "This is a read message",
          content: simpleMessage("This is a read message"),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.read,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 10.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:23:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          topicId: Uint8List(0),
          plainBody: "This is a reply to Bob",
          content: simpleMessage("Hello Bob from Alice"),
          attachments: [],
        ),
      ),
    ),
    inReplyToMessage: UiInReplyToMessage.resolved(
      messageId: 1.messageId(),
      sender: 1.userId(),
      mimiContent: firstMessageContent,
      mentions: const [],
    ),
    status: UiMessageStatus.read,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 11.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:24:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 2.userId(),
        sent: true,
        edited: false,
        content: firstDeletedMessageContent,
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 12.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:28:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 3.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          topicId: Uint8List(0),
          plainBody: "Bob, wrong chat",
          content: simpleMessage("Bob, wrong chat"),
          attachments: [],
        ),
      ),
    ),
    inReplyToMessage: UiInReplyToMessage.resolved(
      messageId: 11.messageId(),
      sender: 2.userId(),
      mimiContent: firstDeletedMessageContent,
      mentions: const [],
    ),
    status: UiMessageStatus.read,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 13.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:33:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 3.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          topicId: Uint8List(0),
          plainBody: "This is an answer to a message I deleted locally",
          content: simpleMessage(
            "This is an answer to a message I deleted locally",
          ),
          attachments: [],
        ),
      ),
    ),
    inReplyToMessage: const UiInReplyToMessage.notFound(),
    status: UiMessageStatus.read,
    reactions: [],
    mentions: [],
  ),
  // Medium-sized message with three reactions (2+1)
  UiChatMessage(
    id: 14.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-02T00:00:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 2.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          topicId: Uint8List(0),
          plainBody: "I love this app!",
          content: simpleMessage("I love this app!"),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.read,
    reactions: [
      UiReaction(emoji: "🫪", users: [1.userId(), 3.userId()]),
      UiReaction(emoji: "💖", users: [4.userId()]),
    ],
    mentions: [],
  ),
  // Very short message with many reactions, to show the overflow pill
  UiChatMessage(
    id: 15.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-02T00:05:07.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 2.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          topicId: Uint8List(0),
          plainBody: "OK",
          content: simpleMessage("OK"),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.read,
    reactions: [
      UiReaction(emoji: "👍", users: [1.userId()]),
      UiReaction(emoji: "🤯", users: [5.userId()]),
      UiReaction(emoji: "🤨", users: [4.userId()]),
    ],
    mentions: [],
  ),
  // Own message with a long single line (including an unbreakable URL) that
  // must wrap inside the bubble. Guards against the bubble losing its width
  // constraint on desktop, where the hover react affordance wraps it in a Row.
  UiChatMessage(
    id: 16.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-02T00:06:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          topicId: Uint8List(0),
          plainBody:
              'Here is a really long single line without any hard breaks that '
              'has to wrap onto multiple lines inside the bubble instead of '
              'overflowing https://example.com/some/really/long/path/that/keeps/going',
          content: simpleMessage(
            'Here is a really long single line without any hard breaks that '
            'has to wrap onto multiple lines inside the bubble instead of '
            'overflowing https://example.com/some/really/long/path/that/keeps/going',
          ),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.read,
    reactions: [],
    mentions: [],
  ),
];

UiMimiContent mentionMimiContent({
  required String prefix,
  required UiUserId target,
  required String hint,
}) => UiMimiContent(
  topicId: Uint8List(0),
  plainBody: '$prefix$hint',
  content: MessageContent(
    elements: [
      RangedBlockElement(
        start: 0,
        end: 0,
        element: BlockElement_Paragraph([
          RangedInlineElement(
            start: 0,
            end: 0,
            element: InlineElement_Text(prefix),
          ),
          RangedInlineElement(
            start: 0,
            end: 0,
            element: InlineElement.userMention(userId: target, hint: hint),
          ),
        ]),
      ),
    ],
  ),
  attachments: [],
);

final mentionMessages = [
  // Bob mentions Eve (a member): renders a pill with the receiver-local
  // display name, not the sender's hint
  UiChatMessage(
    id: 401.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:00:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 2.userId(),
        sent: true,
        edited: false,
        content: mentionMimiContent(
          prefix: 'Ping ',
          target: 3.userId(),
          hint: '@Eva',
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [3.userId()],
  ),
  // Bob mentions Alice (the local user): renders the self-mention pill
  UiChatMessage(
    id: 402.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:01:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 2.userId(),
        sent: true,
        edited: false,
        content: mentionMimiContent(
          prefix: 'Kudos to ',
          target: 1.userId(),
          hint: '@Alice',
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [1.userId()],
  ),
  // Bob mentions a non-member: renders the hint as plain text
  UiChatMessage(
    id: 403.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:02:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 2.userId(),
        sent: true,
        edited: false,
        content: mentionMimiContent(
          prefix: 'Where is ',
          target: 9.userId(),
          hint: '@Ghost',
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
];

final richContent = UiMimiContent(
  topicId: Uint8List(0),
  plainBody: "This is a message with a link https://example.com",
  content: const MessageContent(
    elements: [
      RangedBlockElement(
        start: 0,
        end: 0,
        element: BlockElement_Paragraph([
          RangedInlineElement(
            start: 0,
            end: 0,
            element: InlineElement_Text("This is a rich content message "),
          ),
          RangedInlineElement(
            start: 0,
            end: 0,
            element: InlineElement_Link(
              destUrl: "https://example.com",
              children: [
                RangedInlineElement(
                  start: 0,
                  end: 0,
                  element: InlineElement_Text("https://example.com"),
                ),
              ],
            ),
          ),
        ]),
      ),
      RangedBlockElement(
        start: 0,
        end: 0,
        element: BlockElement_Quote([
          RangedBlockElement(
            start: 0,
            end: 0,
            element: BlockElement_Paragraph([
              RangedInlineElement(
                start: 0,
                end: 0,
                element: InlineElement_Text("This is a quote "),
              ),
              RangedInlineElement(
                start: 0,
                end: 0,
                element: InlineElement_Link(
                  destUrl: "https://example.com",
                  children: [
                    RangedInlineElement(
                      start: 0,
                      end: 0,
                      element: InlineElement_Text("https://example.com"),
                    ),
                  ],
                ),
              ),
            ]),
          ),
        ]),
      ),
    ],
  ),
  attachments: [],
);

/// A paragraph with an inline code span, followed by a fenced code block, so
/// one image carries monospace at both sizes next to the proportional prose.
final codeBlockContent = UiMimiContent(
  topicId: Uint8List(0),
  plainBody:
      'Call `main` first:\n\n```\nfn main() {\n'
      '    let n = 21;\n    println!("{n}");\n}\n```',
  content: const MessageContent(
    elements: [
      RangedBlockElement(
        start: 0,
        end: 0,
        element: BlockElement_Paragraph([
          RangedInlineElement(
            start: 0,
            end: 0,
            element: InlineElement_Text('Call '),
          ),
          RangedInlineElement(
            start: 0,
            end: 0,
            element: InlineElement_Code('main'),
          ),
          RangedInlineElement(
            start: 0,
            end: 0,
            element: InlineElement_Text(' first:'),
          ),
        ]),
      ),
      RangedBlockElement(
        start: 0,
        end: 0,
        element: BlockElement_CodeBlock([
          RangedCodeBlock(start: 0, end: 0, value: 'fn main() {'),
          RangedCodeBlock(start: 0, end: 0, value: '    let n = 21;'),
          RangedCodeBlock(start: 0, end: 0, value: '    println!("{n}");'),
          RangedCodeBlock(start: 0, end: 0, value: '}'),
        ]),
      ),
    ],
  ),
  attachments: [],
);

final codeBlockMessages = [
  // Plain prose, as the reference the monospace sits next to.
  UiChatMessage(
    id: 30.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:30:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 2.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: 'Have a look at the snippet below.',
          topicId: Uint8List(0),
          content: simpleMessage('Have a look at the snippet below.'),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  // Incoming, so the slab carries `message.otherText`.
  UiChatMessage(
    id: 31.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:31:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 2.userId(),
        sent: true,
        edited: false,
        content: codeBlockContent,
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  // Outgoing, so the same slab carries `message.selfText`.
  UiChatMessage(
    id: 32.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:32:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: codeBlockContent,
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
];

// Opening of The Idiot, Dostoyevsky (Project Gutenberg #2638).
const _idiotIncoming =
    'Towards the end of November, during a thaw, at nine o’clock one morning, '
    'a train on the Warsaw and Petersburg railway was approaching the latter '
    'city at full speed. The morning was so damp and misty that it was only '
    'with great difficulty that the day succeeded in breaking; and it was '
    'impossible to distinguish anything more than a few yards away from the '
    'carriage windows.\n\n'
    'Some of the passengers by this particular train were returning from '
    'abroad; but the third-class carriages were the best filled, chiefly with '
    'insignificant persons of various occupations and degrees, picked up at '
    'the different stations nearer town. All of them seemed weary, and most '
    'of them had sleepy eyes and a shivering expression, while their '
    'complexions generally appeared to have taken on the colour of the fog '
    'outside.\n\n'
    'When day dawned, two passengers in one of the third-class carriages '
    'found themselves opposite each other. Both were young fellows, both were '
    'rather poorly dressed, both had remarkable faces, and both were '
    'evidently anxious to start a conversation. If they had but known why, at '
    'this particular moment, they were both remarkable persons, they would '
    'undoubtedly have wondered at the strange chance which had set them down '
    'opposite to one another in a third-class carriage of the Warsaw Railway '
    'Company.\n\n'
    'One of them was a young fellow of about twenty-seven, not tall, with '
    'black curling hair, and small, grey, fiery eyes. His nose was broad and '
    'flat, and he had high cheek bones; his thin lips were constantly '
    'compressed into an impudent, ironical—it might almost be called a '
    'malicious—smile; but his forehead was high and well formed, and atoned '
    'for a good deal of the ugliness of the lower part of his face. A special '
    'feature of this physiognomy was its death-like pallor, which gave to '
    'the whole man an indescribably emaciated appearance in spite of his hard '
    'look, and at the same time a sort of passionate and suffering '
    'expression which did not harmonize with his impudent, sarcastic smile '
    'and keen, self-satisfied bearing. He wore a large fur—or rather '
    'astrachan—overcoat, which had kept him warm all night, while his '
    'neighbour had been obliged to bear the full severity of a Russian '
    'November night entirely unprepared. His wide sleeveless mantle with a '
    'large cape to it—the sort of cloak one sees upon travellers during the '
    'winter months in Switzerland or North Italy—was by no means adapted to '
    'the long cold journey through Russia, from Eydkuhnen to St. Petersburg.';

const _idiotOutgoing =
    'The wearer of this cloak was a young fellow, also of about twenty-six or '
    'twenty-seven years of age, slightly above the middle height, very fair, '
    'with a thin, pointed and very light coloured beard; his eyes were large '
    'and blue, and had an intent look about them, yet that heavy expression '
    'which some people affirm to be a peculiarity as well as evidence, of an '
    'epileptic subject. His face was decidedly a pleasant one for all that; '
    'refined, but quite colourless, except for the circumstance that at this '
    'moment it was blue with cold. He held a bundle made up of an old faded '
    'silk handkerchief that apparently contained all his travelling wardrobe, '
    'and wore thick shoes and gaiters, his whole appearance being very '
    'un-Russian.\n\n'
    'His black-haired neighbour inspected these peculiarities, having nothing '
    'better to do, and at length remarked, with that rude enjoyment of the '
    'discomforts of others which the common classes so often show:\n\n'
    '“Cold?”\n\n'
    '“Very,” said his neighbour, readily, “and this is a thaw, too. Fancy if '
    'it had been a hard frost! I never thought it would be so cold in the old '
    'country. I’ve grown quite out of the way of it.”\n\n'
    '“What, been abroad, I suppose?”\n\n'
    '“Yes, straight from Switzerland.”\n\n'
    '“Wheugh! my goodness!” The black-haired young fellow whistled, and then '
    'laughed.\n\n'
    'The conversation proceeded. The readiness of the fair-haired young man '
    'in the cloak to answer all his opposite neighbour’s questions was '
    'surprising. He seemed to have no suspicion of any impertinence or '
    'inappropriateness in the fact of such questions being put to him. '
    'Replying to them, he made known to the inquirer that he certainly had '
    'been long absent from Russia, more than four years; that he had been '
    'sent abroad for his health; that he had suffered from some strange '
    'nervous malady—a kind of epilepsy, with convulsive spasms. His '
    'interlocutor burst out laughing several times at his answers; and more '
    'than ever, when to the question, “whether he had been cured?” the '
    'patient replied:';

final longMessages = [
  for (final (id, sender, text) in [
    (30, 2, _idiotIncoming),
    (31, 1, _idiotOutgoing),
  ])
    UiChatMessage(
      id: id.messageId(),
      chatId: chatId,
      timestamp: DateTime.parse('2023-01-01T00:$id:00.000Z'),
      message: UiMessage_Content(
        UiContentMessage(
          sender: sender.userId(),
          sent: true,
          edited: false,
          content: textContent(text),
        ),
      ),
      status: UiMessageStatus.sent,
      reactions: [],
      mentions: [],
    ),
];

final jumboEmojiMessages = [
  // Jumbo: single emoji from other user
  UiChatMessage(
    id: 20.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:10:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 2.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: '😀',
          topicId: Uint8List(0),
          content: simpleMessage('😀'),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  // Jumbo: multiple emoji from self
  UiChatMessage(
    id: 21.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:11:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: '🎉🥳🎊',
          topicId: Uint8List(0),
          content: simpleMessage('🎉🥳🎊'),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  // Not jumbo: emoji + text (should keep bubble)
  UiChatMessage(
    id: 22.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:12:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 2.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: '😀 hello',
          topicId: Uint8List(0),
          content: simpleMessage('😀 hello'),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  // Not jumbo: edited emoji-only (should keep bubble)
  UiChatMessage(
    id: 23.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:13:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: true,
        content: UiMimiContent(
          plainBody: '👍',
          topicId: Uint8List(0),
          content: simpleMessage('👍'),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  // Normal text message for contrast
  UiChatMessage(
    id: 24.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:19:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: 'Nice!',
          topicId: Uint8List(0),
          content: simpleMessage('Nice!'),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
];

final imageAttachment = UiAttachment(
  attachmentId: 2.attachmentId(),
  filename: "image.png",
  size: 10 * 1024 * 1024,
  contentType: 'image/png',
  description: "A woman eating a donut",
  imageMetadata: const UiImageMetadata(
    blurhash: "LEHLk~WB2yk8pyo0adR*.7kCMdnj",
    width: 100,
    height: 50,
  ),
);

final attachmentMessages = [
  UiChatMessage(
    id: 6.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:04:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          topicId: Uint8List(0),
          plainBody: "A File Attachment",
          content: simpleMessage('A File Attachment'),
          attachments: [
            UiAttachment(
              attachmentId: 1.attachmentId(),
              filename: "file.zip",
              contentType: "application/zip",
              size: 1024,
              description: "Failing golden tests",
            ),
          ],
          preview: const [PreviewPart.text('📎')],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 7.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:04:01.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          topicId: Uint8List(0),
          plainBody: "Look what I've got to eat",
          content: simpleMessage("Look what I've got to eat"),
          attachments: [imageAttachment],
          preview: const [PreviewPart.text('🖼️')],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 8.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:10:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          topicId: Uint8List(0),
          attachments: [imageAttachment],
          preview: const [PreviewPart.text('🖼️')],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 9.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:16:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          topicId: Uint8List(0),
          plainBody: "Small image",
          content: simpleMessage("Small image"),
          attachments: [
            imageAttachment.copyWith(
              imageMetadata: imageAttachment.imageMetadata!.copyWith(
                width: 10,
                height: 10,
              ),
            ),
          ],
          preview: const [PreviewPart.text('🖼️')],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
];

UiLinkPreviewImage _linkImage(int id, int width, int height) =>
    UiLinkPreviewImage(
      attachment: UiAttachment(
        attachmentId: id.attachmentId(),
        filename: 'og.png',
        size: 1024,
        contentType: 'image/png',
        imageMetadata: UiImageMetadata(
          blurhash: 'LEHLk~WB2yk8pyo0adR*.7kCMdnj',
          width: width,
          height: height,
        ),
      ),
    );

UiChatMessage _linkMessage(
  int id, {
  required UiUserId sender,
  required String text,
  required UiLinkPreviewCard card,
  UiLinkPreviewImage? image,
  UiInReplyToMessage? inReplyTo,
}) => UiChatMessage(
  id: id.messageId(),
  chatId: chatId,
  timestamp: DateTime.parse('2023-01-01T00:00:00.000Z')
      .add(Duration(minutes: id * 6)),
  message: UiMessage_Content(
    UiContentMessage(
      sender: sender,
      sent: true,
      edited: false,
      content: UiMimiContent(
        topicId: Uint8List(0),
        plainBody: text,
        content: simpleMessage(text),
        attachments: const [],
        linkPreview: UiLinkPreview(card: card, image: image),
      ),
    ),
  ),
  inReplyToMessage: inReplyTo,
  status: UiMessageStatus.sent,
  reactions: [],
  mentions: [],
);

final linkPreviewMessages = [
  _linkMessage(
    30,
    sender: 2.userId(),
    text: 'Have a look https://air.ms/blog/link-previews',
    card: const UiLinkPreviewCard(
      url: 'https://air.ms/blog/link-previews',
      title: 'Link previews in Air',
      description: 'How a card is resolved by the sender and travels inside.',
      kind: UiLinkPreviewKind.default_,
    ),
    image: _linkImage(30, 1200, 630),
  ),
  _linkMessage(
    31,
    sender: 1.userId(),
    text: 'https://example.com',
    card: const UiLinkPreviewCard(
      url: 'https://example.com',
      title: 'Example Domain',
      description: 'This domain is for use in documentation examples.',
      kind: UiLinkPreviewKind.default_,
    ),
    image: _linkImage(31, 200, 200),
  ),
  _linkMessage(
    32,
    sender: 2.userId(),
    text: 'The docs https://example.org/docs',
    card: const UiLinkPreviewCard(
      url: 'https://example.org/docs',
      title: 'Documentation without a picture',
      description: '',
      kind: UiLinkPreviewKind.default_,
    ),
  ),
  _linkMessage(
    33,
    sender: 1.userId(),
    text: 'This one https://example.com',
    card: const UiLinkPreviewCard(
      url: 'https://example.com',
      title: 'Example Domain',
      description: 'This domain is for use in documentation examples.',
      kind: UiLinkPreviewKind.default_,
    ),
    image: _linkImage(33, 200, 200),
    inReplyTo: UiInReplyToMessage.resolved(
      messageId: 31.messageId(),
      sender: 2.userId(),
      mimiContent: textContent('Which link was it?'),
      mentions: const [],
    ),
  ),
];

final replyMessages = [
  // Long reply, short message
  UiChatMessage(
    id: 20.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:10:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 2.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          topicId: Uint8List(0),
          plainBody: "Ok!",
          content: simpleMessage("Ok!"),
          attachments: [],
        ),
      ),
    ),
    inReplyToMessage: UiInReplyToMessage.resolved(
      messageId: 1.messageId(),
      sender: 3.userId(),
      mimiContent: veryLongMimiContent,
      mentions: const [],
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  // Short reply, long message
  UiChatMessage(
    id: 21.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:10:01.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: veryLongMimiContent,
      ),
    ),
    inReplyToMessage: UiInReplyToMessage.resolved(
      messageId: 2.messageId(),
      sender: 2.userId(),
      mimiContent: textContent("Hi!"),
      mentions: const [],
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  // Reply and a single emoji message
  UiChatMessage(
    id: 22.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:10:02.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 2.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          topicId: Uint8List(0),
          plainBody: "👍",
          content: simpleMessage("👍"),
          attachments: [],
        ),
      ),
    ),
    inReplyToMessage: UiInReplyToMessage.resolved(
      messageId: 1.messageId(),
      sender: 3.userId(),
      mimiContent: firstMessageContent,
      mentions: const [],
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  // Reply containing only emoji and some message
  UiChatMessage(
    id: 23.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:10:03.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          topicId: Uint8List(0),
          plainBody: "That was exactly my reaction!",
          content: simpleMessage("That was exactly my reaction!"),
          attachments: [],
        ),
      ),
    ),
    inReplyToMessage: UiInReplyToMessage.resolved(
      messageId: 3.messageId(),
      sender: 2.userId(),
      mimiContent: textContent("🎉🎊✨"),
      mentions: const [],
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
];

// The reader's own devices for the self-chat golden below. The unlinked
// message references a clientId that is not in this list, matching how a
// real client only remembers devices it currently has linked.
final selfChatLinkedDevice = UiLinkedDevice(
  clientId: 40.clientRecordId(),
  name: 'MacBook Pro',
  platform: LinkedDevicePlatform.macos,
  linkedAt: DateTime.parse('2023-01-03T00:00:00.000Z'),
  isThisDevice: false,
);

final selfChatDevices = LinkedDevicesState(
  devices: [
    UiLinkedDevice(
      clientId: 41.clientRecordId(),
      name: 'iPhone',
      platform: LinkedDevicePlatform.ios,
      linkedAt: DateTime.parse('2023-01-01T00:00:00.000Z'),
      isThisDevice: true,
    ),
    selfChatLinkedDevice,
  ],
);

final selfChatMessages = [
  UiChatMessage(
    id: 50.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-03T09:00:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: 'Grocery list: eggs, milk, coffee',
          topicId: Uint8List(0),
          content: simpleMessage('Grocery list: eggs, milk, coffee'),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.read,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 51.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-03T09:05:00.000Z'),
    message: UiMessage_Display(
      UiEventMessage.system(
        UiSystemMessage.deviceLinked(selfChatLinkedDevice.clientId),
      ),
    ),
    status: UiMessageStatus.read,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 52.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-03T09:06:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: 'Nice, syncing across to the laptop now',
          topicId: Uint8List(0),
          content: simpleMessage('Nice, syncing across to the laptop now'),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.read,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 53.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-03T18:00:00.000Z'),
    message: UiMessage_Display(
      // Not in [selfChatDevices] any more, so this exercises the "unknown
      // device" fallback text.
      UiEventMessage.system(
        UiSystemMessage.deviceUnlinked(99.clientRecordId()),
      ),
    ),
    status: UiMessageStatus.read,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 54.messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-03T18:01:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: 'Cleaned up an old device I no longer use',
          topicId: Uint8List(0),
          content: simpleMessage('Cleaned up an old device I no longer use'),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
];

final selfChatDetails = UiChatDetails(
  id: chatId,
  status: const UiChatStatus.active(),
  isApq: false,
  isSelfChat: true,
  chatType: const UiChatType_Group(
    UiChatAttributes(title: 'Notes to self', picture: null),
  ),
  unreadMessages: 0,
  lastUsed: DateTime.parse('2023-01-03T18:01:00.000Z'),
  mutedUntil: null,
  pendingCommitFailed: false,
  resyncFailed: false,
  unreadMentions: 0,
);

UiChatMessage _contactChatRow(int id, String timestamp, UiMessage message) =>
    UiChatMessage(
      id: id.messageId(),
      chatId: chatId,
      timestamp: DateTime.parse(timestamp),
      message: message,
      status: UiMessageStatus.read,
      reactions: [],
      mentions: [],
    );

UiMessage _contactChatText(int sender, String body) => UiMessage_Content(
  UiContentMessage(
    sender: sender.userId(),
    sent: true,
    edited: false,
    content: textContent(body),
  ),
);

final contactVerificationMessages = [
  _contactChatRow(
    60,
    '2023-01-04T09:00:00.000Z',
    _contactChatText(2, 'Can we compare safety codes at lunch?'),
  ),
  _contactChatRow(
    61,
    '2023-01-04T12:30:00.000Z',
    UiMessage_Display(
      UiEventMessage.system(
        UiSystemMessage.contactVerified(contact: 2.userId()),
      ),
    ),
  ),
  _contactChatRow(
    62,
    '2023-01-04T12:31:00.000Z',
    _contactChatText(1, 'Done, the codes match'),
  ),
  _contactChatRow(
    63,
    '2023-01-04T18:00:00.000Z',
    UiMessage_Display(
      UiEventMessage.system(
        UiSystemMessage.contactUnverified(contact: 2.userId()),
      ),
    ),
  ),
  _contactChatRow(
    64,
    '2023-01-04T18:01:00.000Z',
    _contactChatText(1, 'Tapped the switch by accident, will fix it'),
  ),
];

class MockLinkedDevicesCubit extends MockCubit<LinkedDevicesState>
    implements LinkedDevicesCubit {}

MessageCubit createMockMessageCubit({
  required UserCubit userCubit,
  required MessageState initialState,
}) => MockMessageCubit(initialState: initialState);

void main() {
  setUpAll(() {
    registerFallbackValue(0.messageId());
    registerFallbackValue(0.userId());
    registerFallbackValue(0.attachmentId());
  });

  group('MessageListView', () {
    late MockUserCubit userCubit;
    late MockUsersCubit contactsCubit;
    late MockChatDetailsCubit chatDetailsCubit;
    late MockMessageListCubit messageListCubit;
    late MockAttachmentsRepository attachmentsRepository;
    late MockUserSettingsCubit userSettingsCubit;
    late MockLinkedDevicesCubit linkedDevicesCubit;

    setUp(() async {
      userCubit = MockUserCubit();
      contactsCubit = MockUsersCubit();
      chatDetailsCubit = MockChatDetailsCubit();
      messageListCubit = MockMessageListCubit();
      attachmentsRepository = MockAttachmentsRepository();
      userSettingsCubit = MockUserSettingsCubit();
      linkedDevicesCubit = MockLinkedDevicesCubit();

      when(() => userCubit.state).thenReturn(MockUiUser(id: 1));
      when(() => contactsCubit.state)
          .thenReturn(MockUsersState(profiles: userProfiles));
      when(
        () => chatDetailsCubit.markAsRead(
          untilMessageId: any(named: 'untilMessageId'),
          untilTimestamp: any(named: 'untilTimestamp'),
        ),
      ).thenAnswer((_) => Future.value());
      when(() => userSettingsCubit.state).thenReturn(const UserSettings());
    });

    /// [platform] stands in for the host, which decides whether the rows carry
    /// the pointer affordances or the touch ones.
    Widget buildSubject({
      TargetPlatform? platform,
      ScrollToBottomController? scrollToBottomController,
    }) => RepositoryProvider<AttachmentsRepository>.value(
      value: attachmentsRepository,
      child: MultiBlocProvider(
        providers: [
          BlocProvider<UserCubit>.value(value: userCubit),
          BlocProvider<UsersCubit>.value(value: contactsCubit),
          BlocProvider<ChatDetailsCubit>.value(value: chatDetailsCubit),
          BlocProvider<MessageListCubit>.value(value: messageListCubit),
          BlocProvider<UserSettingsCubit>.value(value: userSettingsCubit),
          BlocProvider<LinkedDevicesCubit>.value(value: linkedDevicesCubit),
        ],
        child: Builder(
          builder: (context) {
            return MaterialApp(
              debugShowCheckedModeBanner: false,
              theme: testThemeData(MediaQuery.platformBrightnessOf(context))
                  .copyWith(platform: platform),
              localizationsDelegates: appLocalizationsDelegates,
              home: Scaffold(
                body: MessageListView(
                  createMessageCubit: createMockMessageCubit,
                  scrollToBottomController: scrollToBottomController,
                ),
              ),
            );
          },
        ),
      ),
    );

    group('message stamps', () {
      // The reader is user 1, per the MockUiUser above.
      UiChatMessage stampFixture(
        int id, {
        required int sender,
        bool edited = false,
        UiMessageStatus status = UiMessageStatus.delivered,
      }) => UiChatMessage(
        id: id.messageId(),
        chatId: chatId,
        timestamp: DateTime.parse('2023-01-01T00:0$id:00.000Z'),
        message: UiMessage_Content(
          UiContentMessage(
            sender: sender.userId(),
            sent: true,
            edited: edited,
            content: UiMimiContent(
              plainBody: 'Message $id',
              topicId: Uint8List(0),
              content: simpleMessage('Message $id'),
              attachments: [],
            ),
          ),
        ),
        status: status,
        reactions: [],
        mentions: [],
      );

      // The clock the stamp of message [id] carries. The fixtures are old
      // enough that no stamp is still on its relative tier.
      String stampLabel(int id) {
        const locale = 'en_US';
        return TimeFormats(
          locale: locale,
          timePattern: DateFormat.jm(locale).pattern!,
          datePattern: DateFormat.yMd(locale).pattern!,
        ).clock(DateTime.parse('2023-01-01T00:0$id:00.000Z').toLocal());
      }

      testWidgets('go on the end of the chat', (tester) async {
        // Oldest first, and nobody's own: every row is a group of its own, so
        // a rule keyed on the group boundaries rather than on the end of the
        // chat would stamp them all.
        messageListCubit.setState([
          stampFixture(1, sender: 2),
          stampFixture(2, sender: 3),
          stampFixture(3, sender: 2),
          stampFixture(4, sender: 3),
        ]);

        await tester.pumpWidget(buildSubject());

        expect(find.byType(MessageMeta), findsOneWidget);
        expect(find.text(stampLabel(4)), findsOneWidget);
      });

      testWidgets("go on the reader's own last message too", (tester) async {
        messageListCubit.setState([
          stampFixture(1, sender: 1),
          stampFixture(2, sender: 2),
          stampFixture(3, sender: 1),
          stampFixture(4, sender: 2),
        ]);

        await tester.pumpWidget(buildSubject());

        // The reader's own last message keeps its stamp even though someone has
        // replied since. It reports how far it got rather than when it was
        // sent: the clock belongs to the end of the chat alone.
        expect(find.byType(MessageMeta), findsNWidgets(2));
        expect(find.text('Delivered'), findsOneWidget);
        expect(find.text(stampLabel(3)), findsNothing);
        expect(find.text(stampLabel(4)), findsOneWidget);
      });

      testWidgets('read as clock, glyph and word at the end of the chat', (
        tester,
      ) async {
        messageListCubit.setState([
          stampFixture(1, sender: 2),
          stampFixture(2, sender: 1, status: UiMessageStatus.read),
        ]);

        await tester.pumpWidget(buildSubject());

        // Own and newest at once, so the row carries all three: the reader's
        // own last word is also the end of the chat.
        expect(find.byType(MessageMeta), findsOneWidget);
        expect(find.text(stampLabel(2)), findsOneWidget);
        expect(find.text('Read'), findsOneWidget);
      });

      testWidgets('mark an edited message wherever it sits, without a time', (
        tester,
      ) async {
        messageListCubit.setState([
          stampFixture(1, sender: 2),
          stampFixture(2, sender: 3, edited: true),
          stampFixture(3, sender: 2),
          stampFixture(4, sender: 3),
        ]);

        await tester.pumpWidget(buildSubject());

        // The edited message, and the end of the chat.
        expect(find.byType(MessageMeta), findsNWidgets(2));
        // The marker is the reader's business; when the edit happened is not.
        expect(find.text('Edited'), findsOneWidget);
        expect(find.text(stampLabel(2)), findsNothing);
      });

      testWidgets('report a send that failed, without a time', (tester) async {
        messageListCubit.setState([
          stampFixture(1, sender: 1, status: UiMessageStatus.error),
          stampFixture(2, sender: 1),
          stampFixture(3, sender: 2),
        ]);

        await tester.pumpWidget(buildSubject());

        // The failed send, the reader's own last message, and the end of the
        // chat.
        expect(find.byType(MessageMeta), findsNWidgets(3));
        expect(find.text('Failed to send'), findsOneWidget);
        expect(find.text(stampLabel(1)), findsNothing);
      });

      testWidgets('report sent only on the last of a run', (tester) async {
        messageListCubit.setState([
          stampFixture(1, sender: 1, status: UiMessageStatus.sent),
          stampFixture(2, sender: 1, status: UiMessageStatus.sent),
          stampFixture(3, sender: 2),
        ]);

        await tester.pumpWidget(buildSubject());

        // Only the reader's own last message and the end of the chat.
        expect(find.byType(MessageMeta), findsNWidgets(2));
        expect(find.text('Sent'), findsOneWidget);
      });

      testWidgets('keep the stamp height whatever the status', (tester) async {
        final heights = <double>[];
        for (final status in [
          UiMessageStatus.sending,
          UiMessageStatus.sent,
          UiMessageStatus.delivered,
          UiMessageStatus.read,
          UiMessageStatus.error,
        ]) {
          messageListCubit.setState([
            stampFixture(1, sender: 2),
            stampFixture(2, sender: 1, status: status),
          ]);
          await tester.pumpWidget(buildSubject());
          heights.add(tester.getSize(find.byType(MessageMeta)).height);
          // Past the in-flight delay, once the spinner shows.
          await tester.pump(const Duration(seconds: 3));
          heights.add(tester.getSize(find.byType(MessageMeta)).height);
        }

        expect(heights.toSet(), hasLength(1));
      });

      testWidgets('leave an edit halfway up the history unreported', (
        tester,
      ) async {
        // Editing puts a message back to sent, however long ago the original
        // arrived. Message 1 is neither the end of the chat nor the reader's
        // own last, so the edit is all it has to report.
        messageListCubit.setState([
          stampFixture(
            1,
            sender: 1,
            edited: true,
            status: UiMessageStatus.sent,
          ),
          stampFixture(2, sender: 1),
          stampFixture(3, sender: 2),
        ]);

        await tester.pumpWidget(buildSubject());

        expect(find.byType(MessageMeta), findsNWidgets(3));
        expect(find.text('Edited'), findsOneWidget);
        expect(find.text('Sent'), findsNothing);
      });

      testWidgets('report an edit that failed to go out', (tester) async {
        // A failed edit is the reader's business wherever it sits: the message
        // on screen is not the one the chat has.
        messageListCubit.setState([
          stampFixture(
            1,
            sender: 1,
            edited: true,
            status: UiMessageStatus.error,
          ),
          stampFixture(2, sender: 1),
          stampFixture(3, sender: 2),
        ]);

        await tester.pumpWidget(buildSubject());

        expect(find.text('Edited'), findsOneWidget);
        expect(find.text('Failed to send'), findsOneWidget);
      });

      testWidgets('leave a send that landed with someone alone', (
        tester,
      ) async {
        messageListCubit.setState([
          stampFixture(1, sender: 1, status: UiMessageStatus.delivered),
          stampFixture(2, sender: 1),
          stampFixture(3, sender: 2),
        ]);

        await tester.pumpWidget(buildSubject());

        // Only the reader's own last message and the end of the chat.
        expect(find.byType(MessageMeta), findsNWidgets(2));
        expect(find.text(stampLabel(1)), findsNothing);
      });

      testWidgets('are reachable on hover, beside the bubble and not on it', (
        tester,
      ) async {
        messageListCubit.setState([
          stampFixture(1, sender: 1),
          stampFixture(2, sender: 2),
          stampFixture(3, sender: 1),
          stampFixture(4, sender: 2),
        ]);

        await tester.pumpWidget(buildSubject(platform: TargetPlatform.macOS));

        // Message 2 is not the end of the chat, so it carries no stamp of its
        // own and the pointer is the only way to its time.
        //
        // The clock alone, as under a bubble: the pointer reveals the same
        // stamp the meta row would have carried, never a day beside it.
        final label = stampLabel(2);
        final body = find.text('Message 2', findRichText: true);

        final pointer = await tester.createGesture(kind: .mouse);
        await pointer.addPointer(location: Offset.zero);
        addTearDown(pointer.removePointer);
        await pointer.moveTo(tester.getCenter(body));
        await tester.pump();

        // It waits out the hover delay, so skimming the conversation raises
        // nothing.
        expect(find.text(label), findsNothing);
        final bubbleBefore = tester.getRect(body);
        await tester.pump(const Duration(milliseconds: 700));
        expect(find.text(label), findsOneWidget);

        // An incoming row keeps its affordances to the right of the bubble, and
        // the time joins them there rather than covering the message.
        expect(
          tester.getRect(find.text(label)).left,
          greaterThan(bubbleBefore.right),
        );
        // The label rides in the row without taking any of it: the bubble sits
        // exactly where it did before the pointer arrived.
        expect(tester.getRect(body), bubbleBefore);
      });

      testWidgets('are reachable on hover on a row that takes no actions', (
        tester,
      ) async {
        // A failed send takes neither a reply nor a reaction, so the hover
        // buttons drop out of the row. The pointer is still the only way to
        // its time, so the label has to come up without them.
        messageListCubit.setState([
          stampFixture(1, sender: 1, status: UiMessageStatus.error),
          stampFixture(2, sender: 1),
          stampFixture(3, sender: 2),
        ]);

        await tester.pumpWidget(buildSubject(platform: TargetPlatform.macOS));

        final label = stampLabel(1);
        expect(find.text(label), findsNothing);

        final pointer = await tester.createGesture(kind: .mouse);
        await pointer.addPointer(location: Offset.zero);
        addTearDown(pointer.removePointer);
        await pointer.moveTo(
          tester.getCenter(find.text('Message 1', findRichText: true)),
        );
        await tester.pump();
        await tester.pump(const Duration(milliseconds: 700));

        expect(find.text(label), findsOneWidget);
      });

      testWidgets('are withheld while newer messages remain unloaded', (
        tester,
      ) async {
        // Jumped into the middle of a history: neither the newest row on screen
        // nor the reader's own newest is the last of its kind in the chat.
        messageListCubit.setState([
          stampFixture(1, sender: 1),
          stampFixture(2, sender: 2),
        ], hasNewer: true);

        await tester.pumpWidget(buildSubject());

        expect(find.byType(MessageMeta), findsNothing);
      });
    });

    testWidgets('renders correctly when empty', (tester) async {
      messageListCubit.setState(const []);

      await tester.pumpWidget(buildSubject());

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_empty.png'),
      );
    });

    testWidgets('renders correctly', (tester) async {
      tester.view.physicalSize = highTestSize;
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      messageListCubit.setState(messages);

      await tester.pumpWidget(buildSubject());

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list.png'),
      );
    });

    for (final (brightness, suffix) in [
      (Brightness.light, ''),
      (Brightness.dark, ' (dark mode)'),
    ]) {
      testWidgets('renders mentions correctly$suffix', (tester) async {
        tester.view.physicalSize = const Size(1080, 2400);
        addTearDown(() {
          tester.view.resetPhysicalSize();
        });
        tester.platformDispatcher.platformBrightnessTestValue = brightness;
        addTearDown(tester.platformDispatcher.clearPlatformBrightnessTestValue);

        messageListCubit.setState(mentionMessages);

        await tester.pumpWidget(buildSubject());

        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile(
            brightness == .dark
                ? 'goldens/message_list_mentions_dark_mode.png'
                : 'goldens/message_list_mentions.png',
          ),
        );
      });
    }

    testWidgets('shows the click cursor over a mention on desktop', (
      tester,
    ) async {
      messageListCubit.setState([mentionMessages[0]]);

      await tester.pumpWidget(buildSubject(platform: TargetPlatform.macOS));

      final pointer = await tester.createGesture(kind: .mouse, pointer: 1);
      await pointer.addPointer(
        location: tester.getCenter(find.byType(UserMentionPill)),
      );
      addTearDown(pointer.removePointer);
      await tester.pump();

      expect(
        RendererBinding.instance.mouseTracker.debugDeviceActiveCursor(1),
        SystemMouseCursors.click,
      );
    });

    testWidgets('renders correctly (dark mode)', (tester) async {
      tester.view.physicalSize = highTestSize;
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      messageListCubit.setState(messages);

      tester.platformDispatcher.platformBrightnessTestValue = .dark;
      addTearDown(() {
        tester.platformDispatcher.clearPlatformBrightnessTestValue();
      });

      await tester.pumpWidget(buildSubject());

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_dark_mode.png'),
      );
    });

    testWidgets('renders correctly with attachments', (tester) async {
      tester.view.physicalSize = const Size(1080, 2400);
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      messageListCubit.setState(attachmentMessages);
      when(
        () => attachmentsRepository.isAttachmentAnimated(
          attachmentId: any(named: 'attachmentId'),
          retryDownloadIfFailed: any(named: 'retryDownloadIfFailed'),
        ),
      ).thenAnswer((_) async => Future.any([]));
      when(
        () => attachmentsRepository.statusStream(
          attachmentId: any(named: 'attachmentId'),
        ),
      ).thenAnswer((_) => Stream.value(const UiAttachmentStatus.completed()));

      await tester.pumpWidget(buildSubject());

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_attachments.png'),
      );
    });

    testWidgets('renders correctly with link previews', (tester) async {
      tester.view.physicalSize = const Size(1080, 4000);
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      messageListCubit.setState(linkPreviewMessages);
      when(
        () => attachmentsRepository.isAttachmentAnimated(
          attachmentId: any(named: 'attachmentId'),
          retryDownloadIfFailed: any(named: 'retryDownloadIfFailed'),
        ),
      ).thenAnswer((_) async => Future.any([]));
      when(
        () => attachmentsRepository.statusStream(
          attachmentId: any(named: 'attachmentId'),
        ),
      ).thenAnswer((_) => Stream.value(const UiAttachmentStatus.completed()));

      await tester.pumpWidget(buildSubject());

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_link_previews.png'),
      );
    });

    testWidgets('renders correctly with blocked messages', (tester) async {
      tester.view.physicalSize = highTestSize;
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      final messageWithBobBlocked = [
        for (final message in messages)
          switch (message.message) {
            UiMessage_Content(field0: final content)
                when content.sender == 2.userId() =>
              message.copyWith(status: UiMessageStatus.hidden),
            _ => message,
          },
      ];
      messageListCubit.setState(messageWithBobBlocked);

      await tester.pumpWidget(buildSubject());

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_blocked.png'),
      );
    });

    testWidgets('renders correctly with blocked messages in contact chat', (
      tester,
    ) async {
      tester.view.physicalSize = highTestSize;
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      final messageWithBobBlocked = [
        for (final message in messages) ...[
          if (message.sender == 1.userId()) message,
          if (message.sender == 2.userId())
            message.copyWith(status: UiMessageStatus.hidden),
        ],
      ];
      messageListCubit.setState(messageWithBobBlocked, isConnectionChat: true);

      await tester.pumpWidget(buildSubject());

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_blocked_contact_chat.png'),
      );
    });

    testWidgets('renders jumbo emoji without bubble', (tester) async {
      tester.view.physicalSize = const Size(1080, 1350);
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      messageListCubit.setState(jumboEmojiMessages);

      await tester.pumpWidget(buildSubject());

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_jumbo_emoji.png'),
      );
    });

    testWidgets('collapses long messages behind show more', (tester) async {
      tester.view.physicalSize = const Size(1080, 1800);
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      messageListCubit.setState(longMessages);

      await tester.pumpWidget(buildSubject());

      expect(find.text('Show more').hitTestable(), findsNWidgets(2));
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_long_collapsed_mobile.png'),
      );
    });

    testWidgets('collapses long messages behind show more on desktop', (
      tester,
    ) async {
      tester.view.physicalSize = const Size(2400, 1800);
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      messageListCubit.setState(longMessages);

      await tester.pumpWidget(buildSubject());

      expect(find.text('Show more').hitTestable(), findsNWidgets(2));
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_long_collapsed_desktop.png'),
      );
    }, variant: desktopPlatform);

    testWidgets('renders a code block next to prose', (tester) async {
      tester.view.physicalSize = const Size(1080, 1500);
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      messageListCubit.setState(codeBlockMessages);

      await tester.pumpWidget(buildSubject());

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_code_block.png'),
      );
    });

    testWidgets('renders correctly with disabled read receipts', (
      tester,
    ) async {
      tester.view.physicalSize = highTestSize;
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      messageListCubit.setState(messages);
      when(() => userSettingsCubit.state)
          .thenReturn(const UserSettings(readReceipts: false));

      await tester.pumpWidget(buildSubject());

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_disabled_read_receipts.png'),
      );
    });

    testWidgets('renders correctly for a multi-device self-chat', (
      tester,
    ) async {
      tester.view.physicalSize = const Size(1080, 1500);
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      when(() => chatDetailsCubit.state)
          .thenReturn(ChatDetailsState(chat: selfChatDetails, members: []));
      when(() => linkedDevicesCubit.state).thenReturn(selfChatDevices);
      messageListCubit.setState(selfChatMessages);

      await tester.pumpWidget(buildSubject());

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_self_chat_devices.png'),
      );
    });

    testWidgets('renders contact verification changes', (tester) async {
      tester.view.physicalSize = const Size(1080, 1500);
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      when(() => chatDetailsCubit.state).thenReturn(
        ChatDetailsState(chat: chats[0], members: [1.userId(), 2.userId()]),
      );
      messageListCubit.setState(
        contactVerificationMessages,
        isConnectionChat: true,
      );

      await tester.pumpWidget(buildSubject());

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_contact_verification.png'),
      );
    });

    testWidgets('renders unread divider', (tester) async {
      tester.view.physicalSize = const Size(1080, 2400);
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      // Use a small subset so the golden stays compact. The divider lands at
      // index 2, mid-group for Eve, and has to break the group in two.
      messageListCubit.setState(messages.take(6).toList(), firstUnreadIndex: 2);

      await tester.pumpWidget(buildSubject());

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_unread_divider.png'),
      );
    });

    testWidgets('scrollToMessage loads and reaches an unloaded target', (
      tester,
    ) async {
      // Small viewport so most messages are off-screen.
      tester.view.physicalSize = const Size(400, 600);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(() {
        tester.view.resetPhysicalSize();
        tester.view.resetDevicePixelRatio();
      });

      final manyMessages = List.generate(30, (i) {
        return UiChatMessage(
          id: (200 + i).messageId(),
          chatId: chatId,
          timestamp: DateTime(2023, 1, 1, 0, i),
          message: UiMessage_Content(
            UiContentMessage(
              sender: 2.userId(),
              sent: true,
              edited: false,
              content: UiMimiContent(
                plainBody: 'Message number $i',
                topicId: Uint8List(0),
                content: simpleMessage('Message number $i'),
                attachments: [],
              ),
            ),
          ),
          status: UiMessageStatus.sent,
          reactions: [],
          mentions: [],
        );
      });

      final targetMessage = UiChatMessage(
        id: 999.messageId(),
        chatId: chatId,
        timestamp: DateTime(2023, 1, 1, 2, 0),
        message: UiMessage_Content(
          UiContentMessage(
            sender: 2.userId(),
            sent: true,
            edited: false,
            content: UiMimiContent(
              plainBody: 'Loaded around target',
              topicId: Uint8List(0),
              content: simpleMessage('Loaded around target'),
              attachments: [],
            ),
          ),
        ),
        status: UiMessageStatus.sent,
        reactions: [],
        mentions: [],
      );

      MessageId? requestedMessageId;
      messageListCubit = MockMessageListCubit(
        initialMessages: manyMessages,
        onJumpToMessage: (messageId) async {
          requestedMessageId = messageId;
          messageListCubit.setState([...manyMessages, targetMessage]);
        },
      );

      await tester.pumpWidget(buildSubject());

      messageListCubit.emitCommand(
        MessageListCommand.scrollToId(messageId: targetMessage.id),
      );
      await tester.pump();

      // Pump enough frames for the iterative scroll to converge.
      for (var i = 0; i < 15; i++) {
        await tester.pump(const Duration(milliseconds: 50));
      }

      expect(requestedMessageId, targetMessage.id);
      expect(find.text('Loaded around target'), findsOneWidget);
    });

    testWidgets('marks the current visible message as read while scrolling', (
      tester,
    ) async {
      tester.view.physicalSize = const Size(400, 600);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(() {
        tester.view.resetPhysicalSize();
        tester.view.resetDevicePixelRatio();
      });

      final manyMessages = List.generate(30, (i) {
        return UiChatMessage(
          id: (400 + i).messageId(),
          chatId: chatId,
          timestamp: DateTime(2023, 1, 1, 0, i),
          message: UiMessage_Content(
            UiContentMessage(
              sender: 2.userId(),
              sent: true,
              edited: false,
              content: UiMimiContent(
                plainBody: 'Read marker message $i',
                topicId: Uint8List(0),
                content: simpleMessage('Read marker message $i'),
                attachments: [],
              ),
            ),
          ),
          status: UiMessageStatus.sent,
          reactions: [],
          mentions: [],
        );
      });

      messageListCubit.setState(manyMessages);

      await tester.pumpWidget(buildSubject());
      await tester.pump();

      reset(chatDetailsCubit);
      when(
        () => chatDetailsCubit.markAsRead(
          untilMessageId: any(named: 'untilMessageId'),
          untilTimestamp: any(named: 'untilTimestamp'),
        ),
      ).thenAnswer((_) => Future.value());

      tester
          .state<ScrollableState>(find.byType(Scrollable))
          .position
          .jumpTo(250);
      await tester.pump();

      verify(
        () => chatDetailsCubit.markAsRead(
          untilMessageId: any(named: 'untilMessageId'),
          untilTimestamp: any(named: 'untilTimestamp'),
        ),
      ).called(1);
    });

    testWidgets(
      'lands on the first unread message and marks only what is visible with '
      'a large unread count',
      (tester) async {
        tester.view.physicalSize = const Size(400, 600);
        tester.view.devicePixelRatio = 1.0;
        addTearDown(() {
          tester.view.resetPhysicalSize();
          tester.view.resetDevicePixelRatio();
        });

        // Spaced far enough apart that each message keeps its own row height,
        // so the jump lands where the viewport arithmetic below expects it.
        UiChatMessage mk(int i) => UiChatMessage(
          id: (1000 + i).messageId(),
          chatId: chatId,
          timestamp: DateTime(2023, 1, 1, 0, i * 6),
          message: UiMessage_Content(
            UiContentMessage(
              sender: 2.userId(),
              sent: true,
              edited: false,
              content: UiMimiContent(
                plainBody: 'M$i',
                topicId: Uint8List(0),
                content: simpleMessage('M$i'),
                attachments: [],
              ),
            ),
          ),
          status: UiMessageStatus.sent,
          reactions: [],
          mentions: [],
        );

        final all = List.generate(80, mk);
        int indexOf(MessageId id) => all.indexWhere((m) => m.id == id);

        final initialWindow = all.sublist(0, 50);
        messageListCubit = MockMessageListCubit(
          onLoadNewer: () async =>
              messageListCubit.appendNewer(all.sublist(50), hasNewer: false),
        );

        final marked = <MessageId>[];
        when(
          () => chatDetailsCubit.markAsRead(
            untilMessageId: any(named: 'untilMessageId'),
            untilTimestamp: any(named: 'untilTimestamp'),
          ),
        ).thenAnswer((inv) {
          marked.add(inv.namedArguments[#untilMessageId] as MessageId);
          return Future.value();
        });

        await tester.pumpWidget(buildSubject());
        messageListCubit.setState(
          initialWindow,
          firstUnreadIndex: 10,
          hasNewer: true,
          revision: 1,
        );
        // Let the jump run and settle.
        for (var i = 0; i < 20; i++) {
          await tester.pump(const Duration(milliseconds: 50));
        }

        expect(find.text('M10'), findsOneWidget);

        expect(marked, isNotEmpty);
        for (final id in marked) {
          expect(
            indexOf(id),
            allOf(greaterThanOrEqualTo(10), lessThan(25)),
            reason:
                'marked $id (index ${indexOf(id)}) outside the visible '
                'first-unread region',
          );
        }
      },
    );

    testWidgets(
      'does not mark unseen newer messages as read when opening an unread chat',
      (tester) async {
        tester.view.physicalSize = const Size(400, 600);
        tester.view.devicePixelRatio = 1.0;
        addTearDown(() {
          tester.view.resetPhysicalSize();
          tester.view.resetDevicePixelRatio();
        });

        final manyMessages = List.generate(30, (i) {
          return UiChatMessage(
            id: (500 + i).messageId(),
            chatId: chatId,
            timestamp: DateTime(2023, 1, 1, 0, i),
            message: UiMessage_Content(
              UiContentMessage(
                sender: 2.userId(),
                sent: true,
                edited: false,
                content: UiMimiContent(
                  plainBody: 'Unread open message $i',
                  topicId: Uint8List(0),
                  content: simpleMessage('Unread open message $i'),
                  attachments: [],
                ),
              ),
            ),
            status: UiMessageStatus.sent,
            reactions: [],
            mentions: [],
          );
        });

        messageListCubit.setState(manyMessages, firstUnreadIndex: 15);

        await tester.pumpWidget(buildSubject());
        for (var i = 0; i < 15; i++) {
          await tester.pump(const Duration(milliseconds: 50));
        }

        verifyNever(
          () => chatDetailsCubit.markAsRead(
            untilMessageId: manyMessages.last.id,
            untilTimestamp: any(named: 'untilTimestamp'),
          ),
        );
        verify(
          () => chatDetailsCubit.markAsRead(
            untilMessageId: any(named: 'untilMessageId'),
            untilTimestamp: any(named: 'untilTimestamp'),
          ),
        ).called(greaterThanOrEqualTo(1));
      },
    );

    testWidgets('marks messages that arrived in the background as read on '
        'returning to the foreground', (tester) async {
      final messages = List.generate(3, (i) {
        return UiChatMessage(
          id: (700 + i).messageId(),
          chatId: chatId,
          timestamp: DateTime(2023, 1, 1, 0, i),
          message: UiMessage_Content(
            UiContentMessage(
              sender: 2.userId(),
              sent: true,
              edited: false,
              content: UiMimiContent(
                plainBody: 'Background message $i',
                topicId: Uint8List(0),
                content: simpleMessage('Background message $i'),
                attachments: [],
              ),
            ),
          ),
          status: UiMessageStatus.sent,
          reactions: [],
          mentions: [],
        );
      });

      userCubit.appStateNotifier.value = AppState.desktopBackground;
      messageListCubit.setState(messages);

      await tester.pumpWidget(buildSubject());
      await tester.pump();

      verifyNever(
        () => chatDetailsCubit.markAsRead(
          untilMessageId: any(named: 'untilMessageId'),
          untilTimestamp: any(named: 'untilTimestamp'),
        ),
      );

      userCubit.appStateNotifier.value = AppState.foreground;
      await tester.pump();

      verify(
        () => chatDetailsCubit.markAsRead(
          untilMessageId: messages.last.id,
          untilTimestamp: any(named: 'untilTimestamp'),
        ),
      ).called(1);
    });

    testWidgets('renders correctly with replies of various sizes', (
      tester,
    ) async {
      tester.view.physicalSize = const Size(1080, 3000);
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      messageListCubit.setState(replyMessages);

      await tester.pumpWidget(buildSubject());

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_with_replies.png'),
      );
    });

    testWidgets('opens the who-reacted sheet when tapping a reaction chip', (
      tester,
    ) async {
      tester.view.physicalSize = highTestSize;
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      // The chip emoji is a painted glyph, not a Text, find it via semantics.
      // The handle must be disposed before the end of the test body: an
      // addTearDown callback runs too late for the framework's leak check.
      final semantics = tester.ensureSemantics();

      messageListCubit.setState(messages);

      await tester.pumpWidget(buildSubject());

      // The chip merges the emoji and the reaction count ("🫪\n2") into one
      // semantics node, so match on the emoji rather than the whole label.
      await tester.tap(find.bySemanticsLabel(RegExp('🫪')));
      semantics.dispose();
      await tester.pump(kDoubleTapTimeout);
      await tester.pumpAndSettle();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_who_reacted_sheet.png'),
      );
    });

    testWidgets('double-click selects a word on desktop', (tester) async {
      // A 1.0 ratio makes the whole list fit, so the target message is
      // always built and on screen regardless of the viewport anchor.
      tester.view.physicalSize = highTestSize;
      tester.view.devicePixelRatio = 1.0;
      addTearDown(() {
        tester.view.resetPhysicalSize();
        tester.view.resetDevicePixelRatio();
      });

      messageListCubit.setState(messages);

      await tester.pumpWidget(buildSubject());

      final target = find.textContaining('This is a delivered message');
      expect(
        find.ancestor(of: target, matching: find.byType(SelectableRegion)),
        findsOne,
      );
      final paragraph = tester.renderObject<RenderParagraph>(
        find.descendant(of: target, matching: find.byType(RichText)),
      );
      // The tile can be built but laid out below the fold, where taps
      // land on nothing.
      await tester.ensureVisible(target);
      await tester.pumpAndSettle();
      final center = tester.getCenter(target);

      final gesture = await tester.startGesture(center, kind: .mouse);
      addTearDown(gesture.removePointer);
      await tester.pump();
      await gesture.up();
      await tester.pump(const Duration(milliseconds: 50));
      await gesture.down(center);
      await tester.pump();
      await gesture.up();
      await tester.pump(kDoubleTapTimeout);
      await tester.pumpAndSettle();

      // A double-tap recognizer on the bubble would win the gesture arena
      // and swallow the second click, leaving no word selection.
      expect(paragraph.selections, hasLength(1));
      expect(paragraph.selections.single.isCollapsed, isFalse);
      expect(find.byType(ReactionBar), findsNothing);
    }, variant: TargetPlatformVariant.only(TargetPlatform.macOS));

    group('on send', () {
      const tallComposer = 120.0;
      const shortComposer = 48.0;

      UiChatMessage textMessage(int id, String text, {int sender = 2}) =>
          UiChatMessage(
            id: id.messageId(),
            chatId: chatId,
            timestamp: DateTime(2023, 1, 1, 0, id),
            message: UiMessage_Content(
              UiContentMessage(
                sender: sender.userId(),
                sent: true,
                edited: false,
                content: UiMimiContent(
                  plainBody: text,
                  topicId: Uint8List(0),
                  content: simpleMessage(text),
                  attachments: [],
                ),
              ),
            ),
            status: UiMessageStatus.sent,
            reactions: [],
            mentions: [],
          );

      final history = [
        for (var i = 0; i < 20; i++) textMessage(300 + i, 'Message number $i'),
      ];
      // Not the newest row, which loses its stamp to the sent one.
      final settled = find.text('Message number 15');
      final sent = textMessage(400, 'Just sent', sender: 1);

      late ScrollToBottomController controller;

      Future<void> pumpChat(WidgetTester tester) async {
        tester.view.physicalSize = const Size(400, 600);
        tester.view.devicePixelRatio = 1.0;
        addTearDown(() {
          tester.view.resetPhysicalSize();
          tester.view.resetDevicePixelRatio();
        });
        controller = ScrollToBottomController();
        addTearDown(controller.dispose);
        controller.composerHeight.value = tallComposer;
        messageListCubit = MockMessageListCubit(initialMessages: history);
        await tester.pumpWidget(
          buildSubject(scrollToBottomController: controller),
        );
        await tester.pumpAndSettle();
      }

      /// Pumps frames until settled and returns the bottom edge of [finder]
      /// in each.
      Future<List<double>> trackBottom(
        WidgetTester tester,
        Finder finder,
      ) async {
        final bottoms = <double>[];
        for (var i = 0; i < 40; i++) {
          await tester.pump(const Duration(milliseconds: 16));
          bottoms.add(tester.getBottomLeft(finder).dy);
        }
        return bottoms;
      }

      testWidgets('keeps the list from sinking when the composer shrinks', (
        tester,
      ) async {
        await pumpChat(tester);
        final before = tester.getBottomLeft(settled).dy;

        // What the composer does on send.
        controller.sending.value = true;
        controller.composerHeight.value = shortComposer;
        await tester.pump();
        final held = tester.getBottomLeft(settled).dy;

        messageListCubit.appendNewer([sent], isIncoming: true);
        final bottoms = [before, held, ...await trackBottom(tester, settled)];

        // The freed space can exceed the new row, so the list may settle
        // lower, but it must not dip below its rest and bounce back up.
        for (var i = 1; i < bottoms.length; i++) {
          expect(
            bottoms[i],
            lessThanOrEqualTo(bottoms.last + 1),
            reason: 'frame $i of $bottoms',
          );
        }
        expect(controller.sending.value, isFalse);
      });

      testWidgets('eases the list down when the send returns without a row', (
        tester,
      ) async {
        await pumpChat(tester);
        final before = tester.getBottomLeft(settled).dy;

        controller.sending.value = true;
        controller.composerHeight.value = shortComposer;
        await tester.pump();
        expect(tester.getBottomLeft(settled).dy, moreOrLessEquals(before));

        controller.sending.value = false;
        final bottoms = await trackBottom(tester, settled);

        const freed = tallComposer - shortComposer;
        expect(bottoms.first, lessThan(before + freed));
        expect(bottoms.last, moreOrLessEquals(before + freed));
        for (var i = 1; i < bottoms.length; i++) {
          expect(bottoms[i], greaterThanOrEqualTo(bottoms[i - 1] - 0.5));
        }
      });

      testWidgets('follows a growing composer at once', (tester) async {
        await pumpChat(tester);
        final before = tester.getBottomLeft(settled).dy;

        controller.composerHeight.value = tallComposer + 40;
        await tester.pump();

        expect(tester.getBottomLeft(settled).dy, moreOrLessEquals(before - 40));
      });
    });

    group('without messages', () {
      final emptyLabel = find.text('No messages in this chat');

      testWidgets('says so once the chat loaded', (tester) async {
        messageListCubit.setState(const [], revision: 1);

        await tester.pumpWidget(buildSubject());

        expect(emptyLabel, findsOneWidget);
      });

      testWidgets('says nothing before the first load', (tester) async {
        messageListCubit.setState(const []);

        await tester.pumpWidget(buildSubject());

        expect(emptyLabel, findsNothing);
      });

      testWidgets('says nothing while older messages are not loaded', (
        tester,
      ) async {
        messageListCubit.setState(const [], revision: 1, hasOlder: true);

        await tester.pumpWidget(buildSubject());

        expect(emptyLabel, findsNothing);
      });

      testWidgets('says nothing while the chat has messages', (tester) async {
        messageListCubit.setState(messages, revision: 1);

        await tester.pumpWidget(buildSubject());

        expect(emptyLabel, findsNothing);
      });
    });
  });
}
