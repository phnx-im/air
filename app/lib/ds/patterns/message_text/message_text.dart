// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:air/ds/components/panel/panel_surface.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/message_text/message_text_tokens.dart';
import 'package:air/l10n/l10n.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_hooks/flutter_hooks.dart';

/// A message body: the blocks of one message, stacked and styled.
///
/// The host renders the blocks -- a body is markdown, and parsing it is the
/// host's job -- so this pattern owns only what makes them read as one
/// message: the body type, the ink for the side of the conversation the
/// message came from, and the space between blocks. [styleOf] hands that same
/// style to a renderer that styles its own spans.
class MessageText extends HookWidget {
  const MessageText({
    super.key,
    required this.isSelf,
    required this.blocks,
    this.jumbo = false,
    this.collapsedHeight,
  });

  /// Own message. Picks the ink that reads against the bubble's fill.
  final bool isSelf;

  /// Rendered blocks of the body, top to bottom: paragraphs, lists, quotes,
  /// code, tables. Each inherits the resolved body style, so a block only
  /// styles what makes it different.
  final List<Widget> blocks;

  /// An emoji-only body, shown at glyph size instead of body size -- a bare
  /// reaction to the message above rather than a sentence.
  final bool jumbo;

  /// Height above which the body collapses behind "Show more". Null never
  /// collapses.
  final double? collapsedHeight;

  /// The body style for a message from this side of the conversation. Exposed
  /// so a rich-text renderer builds its spans from the same source the plain
  /// blocks inherit.
  static TextStyle styleOf(
    BuildContext context, {
    required bool isSelf,
    bool jumbo = false,
  }) {
    final message = SemanticPalette.of(context).message;
    final color = isSelf ? message.selfText : message.otherText;
    return jumbo
        ? emojiOnlyTextStyle(typeScale.emoji.jumbo.style(color: color))
        : typeScale.body.regular.style(color: color);
  }

  /// The style for a body that stands in for one that's not there -- deleted,
  /// or withheld until the reader asks for it. Italic and quiet, so it never
  /// passes for something the sender wrote.
  static TextStyle placeholderStyleOf(BuildContext context) => typeScale
      .body
      .regular
      .style(color: SemanticPalette.of(context).text.tertiary)
      .copyWith(fontStyle: .italic);

  @override
  Widget build(BuildContext context) {
    final expanded = useState(false);
    Widget body = Column(
      crossAxisAlignment: .start,
      mainAxisSize: .min,
      spacing: MessageTextTokens.blockGap,
      children: blocks,
    );

    if (collapsedHeight != null && !jumbo) {
      final loc = AppLocalizations.of(context);
      body = _Collapsible(
        maxHeight: collapsedHeight!,
        collapsed: !expanded.value,
        fadeColor: PanelSurface.colorOf(context),
        body: body,
        toggle: _Toggle(
          label: expanded.value
              ? loc.textMessage_showLess
              : loc.textMessage_showMore,
          onTap: () => expanded.value = !expanded.value,
        ),
      );
    }

    return DefaultTextStyle.merge(
      style: styleOf(context, isSelf: isSelf, jumbo: jumbo),
      child: body,
    );
  }
}

class _Toggle extends StatelessWidget {
  const _Toggle({required this.label, required this.onTap});

  final String label;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => SelectionContainer.disabled(
    child: Semantics(
      button: true,
      child: MouseRegion(
        cursor: SystemMouseCursors.click,
        child: GestureDetector(
          behavior: .opaque,
          onTap: onTap,
          child: Text(
            label,
            style: typeScale.body.regular.style(
              color: SemanticPalette.of(context).function.link,
              weight: Weight.emphasized,
            ),
          ),
        ),
      ),
    ),
  );
}

enum _Slot { body, toggle }

typedef _Paragraph = ({
  RenderParagraph paragraph,
  int length,
  Matrix4 transform,
  double top,
  double bottom,
});

/// Cuts [body] at the last whole line above [maxHeight], [toggle] below.
class _Collapsible
    extends SlottedMultiChildRenderObjectWidget<_Slot, RenderBox> {
  const _Collapsible({
    required this.maxHeight,
    required this.collapsed,
    required this.fadeColor,
    required this.body,
    required this.toggle,
  });

  final double maxHeight;
  final bool collapsed;

  /// The surface under the body, which its last line fades into.
  final Color fadeColor;
  final Widget body;
  final Widget toggle;

  @override
  Iterable<_Slot> get slots => _Slot.values;

  @override
  Widget? childForSlot(_Slot slot) => switch (slot) {
    _Slot.body => body,
    _Slot.toggle => toggle,
  };

  @override
  _RenderCollapsible createRenderObject(BuildContext context) =>
      _RenderCollapsible(maxHeight, collapsed, fadeColor);

  @override
  void updateRenderObject(
    BuildContext context,
    _RenderCollapsible renderObject,
  ) {
    renderObject
      ..maxHeight = maxHeight
      ..collapsed = collapsed
      ..fadeColor = fadeColor;
  }
}

class _RenderCollapsible extends RenderBox
    with SlottedContainerRenderObjectMixin<_Slot, RenderBox> {
  _RenderCollapsible(this._maxHeight, this._collapsed, this._fadeColor);

  double _maxHeight;
  set maxHeight(double value) {
    if (value == _maxHeight) return;
    _maxHeight = value;
    markNeedsLayout();
  }

  bool _collapsed;
  set collapsed(bool value) {
    if (value == _collapsed) return;
    _collapsed = value;
    markNeedsLayout();
  }

  Color _fadeColor;
  set fadeColor(Color value) {
    if (value == _fadeColor) return;
    _fadeColor = value;
    markNeedsPaint();
  }

  /// Null when the body fits.
  double? _cut;

  final _clipLayer = LayerHandle<ClipRectLayer>();

  RenderBox get _body => childForSlot(_Slot.body)!;
  RenderBox get _toggle => childForSlot(_Slot.toggle)!;

  bool get _cutting => _cut != null && _collapsed;

  double get _bodyExtent => _cutting ? _cut! : _body.size.height;

  @override
  Iterable<RenderBox> get children => _Slot.values.map(childForSlot).nonNulls;

  @override
  void setupParentData(RenderBox child) {
    if (child.parentData is! BoxParentData) {
      child.parentData = BoxParentData();
    }
  }

  @override
  void visitChildrenForSemantics(RenderObjectVisitor visitor) {
    visitor(_body);
    if (_cut != null) visitor(_toggle);
  }

  @override
  double computeMinIntrinsicWidth(double height) =>
      _withToggle(_body.getMinIntrinsicWidth(height), height);

  @override
  double computeMaxIntrinsicWidth(double height) =>
      _withToggle(_body.getMaxIntrinsicWidth(height), height);

  /// Widens [width] to fit the toggle if the body collapses at it.
  ///
  /// The toggle is checked first, so only a body narrower than it pays for
  /// measuring its height.
  double _withToggle(double width, double height) {
    final toggle = _toggle.getMaxIntrinsicWidth(height);
    if (width >= toggle || _body.getMaxIntrinsicHeight(width) <= _maxHeight) {
      return width;
    }
    return toggle;
  }

  @override
  Size computeDryLayout(covariant BoxConstraints constraints) =>
      constraints.constrain(
        _body.getDryLayout(
          constraints.copyWith(minHeight: 0, maxHeight: double.infinity),
        ),
      );

  @override
  void performLayout() {
    _body.layout(
      constraints.copyWith(minHeight: 0, maxHeight: double.infinity),
      parentUsesSize: true,
    );
    final full = _body.size.height;

    _cut = null;
    if (full > _maxHeight) {
      _toggle.layout(constraints.loosen(), parentUsesSize: true);
      final cut = _cutAbove(_body, _maxHeight);
      if (full - cut > MessageTextTokens.blockGap + _toggle.size.height) {
        _cut = cut;
      }
    }

    final toggleTop = _bodyExtent + MessageTextTokens.blockGap;
    (_toggle.parentData! as BoxParentData).offset = Offset(0, toggleTop);
    size = constraints.constrain(
      _cut == null
          ? _body.size
          : Size(
              math.max(_body.size.width, _toggle.size.width),
              toggleTop + _toggle.size.height,
            ),
    );
  }

  /// The highest cut at or above [limit] that crosses no line of text.
  ///
  /// Only text above [limit] is visited, and only the lines at the cut are
  /// measured. Extents come from carets, since a descendant's size is off
  /// limits.
  static double _cutAbove(RenderBox body, double limit) {
    final paragraphs = <_Paragraph>[];
    void visit(RenderObject parent, RenderObject child, Matrix4 transform) {
      final m = transform.clone();
      parent.applyPaintTransform(child, m);
      final top = MatrixUtils.transformPoint(m, Offset.zero).dy;
      if (top >= limit) return;
      if (child is! RenderParagraph) {
        return child.visitChildren((c) => visit(child, c, m));
      }
      final length = child.text
          .toPlainText(includeSemanticsLabels: false)
          .length;
      if (length == 0) return;
      final end = TextPosition(offset: length);
      final bottom =
          child.getOffsetForCaret(end, .zero).dy +
          child.getFullHeightForCaret(end);
      paragraphs.add((
        paragraph: child,
        length: length,
        transform: m,
        top: top,
        bottom: top + bottom,
      ));
    }

    body.visitChildren((c) => visit(body, c, Matrix4.identity()));

    // Moving up can cross a line beside the one moved for, in a table row.
    var cut = limit;
    for (var moved = true; moved;) {
      moved = false;
      for (final p in paragraphs) {
        if (p.top >= cut || p.bottom <= cut) continue;
        final line = _lineAt(p, cut);
        if (line != null && line.top < cut - 0.5 && line.bottom > cut + 0.5) {
          cut = line.top;
          moved = true;
        }
      }
    }

    // Up to the last line with text, so the fade never lands on a gap.
    final above = paragraphs.where((p) => p.top < cut).toList()
      ..sort((a, b) => b.bottom.compareTo(a.bottom));
    var bottom = 0.0;
    for (final p in above) {
      var y = math.min(p.bottom, cut);
      if (y <= bottom) break;
      while (y > p.top + 0.5) {
        final line = _lineAt(p, y - 0.5);
        if (line == null) {
          y -= 1;
        } else if (line.width > 0) {
          bottom = math.max(bottom, line.bottom);
          break;
        } else {
          y = line.top;
        }
      }
    }
    return bottom > 0 ? bottom : limit;
  }

  /// The line of [p] at [y], in body coordinates.
  static Rect? _lineAt(_Paragraph p, double y) {
    final paragraph = p.paragraph;
    final origin = MatrixUtils.transformPoint(p.transform, Offset.zero);
    final offset = paragraph
        .getPositionForOffset(Offset(0, y - origin.dy))
        .offset;
    final start = math.min(offset, p.length - 1);
    final boxes = paragraph.getBoxesForSelection(
      TextSelection(baseOffset: start, extentOffset: start + 1),
      boxHeightStyle: ui.BoxHeightStyle.max,
    );
    if (boxes.isEmpty) return null;
    return boxes.first.toRect().shift(origin);
  }

  @override
  void paint(PaintingContext context, Offset offset) {
    if (!_cutting) {
      _clipLayer.layer = null;
      context.paintChild(_body, offset);
    } else {
      final shown = offset & Size(size.width, _cut!);
      _clipLayer.layer = context.pushClipRect(
        needsCompositing,
        offset,
        Offset.zero & shown.size,
        (context, offset) => context.paintChild(_body, offset),
        oldLayer: _clipLayer.layer,
      );
      final fade = Rect.fromLTRB(
        shown.left,
        math.max(shown.top, shown.bottom - typeScale.body.regular.lineHeightPx),
        shown.right,
        shown.bottom,
      );
      context.canvas.drawRect(
        fade,
        Paint()
          ..shader = LinearGradient(
            begin: .topCenter,
            end: .bottomCenter,
            colors: [
              _fadeColor.withValues(alpha: Alpha.a0),
              _fadeColor,
            ],
          ).createShader(fade),
      );
    }
    if (_cut != null) {
      final data = _toggle.parentData! as BoxParentData;
      context.paintChild(_toggle, offset + data.offset);
    }
  }

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) {
    if (_cut != null) {
      final data = _toggle.parentData! as BoxParentData;
      final hit = result.addWithPaintOffset(
        offset: data.offset,
        position: position,
        hitTest: (result, p) => _toggle.hitTest(result, position: p),
      );
      if (hit) return true;
    }
    return position.dy < _bodyExtent &&
        _body.hitTest(result, position: position);
  }

  @override
  void dispose() {
    _clipLayer.layer = null;
    super.dispose();
  }
}
