#!/bin/bash
# Keep the fixture and its identity separate from Viareto and other tests.
set -euo pipefail
cd "$(dirname "$0")"
root=$(cd ../../.. && pwd -P)
mkdir -p "$root/target"
work=$(mktemp -d "$root/target/store-access.XXXXXX")
cleanup() {
    cd "$root"
    rm -rf "$work"
}
trap cleanup EXIT
cp Local.storekit Trial.swift main.swift "$work/"
sed "s/EXPERIMENT/$(uuidgen)/g" project.yml > "$work/project.yml"
cd "$work"
xcodegen generate
xcodebuild -project StoreAccess.xcodeproj -scheme StoreAccess -configuration Debug \
    -destination "platform=macOS,arch=$(uname -m)" -derivedDataPath "$work/build" \
    -disableAutomaticPackageResolution -skipPackageUpdates -parallel-testing-enabled NO \
    -test-iterations 5 -test-repetition-relaunch-enabled YES test
