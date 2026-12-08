// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

#ifndef RUNNER_ACCESSIBILITY_WORKAROUND_H_
#define RUNNER_ACCESSIBILITY_WORKAROUND_H_

#include <flutter_linux/flutter_linux.h>

// Works around Flutter's Linux view accessible deadlocking on AT-SPI requests.
//
// Flutter embeds its accessibility tree with an AtkPlug in an AtkSocket of the
// same process. at-spi2-atk replaces the extents of the plug and the state of
// the socket with blocking D-Bus calls to the other side, which can never be
// answered since that side is served by the same thread. Any assistive
// technology that asks for the extents (e.g. the GNOME magnifier following
// focus) then blocks the app, and itself, until the call times out.
//
// Call before creating the view. Remove once the fix (flutter/flutter#196338)
// is in the pinned Flutter, see flutter/flutter#153560.
void accessibility_workaround_install();

// Call right after creating the view, before the main loop runs again.
void accessibility_workaround_attach(FlView *view);

#endif // RUNNER_ACCESSIBILITY_WORKAROUND_H_
