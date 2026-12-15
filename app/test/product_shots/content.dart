// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:io';
import 'dart:typed_data';

import 'package:air/core/api/markdown.dart';
import 'package:air/core/core.dart';
import 'package:air/l10n/language_options.dart';
import 'package:crypto/crypto.dart';
import 'package:flutter/widgets.dart';
import 'package:path/path.dart' as p;
import 'package:uuid/uuid.dart';
import 'package:yaml/yaml.dart';

import '../helpers.dart';

const ownIdx = 1;
final ownId = ownIdx.userId();

/// Reference time every message/chat timestamp in the fabricated content is
/// computed relative to. Fixed rather than [DateTime.now] so labels like
/// "Yesterday" or "5m" render the same on every run instead of drifting with
/// the wall clock -- install `AppClock.fixed(contentNow, ...)` wherever this
/// content is pumped, so live labels agree with it.
final contentNow = DateTime(2026, 9, 16, 19, 53);

/// Override with `--dart-define=CONTENT_YAML_PATH=path/to/other.yaml`. May be
/// absolute (e.g. for a content set that lives outside this repo checkout).
const _contentYamlPath = String.fromEnvironment(
  'CONTENT_YAML_PATH',
  defaultValue: 'test/product_shots/content.yaml',
);

/// Override with `--dart-define=IMAGES_DIR=path/to/dir`. May be absolute.
/// Takes precedence over `content.yaml`'s `images`.
///
/// A photo missing from the images directory is loaded from
/// [_fallbackImagesDir].
const _imagesDirOverride = String.fromEnvironment('IMAGES_DIR');

final _content = _Content.load();

/// The locale the app is rendered in, from `content.yaml`'s `locale`.
final contentLocale = _content.locale;

const _fallbackImagesDir = 'test/assets/images';

/// The marketing headline of [shot] (a golden prefix such as `chat_list`),
/// from `content.yaml`'s `shots`. `**...**` marks bold runs.
String shotTitle(String shot) => _content.shotField(shot, 'title');

final userProfiles = _content.userProfiles;
final chats = _content.chats;

final _privateChatKey = _content.shotChatKey('private_chat');
final privateChat = _content.chat(_privateChatKey);
final privateChatMembers = _content.members(_privateChatKey);
final privateChatMessages = _content.transcript(_privateChatKey);
final privateChatAttachmentImages = _content.attachmentImages(_privateChatKey);

final _groupChatKey = _content.shotChatKey('group_chat');
final groupChat = _content.chat(_groupChatKey);
final groupChatMembers = _content.members(_groupChatKey);
final groupChatMessages = _content.transcript(_groupChatKey);
final groupChatAttachmentImages = _content.attachmentImages(_groupChatKey);

/// The chat the desktop chat list shot opens beside the list.
final _chatListChatKey = _content.shotChatKey('chat_list');
final chatListChat = _content.chat(_chatListChatKey);
final chatListChatMembers = _content.members(_chatListChatKey);
final chatListChatMessages = _content.transcript(_chatListChatKey);
final chatListChatAttachmentImages = _content.attachmentImages(
  _chatListChatKey,
);

/// The linked devices as seen from a phone or a desktop.
LinkedDevicesState linkedDevices({required bool desktop}) =>
    _content.linkedDevices(desktop: desktop);

/// The device limit the linked devices shot shows.
final maxDevices = _content.maxDevices;

class ImageDataWithSize {
  ImageDataWithSize({
    required this.imageData,
    required this.width,
    required this.height,
  });

  final ImageData imageData;
  final int width;
  final int height;
}

/// Loads the persona, contacts, chats, and message transcripts described in
/// `content.yaml` and turns them into the FRB types the product shot tests
/// pump into the app's widgets.
class _Content {
  _Content._(this._yaml, {required String yamlDir})
    : _imagesDir = _resolveImagesDir(_yaml, yamlDir);

  factory _Content.load() {
    final file = getProjectFile(_contentYamlPath);
    final content = _Content._(
      loadYaml(file.readAsStringSync()) as YamlMap,
      yamlDir: file.parent.path,
    );
    // Order matters: chats and transcripts reference user profiles by key.
    content.userProfiles = content._loadUserProfiles();
    content.chats = content._loadChats();
    content._transcripts = content._loadTranscripts();
    return content;
  }

  final YamlMap _yaml;
  final String _imagesDir;

  /// `images` is relative to the yaml file. Without it, the images are air's.
  static String _resolveImagesDir(YamlMap yaml, String yamlDir) {
    if (_imagesDirOverride.isNotEmpty) return _imagesDirOverride;
    final images = yaml['images'] as String?;
    if (images == null) return _fallbackImagesDir;
    return p.normalize(p.join(yamlDir, images));
  }

  ImageDataWithSize _loadContentImage(String filename) {
    final file = getProjectFile('$_imagesDir/$filename');
    return _loadImage(
      file.existsSync() ? file.path : '$_fallbackImagesDir/$filename',
    );
  }

  final Map<String, UiUserId> _userIds = {};
  final Map<String, UiUserProfile> _profiles = {};
  final Map<String, ChatId> _chatIds = {};
  final Map<String, List<UiUserId>> _members = {};
  final Map<String, ImageDataWithSize> _images = {};
  final Map<String, AttachmentId> _attachmentIds = {};
  final Map<String, Map<AttachmentId, ImageData>> _attachmentImagesByChat = {};
  final Map<String, UiChatDetails> _chatsByKey = {};

  int _nextUserId = 2;
  int _nextChatId = 1;
  int _nextAttachmentId = 1;
  int _messageIdx = 1;

  late final List<UiUserProfile> userProfiles;
  late final List<UiChatDetails> chats;
  late final Map<String, List<UiChatMessage>> _transcripts;

  UiUserId userId(String key) =>
      _userIds.putIfAbsent(key, () => (_nextUserId++).userId());

  ChatId _chatId(String key) =>
      _chatIds.putIfAbsent(key, () => (_nextChatId++).chatId());

  ImageDataWithSize image(String filename) =>
      _images.putIfAbsent(filename, () => _loadContentImage(filename));

  AttachmentId attachmentId(String filename) => _attachmentIds.putIfAbsent(
    filename,
    () => (_nextAttachmentId++).attachmentId(),
  );

  /// A group's `members`, or a direct chat's contact.
  List<UiUserId> members(String chatKey) =>
      _members[chatKey] ??
      [(chat(chatKey).chatType as UiChatType_Connection).field0.userId];

  List<UiChatMessage> transcript(String chatKey) => _transcripts[chatKey]!;

  Map<AttachmentId, ImageData> attachmentImages(String chatKey) =>
      _attachmentImagesByChat[chatKey] ?? const {};

  UiChatDetails chat(String key) => _chatsByKey[key]!;

  Locale get locale =>
      localeFromTag(_yaml['locale'] as String?) ?? const Locale('en', 'US');

  String shotChatKey(String shot) => shotField(shot, 'chat');

  String shotField(String shot, String field) {
    final map = (_yaml['shots'] as YamlMap)[shot] as YamlMap?;
    return map?[field] as String? ??
        (throw FormatException('Missing shots.$shot.$field in content.yaml'));
  }

  List<UiUserProfile> _loadUserProfiles() {
    final own = _yaml['own'] as YamlMap;
    final ownKey = own['key'] as String;
    _userIds[ownKey] = ownId;
    final profiles = [_profile(own, id: ownId)];
    _profiles[ownKey] = profiles.single;

    for (final contact in _yaml['contacts'] as YamlList) {
      final map = contact as YamlMap;
      final key = map['key'] as String;
      final profile = _profile(map, id: userId(key));
      _profiles[key] = profile;
      profiles.add(profile);
    }
    return profiles;
  }

  UiUserProfile _profile(YamlMap map, {required UiUserId id}) => UiUserProfile(
    userId: id,
    displayName: map['name'] as String,
    profilePicture: image('${map['key']}.jpg').imageData,
  );

  List<UiChatDetails> _loadChats() {
    final now = contentNow;
    final result = <UiChatDetails>[];
    for (final entry in _yaml['chats'] as YamlList) {
      final map = entry as YamlMap;
      final key = map['key'] as String;
      final chatId = _chatId(key);

      if (map['members'] != null) {
        _members[key] = [
          for (final memberKey in map['members'] as YamlList)
            userId(memberKey as String),
        ];
      }

      final lastMessage = map['lastMessage'] as YamlMap;
      final chatDetails = UiChatDetails(
        id: chatId,
        status: const UiChatStatus.active(),
        isApq: false,
        isSelfChat: false,
        chatType: _chatType(map),
        unreadMessages: map['unread'] as int,
        unreadMentions: 0,
        lastUsed: _time(map['lastUsed'] as YamlMap, now),
        lastMessage: _lastChatMessage(
          chatId,
          userId(lastMessage['sender'] as String),
          lastMessage['text'] as String,
          UiMessageStatus.values.byName(lastMessage['status'] ?? "delivered"),
        ),
        mutedUntil: null,
        pendingCommitFailed: false,
        resyncFailed: false,
      );
      _chatsByKey[key] = chatDetails;
      result.add(chatDetails);
    }
    return result;
  }

  UiChatType _chatType(YamlMap map) {
    switch (map['type'] as String) {
      case 'direct':
        return UiChatType_Connection(_profiles[map['contact']]!);
      case 'group':
        return UiChatType_Group(
          UiChatAttributes(
            title: map['title'] as String,
            picture: image(map['avatar'] as String).imageData,
          ),
        );
      default:
        throw ArgumentError('Unknown chat type: ${map['type']}');
    }
  }

  Map<String, List<UiChatMessage>> _loadTranscripts() {
    final transcripts = _yaml['transcripts'] as YamlMap;
    final result = <String, List<UiChatMessage>>{};
    for (final rawKey in transcripts.keys) {
      final chatKey = rawKey as String;
      final chatId = _chatId(chatKey);
      final messages = <UiChatMessage>[];
      final attachmentImages = <AttachmentId, ImageData>{};
      for (final rawEntry in transcripts[chatKey] as YamlList) {
        final entry = rawEntry as YamlMap;
        messages.add(_message(chatId, entry, contentNow));
        for (final filename in _messageImages(entry)) {
          attachmentImages[attachmentId(filename)] = image(filename).imageData;
        }
      }
      result[chatKey] = messages;
      _attachmentImagesByChat[chatKey] = attachmentImages;
    }
    return result;
  }

  UiChatMessage _message(ChatId chatId, YamlMap map, DateTime now) {
    final sender = userId(map['sender'] as String);
    final timestamp = _time(map['time'] as YamlMap, now);
    final status = UiMessageStatus.values.byName(
      (map['status'] as String?) ?? 'sent',
    );
    final reactions = [
      for (final reaction in (map['reactions'] as YamlList?) ?? const [])
        _reaction(reaction as YamlMap),
    ];

    final filenames = _messageImages(map);
    if (filenames.isNotEmpty) {
      return _imageMessage(
        chatId,
        sender,
        filenames,
        timestamp,
        caption: map['text'] as String?,
        status: status,
        reactions: reactions,
      );
    }
    return _textMessage(
      chatId,
      sender,
      map['text'] as String,
      timestamp,
      status: status,
      reactions: reactions,
    );
  }

  UiReaction _reaction(YamlMap map) => UiReaction(
    emoji: map['emoji'] as String,
    users: [for (final key in map['by'] as YamlList) userId(key as String)],
  );

  /// A message's photos: its `image`, or the album in `images`.
  List<String> _messageImages(YamlMap map) => [
    if (map['image'] case final String filename) filename,
    for (final filename in (map['images'] as YamlList?) ?? const [])
      filename as String,
  ];

  /// `days` ago at the clock time `at` (`HH:mm` or `HH:mm:ss`), or without
  /// `at` the `days`, `hours` and `minutes` before [now].
  DateTime _time(YamlMap map, DateTime now) {
    final days = (map['days'] as int?) ?? 0;
    final at = map['at'] as String?;
    if (at == null) {
      return now.subtract(
        Duration(
          days: days,
          hours: (map['hours'] as int?) ?? 0,
          minutes: (map['minutes'] as int?) ?? 0,
        ),
      );
    }
    final [hour, minute, ...rest] = at.split(':').map(int.parse).toList();
    final second = rest.firstOrNull ?? 0;
    return DateTime(now.year, now.month, now.day - days, hour, minute, second);
  }

  int get maxDevices => (_yaml['devices'] as YamlMap)['maxDevices'] as int;

  LinkedDevicesState linkedDevices({required bool desktop}) {
    final devices = _yaml['devices'] as YamlMap;
    final own = devices['this'] as YamlMap;
    final (thisDevice, otherOwn) = desktop
        ? (own['desktop'], own['phone'])
        : (own['phone'], own['desktop']);
    var nextClientId = 1;
    UiLinkedDevice device(YamlMap map, {bool isThisDevice = false}) {
      final [date, time] = (map['linkedOn'] as String).split(' ');
      return UiLinkedDevice(
        clientId: UuidValue.fromString(
          '00000000-0000-0000-0000-${(nextClientId++).toString().padLeft(12, '0')}',
        ),
        name: map['name'] as String,
        platform: LinkedDevicePlatform.values.byName(map['icon'] as String),
        linkedAt: DateTime.parse('${date}T$time'),
        isThisDevice: isThisDevice,
      );
    }

    return LinkedDevicesState(
      devices: [
        device(thisDevice as YamlMap, isThisDevice: true),
        device(otherOwn as YamlMap),
        for (final other in devices['others'] as YamlList)
          device(other as YamlMap),
      ],
    );
  }

  UiChatMessage _lastChatMessage(
    ChatId chatId,
    UiUserId senderId,
    String body,
    UiMessageStatus status,
  ) => UiChatMessage(
    id: (_messageIdx++).messageId(),
    chatId: chatId,
    timestamp: DateTime.parse('2023-01-01T00:00:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: senderId,
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: body,
          preview: [PreviewPart.text(body)],
          topicId: Uint8List(0),
          content: _simpleMessage(body),
          attachments: [],
        ),
      ),
    ),
    status: status,
    reactions: [],
    mentions: [],
  );

  UiChatMessage _textMessage(
    ChatId chatId,
    UiUserId senderId,
    String body,
    DateTime timestamp, {
    UiMessageStatus status = UiMessageStatus.sent,
    List<UiReaction> reactions = const [],
  }) => UiChatMessage(
    id: (_messageIdx++).messageId(),
    chatId: chatId,
    timestamp: timestamp,
    message: UiMessage_Content(
      UiContentMessage(
        sender: senderId,
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: "",
          topicId: Uint8List(0),
          content: _simpleMessage(body),
          attachments: [],
        ),
      ),
    ),
    status: status,
    reactions: reactions,
    mentions: [],
  );

  UiChatMessage _imageMessage(
    ChatId chatId,
    UiUserId senderId,
    List<String> filenames,
    DateTime timestamp, {
    String? caption,
    UiMessageStatus status = UiMessageStatus.sent,
    List<UiReaction> reactions = const [],
  }) => UiChatMessage(
    id: (_messageIdx++).messageId(),
    chatId: chatId,
    timestamp: timestamp,
    message: UiMessage_Content(
      UiContentMessage(
        sender: senderId,
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: caption,
          topicId: Uint8List(0),
          content: caption == null ? null : _simpleMessage(caption),
          attachments: [
            for (final filename in filenames)
              _imageAttachment(filename, image(filename)),
          ],
          preview: const [PreviewPart.text('🖼️')],
        ),
      ),
    ),
    status: status,
    reactions: reactions,
    mentions: [],
  );

  UiAttachment _imageAttachment(String filename, ImageDataWithSize image) =>
      UiAttachment(
        attachmentId: attachmentId(filename),
        filename: filename,
        contentType: "image/jpeg",
        size: image.imageData.data.length,
        description: filename,
        imageMetadata: UiImageMetadata(
          blurhash: "LGDv.p%L00kC~qjF4nWCIARjIVj[",
          width: image.width,
          height: image.height,
        ),
      );
}

MessageContent _simpleMessage(String msg) {
  return MessageContent(
    elements: [
      RangedBlockElement(
        start: 0,
        end: msg.length,
        element: BlockElement_Paragraph([
          RangedInlineElement(
            start: 0,
            end: msg.length,
            element: InlineElement_Text(msg),
          ),
        ]),
      ),
    ],
  );
}

ImageDataWithSize _loadImage(String path) {
  final bytes = getProjectFile(path).readAsBytesSync();
  final hash = sha256.convert(bytes).toString();
  final (width: width, height: height) = _jpegDimensions(bytes);

  return ImageDataWithSize(
    imageData: ImageData(data: bytes, hash: hash),
    width: width,
    height: height,
  );
}

/// Reads width/height straight from the JPEG SOF header.
({int width, int height}) _jpegDimensions(Uint8List bytes) {
  const sofMarkers = {
    0xC0, 0xC1, 0xC2, 0xC3, //
    0xC5, 0xC6, 0xC7,
    0xC9, 0xCA, 0xCB,
    0xCD, 0xCE, 0xCF,
  };

  var offset = 2; // skip the SOI marker (0xFFD8)
  while (offset < bytes.length) {
    final marker = bytes[offset + 1];
    offset += 2;
    if (marker == 0xD9) break; // EOI
    if (marker == 0x01 || (marker >= 0xD0 && marker <= 0xD7)) continue;

    final length = (bytes[offset] << 8) | bytes[offset + 1];
    if (sofMarkers.contains(marker)) {
      final height = (bytes[offset + 3] << 8) | bytes[offset + 4];
      final width = (bytes[offset + 5] << 8) | bytes[offset + 6];
      return (width: width, height: height);
    }
    offset += length;
  }
  throw const FormatException('No SOF marker found');
}

File getProjectFile(String path) {
  if (p.isAbsolute(path)) return File(path);
  var dir = Directory.current;
  while (!dir.listSync().any(
    (entity) => entity.path.endsWith('pubspec.yaml'),
  )) {
    dir = dir.parent;
  }
  return File('${dir.path}/$path');
}
