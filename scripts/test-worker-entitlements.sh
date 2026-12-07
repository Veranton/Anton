#!/bin/sh
set -eu
stage=$(mktemp -d)
trap 'rm -f "$stage/anton_worker"; rmdir "$stage"' EXIT
cp target/debug/anton_worker "$stage/anton_worker"
codesign --force --sign - --identifier org.anton.preview.worker --entitlements macos/preview/worker.entitlements "$stage/anton_worker"
python3 scripts/verify-macos-worker.py "$stage/anton_worker"
