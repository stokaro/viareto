#!/bin/bash
# Tries the adapter for StoreKit with the local store of Xcode: a price, a trial,
# a purchase, an approval, a refund and a failure. It needs Xcode, and neither an
# account nor money. The host is a small program with an identifier of its own,
# so nothing here meets an installed Viareto. Arguments go to xcodebuild, such as
# -only-testing:StoreTests/StoreTests/testARefundTakesEverythingBack
# With VIARETO_STORE_HOST the host takes that identifier and only prepares the
# local store for the program that has it. See check-store-app.sh.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd -P)
from="$root/xtask/src/check-store"
# The local store does not work for a program in a temporary folder.
target_folder=${CARGO_TARGET_DIR:-$root/target}
mkdir -p "$target_folder"
work=$(mktemp -d "$target_folder/check-store.XXXXXX")
# The store writes a receipt into the host that belongs to root. A runner may
# delete it. On another Mac the folder stays in `target`, and this says so.
cleanup() {
    rm -rf "$work" 2>/dev/null || sudo -n rm -rf "$work" 2>/dev/null \
        || echo "The receipt of the local store stays in $work"
}
trap cleanup EXIT

platform=$(xcrun --sdk macosx --show-sdk-platform-path)
target="$(uname -m)-apple-macosx14.0"
host="$work/StoreHost.app/Contents"
tests="$host/PlugIns/StoreTests.xctest/Contents"
mkdir -p "$host/MacOS" "$tests/MacOS" "$tests/Resources"
identifier=${VIARETO_STORE_HOST:-org.example.viareto.store.$(uuidgen | tr -d - | cut -c1-12)}

info() {
    /usr/bin/plutil -create xml1 "$1"
    /usr/bin/plutil -insert CFBundleIdentifier -string "$2" "$1"
    /usr/bin/plutil -insert CFBundleExecutable -string "$3" "$1"
    /usr/bin/plutil -insert CFBundleName -string "$3" "$1"
    /usr/bin/plutil -insert CFBundlePackageType -string "$4" "$1"
    /usr/bin/plutil -insert CFBundleShortVersionString -string 1.0 "$1"
    /usr/bin/plutil -insert CFBundleVersion -string 1 "$1"
    /usr/bin/plutil -insert LSMinimumSystemVersion -string 14.0 "$1"
}
info "$host/Info.plist" "$identifier" StoreHost APPL
/usr/bin/plutil -insert LSUIElement -bool true "$host/Info.plist"
info "$tests/Info.plist" "$identifier.tests" StoreTests BNDL
cp "$from/Local.storekit" "$tests/Resources/"

xcrun --sdk macosx swiftc -target "$target" -o "$host/MacOS/StoreHost" "$from/main.swift"
xcrun --sdk macosx swiftc -target "$target" -module-name StoreTests -warnings-as-errors \
    -parse-as-library -emit-library -Xlinker -bundle \
    -F "$platform/Developer/Library/Frameworks" -I "$platform/Developer/usr/lib" \
    -L "$platform/Developer/usr/lib" \
    -Xlinker -rpath -Xlinker "$platform/Developer/Library/Frameworks" \
    -Xlinker -rpath -Xlinker "$platform/Developer/usr/lib" \
    -o "$tests/MacOS/StoreTests" \
    "$root/crates/platform-macos/store/Store.swift" "$from/StoreTests.swift"
# The local store takes only a program that a debugger may look into.
/usr/bin/plutil -create xml1 "$work/debug.entitlements"
/usr/bin/plutil -insert 'com\.apple\.security\.get-task-allow' -bool true "$work/debug.entitlements"
/usr/bin/codesign --force --sign - "$host/PlugIns/StoreTests.xctest"
/usr/bin/codesign --force --sign - --entitlements "$work/debug.entitlements" "$work/StoreHost.app"

cat >"$work/Store.xctestrun" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>StoreTests</key><dict>
<key>ProductModuleName</key><string>StoreTests</string>
<key>TestBundlePath</key><string>__TESTHOST__/Contents/PlugIns/StoreTests.xctest</string>
<key>TestHostPath</key><string>__TESTROOT__/StoreHost.app</string>
<key>TestHostBundleIdentifier</key><string>$identifier</string>
<key>IsAppHostedTestBundle</key><true/>
<key>TestingEnvironmentVariables</key><dict>
<key>DYLD_INSERT_LIBRARIES</key><string>__PLATFORMS__/MacOSX.platform/Developer/usr/lib/libXCTestBundleInject.dylib</string>
<key>DYLD_FRAMEWORK_PATH</key><string>__PLATFORMS__/MacOSX.platform/Developer/Library/Frameworks</string>
<key>DYLD_LIBRARY_PATH</key><string>__PLATFORMS__/MacOSX.platform/Developer/usr/lib</string>
<key>XCInjectBundleInto</key><string>unused</string>
</dict></dict>
<key>__xctestrun_metadata__</key><dict><key>FormatVersion</key><integer>1</integer></dict>
</dict></plist>
PLIST
attempt() {
    xcodebuild test-without-building -xctestrun "$work/Store.xctestrun" \
        -destination "platform=macOS,arch=$(uname -m)" -derivedDataPath "$work/derived" "$@"
}
# See `testFirst`.
attempt -only-testing:StoreTests/StoreTests/testFirst
if [[ -n ${VIARETO_STORE_HOST:-} ]]; then exit; fi
/usr/bin/plutil -insert StoreTests.EnvironmentVariables -json '{"VIARETO_LOCAL_STORE": "ready"}' \
    "$work/Store.xctestrun"
attempt "$@"
