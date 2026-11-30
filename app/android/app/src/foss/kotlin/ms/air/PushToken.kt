// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package ms.air

import android.content.Context

/**
 * Device token of the platform push service.
 *
 * The FOSS build has no push service (yet), so there is never a token. The app
 * then runs without push notifications and signs up with an invitation code.
 */
object PushToken {
    fun fetch(context: Context, onResult: (String?) -> Unit) {
        onResult(null)
    }
}
