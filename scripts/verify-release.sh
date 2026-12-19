#!/usr/bin/env bash
# Shared gate for CI signing and manual publication. No secrets required.
set -euo pipefail
file=${1:?signed APK}
version=${2:?version}
tested=${3:?tested APK}
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
tools="${ANDROID_SDK_ROOT:-${ANDROID_HOME:?}}/build-tools/36.0.0"
fingerprint=$(openssl x509 -in releases/android-release.crt -outform DER | sha256sum | cut -d' ' -f1)
test "$fingerprint" = b2cfb793978a9235a82f3c7ad8fe185750f7b8728c05459d96facb6863189ada
report=$("$tools/apksigner" verify --verbose --print-certs "$file")
grep -Fx "Signer #1 certificate SHA-256 digest: $fingerprint" <<<"$report"
grep -Fx "Number of signers: 1" <<<"$report"
grep -Fx "Verified using v2 scheme (APK Signature Scheme v2): true" <<<"$report"
"$tools/zipalign" -c 4 "$file"
info=$("$tools/aapt2" dump badging "$file")
grep -F "package: name='iq.mustamsakati.rebuild'" <<<"$info" | grep -F "versionName='$version'"
if grep -q application-debuggable <<<"$info"; then exit 1; fi

# Only the signing block may change. Check every uncompressed entry, in order.
python3 - "$tested" "$file" <<'PY'
import hashlib
import sys
import zipfile

def contents(path):
    with zipfile.ZipFile(path) as apk:
        return [(entry.filename, hashlib.sha256(apk.read(entry)).digest())
                for entry in apk.infolist()]

if contents(sys.argv[1]) != contents(sys.argv[2]):
    raise SystemExit("APK entries changed after signing")
PY
