#!/usr/bin/env bash
# Only this step receives the four Actions secrets. Do not run Gradle here.
set +x
set -euo pipefail
[[ ${GITHUB_ACTIONS:-} == true && ${GITHUB_REF:-} == refs/heads/main && ${GITHUB_REPOSITORY_ID:-} == 1493612597 ]]
umask 077
for name in ANDROID_KEYSTORE_BASE64 ANDROID_KEYSTORE_PASSWORD ANDROID_KEY_ALIAS ANDROID_KEY_PASSWORD; do
    if [[ -z ${!name:-} ]]; then
        echo "::error::Missing Actions secret $name" >&2
        exit 1
    fi
done
tools="${ANDROID_SDK_ROOT:-${ANDROID_HOME:?}}/build-tools/36.0.0"
store=$(mktemp "${RUNNER_TEMP:?}/release-key.XXXXXXXX")
trap 'rm -f -- "$store"' EXIT
printf '%s' "$ANDROID_KEYSTORE_BASE64" | tr -d '[:space:]' | base64 --decode > "$store"
unset ANDROID_KEYSTORE_BASE64
if ! keytool -exportcert -storetype PKCS12 -keystore "$store" \
    -storepass:env ANDROID_KEYSTORE_PASSWORD -alias "$ANDROID_KEY_ALIAS" |
    cmp -s - <(openssl x509 -in releases/android-release.crt -outform DER); then
    echo "::error::Check the PKCS12 file, store password, alias and release certificate." >&2
    exit 1
fi
"$tools/apksigner" sign --ks "$store" --ks-type PKCS12 \
    --ks-key-alias "$ANDROID_KEY_ALIAS" --ks-pass env:ANDROID_KEYSTORE_PASSWORD \
    --key-pass env:ANDROID_KEY_PASSWORD --debuggable-apk-permitted false \
    --v1-signing-enabled false --v2-signing-enabled true \
    --v3-signing-enabled false --v4-signing-enabled false --alignment-preserved true \
    --out "$2" "$1"
