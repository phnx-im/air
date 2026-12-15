// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:material_ui/material_ui.dart';
import 'package:air/features/chat_list/chat_list_view.dart';
import 'package:air/features/chat/chat_screen.dart';
import 'package:air/features/navigation/navigation_cubit.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/features/navigation/app_sidebar.dart';
import 'package:air/features/navigation/app_tab_bar.dart';
import 'package:air/ds/material/tab_transition.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/features/you/you_pane.dart';
import 'package:air/features/you/you_screen.dart';
import 'package:air/ds/components/panel/panel_surface.dart';
import 'package:air/ds/components/resizable_panel/resizable_panel.dart';
import 'package:air/ds/components/nav_rail/nav_rail_tokens.dart';
import 'package:flutter_hooks/flutter_hooks.dart';
import 'package:provider/provider.dart';

class HomeScreen extends StatelessWidget {
  const HomeScreen({super.key});

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) => constraints.breakpoint.isSmall
          ? const _HomeScreenMobileLayout()
          : const HomeScreenDesktopLayout(
              chatList: ChatListView(scaffold: false),
              chat: ChatScreen(),
            ),
    );
  }
}

class _HomeScreenMobileLayout extends HookWidget {
  const _HomeScreenMobileLayout();

  @override
  Widget build(BuildContext context) {
    final chatsScrollController = useScrollController();
    final profileScrollController = useScrollController();

    void scrollToTop(HomeTab tab) {
      final controller = switch (tab) {
        HomeTab.chats => chatsScrollController,
        HomeTab.profile => profileScrollController,
      };
      if (!controller.hasClients) return;
      controller.animateTo(
        0,
        duration: Effect.duration(MotionPreset.regular),
        curve: Effect.easeOutQuart,
      );
    }

    final activeTab = context.select(
      (NavigationCubit cubit) => switch (cubit.state) {
        HomeState(:final home) => home.activeTab,
        IntroState() => HomeTab.chats,
      },
    );

    return Stack(
      children: [
        Positioned.fill(
          child: AnimatedSwitcher(
            duration: Effect.duration(MotionPreset.regular),
            switchInCurve: Effect.easeOutQuart,
            switchOutCurve: Effect.easeOutQuart,
            transitionBuilder: tabSwitchTransition,
            child: switch (activeTab) {
              HomeTab.chats => ChatListView(
                key: const ValueKey(HomeTab.chats),
                scaffold: true,
                scrollController: chatsScrollController,
              ),
              HomeTab.profile => YouScreen(
                key: const ValueKey(HomeTab.profile),
                scrollController: profileScrollController,
              ),
            },
          ),
        ),
        Positioned(
          left: 0,
          right: 0,
          bottom: 0,
          // The boundary keeps the bar out of the route's layer, which is
          // re-recorded during scrolling; without it the whole pill repaints
          // on every scroll frame.
          child: RepaintBoundary(child: AppTabBar(onReselect: scrollToTop)),
        ),
      ],
    );
  }
}

/// Two-pane layout: the navigation rail and the list panel form a rounded group
/// floating on the window, and the content pane runs full-bleed beside it.
///
/// Which panes those are follows the active tab: the chat list and the chat, or
/// the profile sections and the open section.
class HomeScreenDesktopLayout extends StatelessWidget {
  const HomeScreenDesktopLayout({
    required this.chatList,
    required this.chat,
    super.key,
  });

  final Widget chatList;
  final Widget chat;

  /// The window corner radius the panel group is concentric with.
  @visibleForTesting
  static double get windowCornerRadius =>
      Chrome.windowInset + Chrome.panelRadius;

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);
    final activeTab = context.select(
      (NavigationCubit cubit) => switch (cubit.state) {
        HomeState(:final home) => home.activeTab,
        IntroState() => HomeTab.chats,
      },
    );
    final onChats = activeTab == HomeTab.chats;

    return Scaffold(
      backgroundColor: palette.backgroundBase.quinary,
      body: _Panels(
        list: onChats ? chatList : const YouMenuPane(),
        content: onChats ? chat : const YouDetailPane(),
        panelSurface: PanelSurface.shellPanelColor(palette),
        background: palette.backgroundBase.quinary,
      ),
    );
  }
}

class _Panels extends StatelessWidget {
  const _Panels({
    required this.list,
    required this.content,
    required this.panelSurface,
    required this.background,
  });

  final Widget list;
  final Widget content;

  /// Fill of the list panel.
  final Color panelSurface;

  /// Color of the window the panels sit on.
  final Color background;

  /// Width the content pane keeps when the window narrows. The list panel
  /// gives way first, down to its own minimum.
  static const _minContentWidth = Measure.m400;

  /// Width the panel group adds around the list: the rail and the hairline
  /// beside it.
  static const _groupChromeWidth = NavRailTokens.width + StrokeWidth.px1;

  @override
  Widget build(BuildContext context) {
    // Left inset only. The vertical inset belongs to the group below: put it
    // here and it also pushes the content pane down, which runs to the
    // window's top and bottom edge.
    return Padding(
      padding: const EdgeInsets.only(left: Chrome.windowInset),
      child: LayoutBuilder(
        builder: (context, constraints) {
          final maxListWidth =
              constraints.maxWidth - _groupChromeWidth - _minContentWidth;
          return ResizablePanel(
            initialWidth: context.read<UserSettingsCubit>().state.sidebarWidth,
            maxWidth: maxListWidth.clamp(Measure.m200, Measure.m600),
            onResizeEnd: (width) =>
                context.read<UserSettingsCubit>().setSidebarWidth(value: width),
            panelBuilder: (context, width) => Container(
              margin: const EdgeInsets.symmetric(vertical: Chrome.windowInset),
              clipBehavior: .antiAlias,
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(Chrome.panelRadius),
              ),
              // Stretched so a pane that shrink-wraps its content (a short
              // menu, say) still paints its surface over the whole group
              // height.
              child: Row(
                crossAxisAlignment: .stretch,
                children: [
                  const AppSidebar(),
                  // A hairline of window color separates the rail from the
                  // list without drawing a divider.
                  const SizedBox(width: StrokeWidth.px1),
                  PanelSurface(
                    color: panelSurface,
                    child: SizedBox(width: width, child: list),
                  ),
                ],
              ),
            ),
            // The content pane has no fill of its own: it runs full-bleed on
            // the window, so what it paints on is the background.
            content: PanelSurface(color: background, child: content),
          );
        },
      ),
    );
  }
}
