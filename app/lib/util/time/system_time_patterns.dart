// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:flutter/widgets.dart';
import 'package:system_date_time_format/system_date_time_format.dart';

/// The clock and date patterns the platform is set to.
@immutable
class SystemTimePatterns {
  const SystemTimePatterns({this.timePattern, this.datePattern});

  /// Reads the current patterns from the platform.
  ///
  /// Each read crosses into native code (JNI on Android), so callers should
  /// not call this per build.
  factory SystemTimePatterns.read() => SystemTimePatterns(
    timePattern: SystemDateTimeFormat.timePattern,
    datePattern: SystemDateTimeFormat.datePattern,
  );

  /// Short clock pattern, or null if the platform reports none.
  final String? timePattern;

  /// Numeric date pattern, or null if the platform reports none.
  final String? datePattern;

  /// The patterns of the nearest [SystemTimePatternsScope], or null if there
  /// is none.
  static SystemTimePatterns? maybeOf(BuildContext context) => context
      .dependOnInheritedWidgetOfExactType<_SystemTimePatternsInherited>()
      ?.patterns;

  @override
  bool operator ==(Object other) =>
      other is SystemTimePatterns &&
      other.timePattern == timePattern &&
      other.datePattern == datePattern;

  @override
  int get hashCode => Object.hash(timePattern, datePattern);
}

/// Provides the platform's [SystemTimePatterns] to its subtree.
///
/// Re-reads them when the app resumes or the system locale changes, since the
/// user may have changed the clock or date format in the system settings.
class SystemTimePatternsScope extends StatefulWidget {
  const SystemTimePatternsScope({required this.child, super.key});

  final Widget child;

  @override
  State<SystemTimePatternsScope> createState() =>
      _SystemTimePatternsScopeState();
}

class _SystemTimePatternsScopeState extends State<SystemTimePatternsScope>
    with WidgetsBindingObserver {
  SystemTimePatterns _patterns = SystemTimePatterns.read();

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == .resumed) _refresh();
  }

  @override
  void didChangeLocales(List<Locale>? locales) => _refresh();

  void _refresh() {
    final patterns = SystemTimePatterns.read();
    if (patterns != _patterns) setState(() => _patterns = patterns);
  }

  @override
  Widget build(BuildContext context) =>
      _SystemTimePatternsInherited(patterns: _patterns, child: widget.child);
}

class _SystemTimePatternsInherited extends InheritedWidget {
  const _SystemTimePatternsInherited({
    required this.patterns,
    required super.child,
  });

  final SystemTimePatterns patterns;

  @override
  bool updateShouldNotify(_SystemTimePatternsInherited oldWidget) =>
      patterns != oldWidget.patterns;
}
