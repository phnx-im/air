// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'package:air/features/chat/chat_details_cubit.dart';
import 'package:air/features/chat/contact_request_actions.dart';
import 'package:air/core/core.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/features/navigation/navigation_cubit.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/contact_request_card/contact_request_card.dart';
import 'package:air/ds/patterns/contact_request_card/contact_request_card_tokens.dart';
import 'package:air/features/message_list/contact_request_countdown.dart';
import 'package:air/features/user/users_cubit.dart';
import 'package:air/util/image_providers.dart';
import 'package:air/util/scaffold_messenger.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_hooks/flutter_hooks.dart';
import 'package:logging/logging.dart';
import 'package:provider/provider.dart';

sealed class ContactRequestSource {
  const ContactRequestSource();

  /// [originChatTitle] is null when the group chat is not on this device.
  const factory ContactRequestSource.targetedMessage({
    required String? originChatTitle,
  }) = _TargetedMessageContactRequest;

  const factory ContactRequestSource.username({required UiUsername username}) =
      _UsernameContactRequest;
}

class _TargetedMessageContactRequest extends ContactRequestSource {
  const _TargetedMessageContactRequest({required this.originChatTitle});

  final String? originChatTitle;
}

class _UsernameContactRequest extends ContactRequestSource {
  const _UsernameContactRequest({required this.username});

  final UiUsername username;
}

class ContactRequestDialog extends HookWidget {
  const ContactRequestDialog({
    super.key,
    required this.chatId,
    required this.sender,
    required this.source,
    this.expiresAt,
  });

  final ChatId chatId;
  final UiUserId sender;
  final ContactRequestSource source;

  /// When the request expires, counted from the sender's newest request.
  final DateTime? expiresAt;

  @override
  Widget build(BuildContext context) {
    final senderProfile = context.select(
      (UsersCubit c) => c.state.profile(userId: sender),
    );

    final loc = AppLocalizations.of(context);
    final tokens = ContactRequestCardTokens.current;

    final isAccepting = useState(false);
    final expiresLabel = useExpiresLabel(loc, expiresAt);

    final subtitle = switch (source) {
      _TargetedMessageContactRequest(:final String originChatTitle) =>
        loc.systemMessage_receivedDirectConnectionRequest(
          senderProfile.displayName,
          originChatTitle,
        ),
      _TargetedMessageContactRequest(originChatTitle: null) =>
        loc.systemMessage_receivedDirectConnectionRequestUnknownGroup(
          senderProfile.displayName,
        ),
      _UsernameContactRequest(:final username) =>
        loc.systemMessage_receivedHandleConnectionRequest(
          senderProfile.displayName,
          username.plaintext,
        ),
    };

    return ContactRequestCard(
      tokens: tokens,
      title: loc.contactRequestDialog_title,
      subtitle: subtitle,
      displayName: senderProfile.displayName,
      gradientSeed: senderProfile.userId.uuid.uuid,
      image: contactRequestPicture(context, senderProfile.profilePicture),
      pictureRevealLabel: DeviceType.isDesktop
          ? loc.contactRequestDialog_avatarHint_desktop
          : loc.contactRequestDialog_avatarHint,
      expiresLabel: expiresLabel,
      actions: ContactRequestAnswers(
        acceptLabel: loc.contactRequestDialog_confirm,
        declineLabel: loc.contactRequestDialog_decline,
        blockLabel: loc.contactRequestDialog_block,
        onAccept: () => _accept(context, isAccepting),
        onDecline: () => declineContactRequest(context, chatId),
        onBlock: () => blockContactRequest(
          context,
          chatId,
          sender,
          senderProfile.displayName,
        ),
        isAccepting: isAccepting.value,
      ),
    );
  }

  void _accept(BuildContext context, ValueNotifier<bool> isAccepting) async {
    isAccepting.value = true;

    final chatDetailsCubit = context.read<ChatDetailsCubit>();
    final navigationCubit = context.read<NavigationCubit>();
    try {
      final result = await chatDetailsCubit.acceptContactRequest();
      final error = result.error;
      final acceptedChatId = result.acceptedChatId;
      if (error != null) {
        Logger.detached("ContactRequestDialog")
            .severe("Failed to request resync: $error");
        showSnackBarStandalone(
          (loc) => loc.contactRequestDialog_error_incompatibleClient,
          tone: .danger,
        );
      } else if (acceptedChatId != null &&
          acceptedChatId != navigationCubit.state.chatId) {
        // The newest request was retracted, so an older one was accepted. Its
        // chat replaces this one.
        await navigationCubit.openChat(acceptedChatId);
      }
    } catch (e, stackTrace) {
      Logger.detached("ContactRequestDialog")
          .severe("Failed to accept contact request: $e", e, stackTrace);
      showSnackBarStandalone(
        (loc) => loc.contactRequestDialog_error_fatal,
        tone: .danger,
      );
    } finally {
      isAccepting.value = false;
    }
  }
}

/// The other person's picture on a contact request card.
ImageProvider? contactRequestPicture(
  BuildContext context,
  PictureRef? picture,
) {
  if (picture == null) return null;
  // Decode straight to the circle's pixel size: profile pictures arrive far
  // larger than any avatar renders them.
  final targetSize =
      (ContactRequestCardTokens.avatarSize *
              MediaQuery.devicePixelRatioOf(context))
          .round();
  return TaggedImage.picture(
    picture,
    context.read<PicturesRepository>(),
    targetWidth: targetSize,
    targetHeight: targetSize,
  );
}
