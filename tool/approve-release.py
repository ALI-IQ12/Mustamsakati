"""Approve an exact, already tested APK. This tool never builds or writes an APK.

Requires Python cryptography and Android SDK build-tools on PATH. Only the
public signature goes to stdout. Use a trusted checkout and an external PKCS12.
"""
import argparse
import base64
import getpass
import hashlib
import re
import struct
import subprocess
from pathlib import Path

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import padding
from cryptography.hazmat.primitives.serialization import pkcs12


def u32(n):
    return struct.pack("<I", n)


def field(data):
    return u32(len(data)) + data


def apk_v2_digest(apk):
    # APK Signature Scheme v2 hashes the ZIP sections in 1 MiB chunks.
    # Reject nonstandard ZIP layouts and bypass no APK verification checks.
    eocd = apk.rindex(b"PK\x05\x06", -65557)
    cd = struct.unpack_from("<I", apk, eocd + 16)[0]
    if apk[cd-16:cd] != b"APK Sig Block 42" or apk[cd:cd+4] != b"PK\x01\x02":
        raise ValueError("Unexpected signing block")
    size = struct.unpack_from("<Q", apk, cd-24)[0]
    start = cd - size - 8
    if start <= 0 or struct.unpack_from("<Q", apk, start)[0] != size:
        raise ValueError("Malformed signing block")
    # Android SDK 36 pads the content before the new APK Signing Block
    # to a 4 KiB boundary even when preserving alignment of individual entries.
    pad = (-start) % 4096
    end = apk[eocd:eocd+16] + u32(start + pad) + apk[eocd+20:]
    chunks = []
    for section in (apk[:start] + bytes(pad), apk[cd:eocd], end):
        for pos in range(0, len(section), 1 << 20):
            part = section[pos:pos+(1 << 20)]
            chunks.append(hashlib.sha256(b"\xa5" + field(part)).digest())
    return hashlib.sha256(b"\x5a" + u32(len(chunks)) + b"".join(chunks)).digest()


def approve():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("artifact", type=Path, help="Extracted, verified Actions artifact")
    parser.add_argument("sha256", help="Independently verified input APK SHA-256")
    parser.add_argument("store", type=Path)
    parser.add_argument("--password-file", type=Path, help="Private, local password file")
    args = parser.parse_args()
    checkout = Path(__file__).resolve().parents[1]
    path = args.artifact / "mustamsakati-flutter.apk"
    apk = path.read_bytes()
    if hashlib.sha256(apk).hexdigest() != args.sha256:
        raise SystemExit("APK SHA-256 mismatch")
    subprocess.run(["apksigner", "verify", str(path)], check=True, stdout=subprocess.DEVNULL)
    version, code = re.search(r"^version: ([0-9.]+)\+(\d+)$", (checkout / "pubspec.yaml").read_text(), re.M).groups()
    package = subprocess.check_output(["aapt2", "dump", "badging", str(path)], text=True)
    if not package.startswith(f"package: name='iq.mustamsakati.rebuild' versionCode='{code}' versionName='{version}' "):
        raise SystemExit("Wrong application or version")
    if "application-debuggable" in package:
        raise SystemExit("Unexpected debuggable build")
    public = x509.load_pem_x509_certificate((checkout / "releases/android-release.crt").read_bytes())
    cert = public.public_bytes(serialization.Encoding.DER)
    digest = field(field(u32(0x0103) + field(apk_v2_digest(apk))))
    expected = digest + field(field(cert)) + field(b"") + field(b"")
    if (args.artifact / "release-request.bin").read_bytes() != expected:
        raise SystemExit("Android request does not match the exact APK, scheme and public certificate")
    password = args.password_file.read_bytes().strip() if args.password_file else getpass.getpass().encode()
    key, identity, _ = pkcs12.load_key_and_certificates(args.store.read_bytes(), password)
    if identity != public:
        raise SystemExit("Wrong certificate")
    signature = key.sign(expected, padding.PKCS1v15(), hashes.SHA256())
    public.public_key().verify(signature, expected, padding.PKCS1v15(), hashes.SHA256())
    print(base64.b64encode(signature).decode("ascii"))


if __name__ == "__main__":
    approve()
