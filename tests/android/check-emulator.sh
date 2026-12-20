#!/usr/bin/env bash
# Optional second APK is a published baseline for an in-place update test.
set -euo pipefail
sdk=${ANDROID_SDK_ROOT:-${ANDROID_HOME:?Set ANDROID_HOME}}
image="system-images;android-35;google_apis;x86_64"
# avdmanager and the emulator can use different XDG defaults on Ubuntu.
export ANDROID_AVD_HOME="$RUNNER_TEMP/scanner-avds"
mkdir -p "$ANDROID_AVD_HOME"
adb="$sdk/platform-tools/adb"
if [[ ! -w /dev/kvm ]]; then
    sudo chown "$(id -u)" /dev/kvm
fi
"$sdk/cmdline-tools/latest/bin/sdkmanager" --sdk_root="$sdk" "emulator" "$image"
"$sdk/cmdline-tools/latest/bin/avdmanager" create avd --force --name scanner --package "$image" \
    --device pixel_2 --path "$ANDROID_AVD_HOME/scanner.avd" <<<no
if [[ ! -f "$ANDROID_AVD_HOME/scanner.ini" && -f "$ANDROID_AVD_HOME/scanner.avd/config.ini" ]]; then
    printf 'avd.ini.encoding=UTF-8\npath=%s\ntarget=android-35\n' "$ANDROID_AVD_HOME/scanner.avd" > "$ANDROID_AVD_HOME/scanner.ini"
fi
"$sdk/emulator/emulator" -list-avds
test -f "$ANDROID_AVD_HOME/scanner.avd/config.ini"
export ANDROID_SERIAL=emulator-5554
"$adb" start-server
"$sdk/emulator/emulator" -avd scanner -port 5554 -no-window -no-audio -no-boot-anim -no-snapshot \
    -gpu swiftshader_indirect -cores 2 -accel on -no-metrics >"$RUNNER_TEMP/scanner-emulator.log" 2>&1 &
pid=$!
cleanup() {
    if [[ $? != 0 ]]; then tail -60 "$RUNNER_TEMP/scanner-emulator.log"; fi
    kill "$pid" 2>/dev/null || true
}
trap cleanup EXIT
for i in {1..120}; do
    kill -0 "$pid"
    if [[ $("$adb" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r' || true) == 1 ]]; then
        if [[ -n ${2:-} ]]; then
            "$adb" install "$2"
            "$adb" install -r "$1"
            "$adb" shell pm path iq.mustamsakati.rebuild | grep -F 'package:'
            echo "Android accepted the signed APK over the installed release."
        else
            "$adb" install -r "$1"
            ./tests/android/check-launcher.sh
            if [[ "${GITHUB_ACTIONS:-}" == true && -f tool/phone-preview.py ]]; then
                PATH="$sdk/platform-tools:$PATH" python3 tool/phone-preview.py || echo "::warning::Phone capture incomplete"
            fi
        fi
        exit 0
    fi
    sleep 2
done
echo "Emulator did not boot" >&2
exit 1
