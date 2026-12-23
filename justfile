# SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
#
# SPDX-License-Identifier: AGPL-3.0-or-later

set minimum-version := "1.56.0"
set default-list

[unix]
set script-interpreter := ['bash', '-eu']

[windows]
set shell := ['C:\Program Files\Git\bin\sh.exe', '-c']
[windows]
set script-interpreter := ['C:\Program Files\Git\bin\bash.exe', '-eu']

export RUST_BACKTRACE := "1"
export RUSTFLAGS := "-D warnings"

ci := env("CI", "false")

POSTGRES_HOST := env("POSTGRES_HOST", "localhost")
SERVER_DATABASE_URL := "postgres://postgres:password@" + POSTGRES_HOST + ":5432/air_db"

[unix]
CLIENT_DATABASE_URL := "sqlite://" + justfile_directory() + "/coreclient/client.db"
[windows]
CLIENT_DATABASE_URL := "sqlite:///" + replace(justfile_directory(), "\\", "/") + "/coreclient/client.db"

# Reset and migrate databases.
reset-dev:
    cd coreclient && cargo sqlx database reset -y --database-url {{CLIENT_DATABASE_URL}}
    cd backend && cargo sqlx database reset -y --database-url {{SERVER_DATABASE_URL}}

# Migrate databases.
migrate-dev:
    cd coreclient && cargo sqlx migrate run --database-url {{CLIENT_DATABASE_URL}}
    cd backend && cargo sqlx migrate run --database-url {{SERVER_DATABASE_URL}}

# Report unused l10n keys and check that the icon file is up to date.
[group('check')]
check-app-resources: regenerate-l10n regenerate-icons && _check-unstaged-changes

# Lint Rust code with clippy.
[group('check')]
check-clippy:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

# Check Rust dependencies for advisories, licenses and bans.
[group('check')]
check-cargo-deny:
    cargo deny fetch
    cargo deny check

# Check for unused Rust dependencies.
[group('check')]
check-cargo-machete:
    cargo machete --with-metadata

# Check Dart formatting and run the analyzer.
[group('check')]
[working-directory('app')]
check-dart:
    flutter pub get
    dart format . -o none --set-exit-if-changed
    dart analyze --fatal-infos

# Check that generated flutter rust bridge files are up to date.
[group('check')]
check-frb: regenerate-frb && _check-unstaged-changes

# Check that the generated Rust licenses file is up to date.
[group('check')]
check-licenses: regenerate-licenses && _check-unstaged-changes

# Check the ARB files for problems gen-l10n accepts silently.
[group('check')]
check-l10n:
    cargo xtask validate-l10n

# Check that every golden is recorded on each host OS, and that the Linux
# screenshot set matches the screenshots.
[group('check')]
check-goldens base='origin/main':
    cargo xtask check-goldens --base '{{ base }}'
    cargo xtask linux-screenshots check

# Build, lint and check formatting of the protobuf files.
[group('check')]
[working-directory('protos')]
check-buf:
    buf build
    buf lint
    buf format --diff --exit-code
    # buf breaking --against '{{justfile_directory()}}/.git#branch=origin/main'

# Check SPDX license headers.
[group('check')]
check-reuse:
    reuse lint -l

# Check Rust formatting.
[group('check')]
check-rustfmt:
    cargo fmt -- --check

# This task will run the command. If git diff then reports unstaged changes, the task will fail.
[script]
_check-unstaged-changes:
    diff=$(git --no-pager diff)
    if [ -n "$diff" ]; then
        echo -e "{{RED}}Found unstaged changes.{{NORMAL}}"
        echo "$diff"
        exit 1
    fi

# Regenerate flutter rust bridge files.
[working-directory: 'app']
[group('regenerate')]
regenerate-frb:
    rm -f ../applogic/src/frb_*.rs
    touch ../applogic/src/frb_generated.rs
    rm -Rf lib/core/api lib/core/frb_*.dart lib/core/lib.dart

    CARGO_TARGET_DIR="{{justfile_directory()}}/target/frb_codegen" \
        flutter_rust_bridge_codegen generate --no-web

    dart run build_runner build
    cd .. && cargo fmt

# Regenerate localization files.
[working-directory: 'app']
[group('regenerate')]
regenerate-l10n:
    cargo xtask prune-unused-l10n # pass --apply and optionally --safe to prevent data loss
    cargo xtask generate-sr-latn
    flutter gen-l10n

# Regenerate database query metadata.
[group('regenerate')]
regenerate-sqlx: regenerate-sqlx-client regenerate-sqlx-server

# Regenerate client database query metadata.
[working-directory: 'coreclient']
[group('regenerate')]
regenerate-sqlx-client:
    cargo sqlx database setup --no-dotenv --database-url {{CLIENT_DATABASE_URL}}
    cargo sqlx prepare --no-dotenv --database-url {{CLIENT_DATABASE_URL}} -- --tests
    # The dev-dependency on airbackend also writes its Postgres queries here
    grep -L '"db_name": "SQLite"' .sqlx/*.json | xargs -r rm

# Regenerate server database query metadata.
[working-directory: 'backend']
[group('regenerate')]
regenerate-sqlx-server: start-docker-compose
    cargo sqlx database setup --no-dotenv --database-url {{SERVER_DATABASE_URL}}
    cargo sqlx prepare --no-dotenv --database-url {{SERVER_DATABASE_URL}} -- --tests

# Regenerate the licenses of the Rust dependencies shipped in the app.
[group('regenerate')]
regenerate-licenses:
    cargo xtask generate-licenses

# Recompile svg icons for rendering.
[working-directory: 'app']
[group('regenerate')]
regenerate-icons:
    dart run tool/compile_svg_icons.dart

# Run flutter test.
#
# TZ is pinned because goldens depict clock labels in the host's zone. The
# config file tells hook/build.dart to skip the Rust build, which the tests
# don't need (see the comment there). It is reset when the tests finish. If a
# hard kill leaves it behind, the next `flutter run` skips the Rust build too:
# delete the file or rerun this recipe.
[working-directory: 'app']
[env('TZ', 'UTC')]
[script]
test-flutter *args:
    config=.dart_tool/air_hook_config.json
    mkdir -p .dart_tool
    trap 'echo "{\"skip_rust_build\": false}" > "$config"' EXIT INT TERM
    echo '{"skip_rust_build": true}' > "$config"
    flutter gen-l10n
    flutter test {{ args }}

skip_docker := env("SKIP_DOCKER_COMPOSE", "false")

# Run docker compose services in the background.
[script]
start-docker-compose:
    if [ "{{skip_docker}}" = "true" ]; then
        echo "SKIP_DOCKER_COMPOSE is set, skipping docker compose"
        exit
    fi
    docker compose up --quiet-pull --remove-orphans --detach --wait --wait-timeout=60

# Use the current test results as new reference images.
[working-directory: 'app']
update-goldens:
    # Delete existing goldens, so that the ones whose test is gone do not
    # linger. The trailing wildcard also catches the product shots' `.dark`
    # variants.
    git ls-files -z 'test/**/goldens/*.{{ os() }}*.png' | xargs -0 rm -f
    # Update golden snapshots
    just test-flutter --update-goldens
    # The Linux screenshot set follows the Linux product shots recorded here.
    if [ "{{ os() }}" = linux ]; then cargo xtask linux-screenshots fix; fi

# Trigger the "Update Goldens" workflow on the current branch, or a given PR.
[script]
update-goldens-ci pr='':
    ref=$(gh pr view "{{pr}}" --json headRefName -q .headRefName)
    echo "Dispatching update-goldens.yml on ref: $ref"
    gh workflow run update-goldens.yml --ref "$ref"

# Start the app in debug mode.
[working-directory: 'app']
run-app *args:
    flutter run {{args}}

# Dart defines read by `lib/share_preview_main.dart`:
#
# - `SHARE_TEXT`: the shared text, set from `text`
# - `SHARE_FILES`: files to share, comma separated, e.g.
#   `--dart-define=SHARE_FILES=/tmp/a.jpg,/tmp/b.pdf`. An image extension makes
#   a picture, anything else a file.
# - `PHONE`: `true` renders the phone layout (full-screen sheet, phone density)
#   on a desktop host, e.g. `--dart-define=PHONE=true`.
[doc('Start the share extension UI as an app, sharing `text`.')]
[working-directory: 'app']
run-ios-share text="https://air.ms" *args:
    flutter run -t lib/share_preview_main.dart --dart-define=SHARE_TEXT={{quote(text)}} {{args}}

# Start the server.
run-server:
    cargo run --bin airserver | bunyan

# Print the store build number (workflow run number plus a fixed offset).
@build-number:
    bash scripts/build-number.sh

# Increment version numbers (minor by default, --patch on release branches).
bump-version *args:
    cargo xtask bump-version {{args}}

# Cut a release/0.X branch at a commit of main (default origin/main) if it passes check-l10n.
cut-release *args:
    cargo xtask cut-release {{args}}

# Submit a release candidate to the app stores for review.
submit-release *args:
    cargo xtask submit-release {{args}}

# Publish an approved release candidate on the app stores, Linux and
# Windows, and schedule the expiry of older client versions.
publish-release *args:
    cargo xtask publish-release {{args}}

# Build the app for the given platform (no-op in CI).
[working-directory: 'app']
build platform:
    if [[ "${CI:-false}" != "true" ]]; then fvm flutter build {{ platform }}; fi

# Flutter's name for the Linux target arch (x64 or arm64).
linux_arch := env("LINUX_ARCH", "x64")
pkg_arch := if linux_arch == "x64" { "amd64" } else { linux_arch }

# Package the Linux build of the given flavor as an rpm.
[linux]
[working-directory: 'app/linux']
[env('LINUX_ARCH', linux_arch)]
[env('PKG_ARCH', pkg_arch)]
build-rpm flavor="staging":
    FLAVOR={{ flavor }} nfpm package -p rpm

# Package the Linux build of the given flavor as a deb.
[linux]
[working-directory: 'app/linux']
[env('LINUX_ARCH', linux_arch)]
[env('PKG_ARCH', pkg_arch)]
build-deb flavor="staging":
    FLAVOR={{ flavor }} nfpm package -p deb

# Build the Linux Flatpak offline, further arguments go to flatpak-builder.
[linux]
[positional-arguments]
[script]
build-flatpak flavor="production" *args:
    shift
    id=ms.air.Air
    if [ "{{ flavor }}" = staging ]; then id=ms.air.Air.Staging; fi
    # CI builds the pushed commit, local builds the working tree.
    local=--local
    if [ "{{ ci }}" = true ]; then local=; fi
    cargo xtask flatpak-sources --flavor "{{ flavor }}" --arch "$(uname -m)" $local
    builder=flatpak-builder
    if ! command -v flatpak-builder > /dev/null; then
        builder="flatpak run org.flatpak.Builder"
    fi
    $builder --user --sandbox --force-clean --install-deps-from=flathub \
        --state-dir=target/flatpak/.flatpak-builder \
        --subject="Air $(cat target/flatpak/version)" \
        "$@" target/flatpak/build-dir "target/flatpak/$id.yml"

# Build the Android APK without Google Play Services and FCM, further arguments
# go to `flutter build apk`. Only arm64 is built, add `--target-platform
# android-x64` for the emulator.
[working-directory('app')]
build-apk-foss flavor="production" *args: && (check-apk-foss flavor)
    flutter build apk --flavor {{ flavor }} --release --target-platform android-arm64 \
        --android-project-arg=foss=true --dart-define=AIR_FOSS=true {{ args }}

# Check that the release APK built by build-apk-foss contains no Firebase or
# Google Play Services classes.
@check-apk-foss flavor="production":
    cargo xtask check-apk-foss \
        "app/build/app/outputs/flutter-apk/app-{{ flavor }}-release.apk" \
        --mapping "app/build/app/outputs/mapping/{{ flavor }}Release/mapping.txt"

[working-directory('app')]
@flutter *args:
    flutter {{ args }}
