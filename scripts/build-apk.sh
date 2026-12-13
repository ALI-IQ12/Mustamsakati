#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root"
flutter pub get
flutter analyze --no-pub
flutter test --no-pub
flutter build apk --release --target-platform android-arm64,android-x64 --no-pub
apk=build/app/outputs/flutter-apk/app-release.apk
if [[ -n "${1:-}" ]]; then
    mkdir -p "$(dirname -- "$1")"
    cp "$apk" "$1"
    apk=$1
fi
tools=${ANDROID_SDK_ROOT:-${ANDROID_HOME:?Set ANDROID_HOME}}/build-tools/36.0.0
"$tools/apksigner" verify "$apk"
python3 scripts/check-icons.py "$apk"
