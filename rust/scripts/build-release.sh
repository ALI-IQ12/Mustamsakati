#!/usr/bin/env bash
set -euo pipefail
test "$GITHUB_ACTIONS" = true
cd "$(dirname "$0")/.."
bin="$ANDROID_HOME/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$bin/aarch64-linux-android32-clang"
export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
cargo build --locked --release --target aarch64-linux-android
cp target/aarch64-linux-android/release/libmustamsakati.so android/generated/lib/arm64-v8a/
test -s android/generated/lib/arm64-v8a/libpaper_edges.so
v4/android/gradlew -p android --no-daemon assembleRelease
mkdir -p ../dist
apk=../dist/mustamsakati-rust.apk
cp android/build/outputs/apk/release/*-unsigned.apk "$apk"
"$RUNNER_TEMP/model-env/bin/python" scripts/verify-phone.py "$apk"
"$ANDROID_HOME/build-tools/36.0.0/zipalign" -c 4 "$apk"
(cd ../dist && sha256sum mustamsakati-rust.apk > sha256.txt)
