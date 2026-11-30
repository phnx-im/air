#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
#
# SPDX-License-Identifier: AGPL-3.0-or-later

# Checks that an APK contains no Firebase or Google Play Services classes.
#
# Usage: check-apk-foss.sh <apk> [<R8 mapping.txt>]
#
# R8 renames classes in the dex, so the mapping is checked too, as it has the
# original names. Without it, only the dex is checked.
set -eu

apk=$1
mapping=${2:-}

if [ ! -f "$apk" ]; then
    echo "$apk does not exist" >&2
    exit 1
fi

# Extracted first, so that a broken APK fails here instead of passing
dex=$(mktemp)
trap 'rm -f "$dex"' EXIT
unzip -p "$apk" 'classes*.dex' > "$dex"

found=$({
    grep -aoE 'Lcom/google/(firebase|android/gms)/[A-Za-z0-9_/$]*' "$dex" || true
    if [ -z "$mapping" ]; then
        echo "No R8 mapping given, checking the dex only" >&2
    elif [ -f "$mapping" ]; then
        grep -oE '^com\.google\.(firebase|android\.gms)\.[A-Za-z0-9_.$]*' "$mapping" || true
    else
        echo "$mapping does not exist, checking the dex only" >&2
    fi
} | sort -u)

if [ -n "$found" ]; then
    echo "$found"
    echo "$apk contains Firebase or Google Play Services classes" >&2
    exit 1
fi
echo "$apk contains no Firebase or Google Play Services classes"
