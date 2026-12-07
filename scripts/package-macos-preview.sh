#!/bin/sh
# Run on the release Mac from a reviewed tag. Build locally before submitting the pkg for notarization.
set -eu
: "${ANTON_APP_IDENTITY:?Developer ID Application identity required}"
: "${ANTON_INSTALLER_IDENTITY:?Developer ID Installer identity required}"
: "${ANTON_RELEASE_VERSION:?Numeric package version required}"
git diff --quiet HEAD
test -z "$(git ls-files --others --exclude-standard)"
git describe --exact-match --tags HEAD >/dev/null
stage=$(mktemp -d)
payload="$stage/root/usr/local/libexec/anton"
mkdir -p "$payload" "$stage/root/usr/local/bin"
cargo build --release --locked --no-default-features --features sandboxed-archives --bin anton --bin anton_api --bin anton_worker --bin anton_defs
for binary in anton anton_api anton_worker anton_defs; do
    cp "target/release/$binary" "$payload/$binary"
done
for binary in anton anton_api anton_defs; do
    codesign --force --options runtime --timestamp --sign "$ANTON_APP_IDENTITY" "$payload/$binary"
done
codesign --force --options runtime --timestamp --sign "$ANTON_APP_IDENTITY" --entitlements macos/preview/worker.entitlements "$payload/anton_worker"
for binary in anton anton_api anton_worker anton_defs; do
    codesign --verify --strict "$payload/$binary"
done
python3 scripts/verify-macos-worker.py "$payload/anton_worker"
ln -s ../libexec/anton/anton "$stage/root/usr/local/bin/anton"
ln -s ../libexec/anton/anton_api "$stage/root/usr/local/bin/anton_api"
mkdir -p "$stage/root/usr/local/share/anton"
python3 scripts/backend-sbom.py > "$stage/root/usr/local/share/anton/backend.cdx.json"
python3 - "$stage/root/usr/local/share/anton/provenance.json" "$payload" <<'PYTHON'
import hashlib, json, pathlib, platform, subprocess, sys
def capture(*args):
    return subprocess.check_output(args, text=True).strip()
files = sorted(pathlib.Path(sys.argv[2]).iterdir())
record = {"commit": capture("git","rev-parse","HEAD"),"tag":capture("git","describe","--exact-match","--tags","HEAD"),
          "rustc":capture("rustc","-vV"),"host":platform.platform(),
          "lock_sha256":hashlib.sha256(pathlib.Path("Cargo.lock").read_bytes()).hexdigest(),
          "binaries":{p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in files}}
pathlib.Path(sys.argv[1]).write_text(json.dumps(record,indent=2))
PYTHON
out="$stage/AntonPreview.pkg"
pkgbuild --root "$stage/root" --identifier org.anton.preview --version "$ANTON_RELEASE_VERSION" --install-location / --sign "$ANTON_INSTALLER_IDENTITY" "$out"
pkgutil --check-signature "$out"
shasum -a 256 "$out"
echo "Signed candidate package: $out"
if [ -n "${ANTON_NOTARY_PROFILE:-}" ]; then
    xcrun notarytool submit "$out" --keychain-profile "$ANTON_NOTARY_PROFILE" --wait
    xcrun stapler staple "$out"
    xcrun stapler validate "$out"
    spctl --assess --type install --verbose=2 "$out"
    shasum -a 256 "$out"
fi
