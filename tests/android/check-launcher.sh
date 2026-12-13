#!/usr/bin/env bash
# For an isolated emulator with the app already installed and a matching development key.
set -euo pipefail
cd "$(dirname "$0")"
sdk=${ANDROID_SDK_ROOT:-${ANDROID_HOME:?Set ANDROID_HOME}}
jar=$sdk/platforms/android-36/android.jar
tools=$sdk/build-tools/36.0.0
key=${MUSTAMSAKATI_DEBUG_KEYSTORE:-$HOME/.android/debug.keystore}
serial=${ANDROID_SERIAL:?Set ANDROID_SERIAL to a disposable test emulator}
adb="$sdk/platform-tools/adb"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
mkdir -p "$work"/{classes,dex}
javac -cp "$jar" -encoding UTF-8 -source 17 -target 17 -d "$work/classes" LauncherSmoke.java ScanSmoke.java
jar cf "$work/classes.jar" -C "$work/classes" .
"$tools/d8" --min-api 32 --lib "$jar" --output "$work/dex" "$work/classes.jar"
"$tools/aapt2" link -o "$work/unsigned.apk" -I "$jar" --manifest AndroidManifest.xml --min-sdk-version 32 --target-sdk-version 32
zip -qj "$work/unsigned.apk" "$work/dex/classes.dex"
"$tools/zipalign" -f 4 "$work/unsigned.apk" "$work/aligned.apk"
"$tools/apksigner" sign --ks "$key" --ks-pass pass:android --ks-key-alias androiddebugkey --out "$work/smoke.apk" "$work/aligned.apk"
"$adb" -s "$serial" install -r "$work/smoke.apk"
"$adb" -s "$serial" shell am instrument -w iq.mustamsakati.rebuild.smokecheck/.LauncherSmoke | tee "$work/result"
grep -q 'all eight tints resolve individually' "$work/result"
"$adb" -s "$serial" shell am instrument -w iq.mustamsakati.rebuild.smokecheck/.ScanSmoke | tee "$work/scan-result"
grep -q 'Camera JPEG and gallery PNG passed' "$work/scan-result"
