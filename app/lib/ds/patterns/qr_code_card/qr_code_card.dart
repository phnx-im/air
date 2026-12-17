// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/core/core.dart';
import 'package:air/ds/components/dropdown/dropdown.dart';
import 'package:air/ds/components/qr_code/qr_code.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/qr_code_card/qr_code_card_tokens.dart';
import 'package:flutter/widgets.dart';

/// A QR code in an outlined frame, with what it stands for under it and help
/// text under the frame.
///
/// [label] names what the code stands for, such as a username. It shows as a
/// `Dropdown`, and [onLabelTap] opens a menu anchored to the context it is
/// handed. [linkPrefix] is the fixed start of the link before the label, which
/// then reads as the end of the link. [copyLabel] is a line under the label
/// that calls [onCopy]. Without them the card has no such line.
class QrCodeCard extends StatelessWidget {
  const QrCodeCard({
    super.key,
    required this.tokens,
    required this.modules,
    required this.label,
    required this.onLabelTap,
    required this.linkPrefix,
    this.copyLabel,
    this.onCopy,
    required this.help,
  }) : assert(
         (copyLabel == null) == (onCopy == null),
         'copyLabel and onCopy come together',
       );

  final QrCodeCardTokens tokens;
  final QrCodeModules modules;
  final String label;
  final ValueChanged<BuildContext> onLabelTap;
  final String linkPrefix;
  final String? copyLabel;
  final VoidCallback? onCopy;
  final String help;

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);
    final copyLabel = this.copyLabel;
    final onCopy = this.onCopy;
    return Column(
      mainAxisSize: .min,
      crossAxisAlignment: .stretch,
      children: [
        _Frame(
          child: Column(
            mainAxisSize: .min,
            children: [
              QrCodeView(modules: modules, size: tokens.qrSize),
              const SizedBox(height: QrCodeCardTokens.labelGap),
              _LabelLine(
                label: label,
                linkPrefix: linkPrefix,
                onLabelTap: onLabelTap,
              ),
              if (copyLabel != null && onCopy != null) ...[
                const SizedBox(height: QrCodeCardTokens.copyGap),
                _CopyLine(label: copyLabel, onCopy: onCopy),
              ],
            ],
          ),
        ),
        const SizedBox(height: QrCodeCardTokens.helpGap),
        Padding(
          padding: QrCodeCardTokens.helpPadding,
          child: Text(
            help,
            style: typeScale.body.s.style(color: palette.text.tertiary),
          ),
        ),
      ],
    );
  }
}

/// The frame of a [QrCodeCard] with [text] in place of the code, for when
/// there is nothing to encode yet.
class QrCodeCardPlaceholder extends StatelessWidget {
  const QrCodeCardPlaceholder({super.key, required this.text});

  final String text;

  @override
  Widget build(BuildContext context) {
    return _Frame(
      child: Text(
        text,
        textAlign: .center,
        style: typeScale.body.regular.style(
          color: SemanticPalette.of(context).text.secondary,
        ),
      ),
    );
  }
}

class _Frame extends StatelessWidget {
  const _Frame({required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    return DecoratedBox(
      decoration: BoxDecoration(
        border: Border.all(
          color: SemanticPalette.of(context).separator.primary,
          width: StrokeWidth.px1,
        ),
        borderRadius: BorderRadius.circular(QrCodeCardTokens.frameRadius),
      ),
      child: Padding(padding: QrCodeCardTokens.framePadding, child: child),
    );
  }
}

/// The dropdown of the label after the start of the link.
class _LabelLine extends StatelessWidget {
  const _LabelLine({
    required this.label,
    required this.linkPrefix,
    required this.onLabelTap,
  });

  final String label;
  final String linkPrefix;
  final ValueChanged<BuildContext> onLabelTap;

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);
    return Wrap(
      alignment: .center,
      crossAxisAlignment: .center,
      spacing: QrCodeCardTokens.prefixGap,
      runSpacing: QrCodeCardTokens.prefixRunGap,
      children: [
        Text(
          linkPrefix,
          style: typeScale.body.regular.style(
            color: palette.text.secondary,
            tight: true,
          ),
        ),
        Builder(
          builder: (anchor) =>
              Dropdown(value: label, onTap: () => onLabelTap(anchor)),
        ),
      ],
    );
  }
}

class _CopyLine extends StatelessWidget {
  const _CopyLine({required this.label, required this.onCopy});

  final String label;
  final VoidCallback onCopy;

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);
    return Semantics(
      button: true,
      child: MouseRegion(
        cursor: SystemMouseCursors.click,
        child: GestureDetector(
          behavior: .opaque,
          onTap: onCopy,
          child: Row(
            mainAxisSize: .min,
            children: [
              AppIcon.copy(color: palette.text.tertiary, size: 16),
              const SizedBox(width: QrCodeCardTokens.copyIconGap),
              Flexible(
                child: Text(
                  label,
                  style: typeScale.body.s.style(color: palette.text.tertiary),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
