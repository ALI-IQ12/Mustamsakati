#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
test "${GITHUB_ACTIONS:-}" = true
: "${ANDROID_HOME:?}"
NDK="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/27.2.12479018}"
bin="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
work="$RUNNER_TEMP/phone-edges"
mkdir -p "$work" android/generated/lib/arm64-v8a android/generated/assets/licenses
curl --retry 3 --retry-all-errors --fail -sSL 'https://github.com/opencv/opencv/releases/download/4.12.0/opencv-4.12.0-android-sdk.zip' -o "$work/sdk.zip"
echo "fd7f2332331b4eb8b67e55137281cfb16823c9399d90deb9cfa3476783b99e35  $work/sdk.zip" | sha256sum -c -
base=OpenCV-android-sdk/sdk/native
unzip -oq "$work/sdk.zip" "$base/jni/include/*" "$base/staticlibs/arm64-v8a/libopencv_core.a" \
    "$base/staticlibs/arm64-v8a/libopencv_imgproc.a" "$base/3rdparty/libs/arm64-v8a/"lib{tegra_hal,kleidicv,kleidicv_hal,kleidicv_thread,ittnotify,tbb}.a -d "$work"
native="$work/$base"
libs="$native/staticlibs/arm64-v8a"
deps="$native/3rdparty/libs/arm64-v8a"
ls "$deps"
so=android/generated/lib/arm64-v8a/libpaper_edges.so
# Only link the supported HAL, threading and tracing dependencies that the
# two OpenCV modules actually reference. Archive members are pulled on demand.
extra=("$deps/"lib{tegra_hal,kleidicv,kleidicv_hal,kleidicv_thread,ittnotify,tbb}.a)
"$bin/aarch64-linux-android32-clang++" -std=c++17 -Oz -fPIC -ffunction-sections -fdata-sections -fvisibility=hidden \
    -I"$native/jni/include" android/native/outline.cpp -shared -static-libstdc++ -o "$so" \
    -Wl,-soname,libpaper_edges.so,--no-undefined,--gc-sections,--icf=safe,--exclude-libs,ALL \
    -Wl,-z,max-page-size=16384,-z,relro,-z,now,-Map,"$work/edges.map" \
    -Wl,--version-script=android/native/exports.map -Wl,--start-group \
    "$libs/libopencv_imgproc.a" "$libs/libopencv_core.a" "${extra[@]}" -Wl,--end-group \
    -llog -landroid -lz -ldl -lm
"$bin/llvm-strip" --strip-unneeded "$so"
"$bin/llvm-readelf" -d "$so" | grep NEEDED
"$bin/llvm-readelf" -l "$so" | grep LOAD
"$bin/llvm-nm" -D --defined-only "$so" | tee "$work/exports"
grep -q 'Java_iq_mustamsakati_rebuild_NativeEdges_coordinates' "$work/exports"
test "$(wc -l < "$work/exports")" = 1
grep -oE 'lib[[:alnum:]_]+\.a\(' "$work/edges.map" | sort -u
stat -c '%n %s bytes' "$so"
test "$(stat -c %s "$so")" -lt 23465088
unzip -p "$work/sdk.zip" OpenCV-android-sdk/LICENSE > android/generated/assets/licenses/OpenCV-4.12.0.txt
