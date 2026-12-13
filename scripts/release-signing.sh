#!/usr/bin/env bash
set -euo pipefail
[[ ${GITHUB_ACTIONS:-} == true && ${GITHUB_REF:-} == refs/heads/main ]]
tools="${ANDROID_SDK_ROOT:-${ANDROID_HOME:?}}/build-tools/36.0.0"
library="$tools/lib/apksigner.jar"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
mkdir -p "$out/META-INF/services"
printf '%s\n' ReleaseSigner > "$out/META-INF/services/com.android.apksig.kms.KmsSignerEngineProvider"
javac -cp "$library" -d "$out" scripts/ReleaseSigner.java
java -cp "$out:$library" ReleaseSigner "$@"
