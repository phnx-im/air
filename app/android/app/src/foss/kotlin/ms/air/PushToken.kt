// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package ms.air

/**
 * Device token of the platform push service.
 *
 * The FOSS build has no push service able to run an admission challenge
 * which means it's disabled there.
 */
object PushToken {
    const val SUPPORTED = false

    fun fetch(onResult: (String?) -> Unit) {
        onResult(null)
    }
}
