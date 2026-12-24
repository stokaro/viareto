#!/bin/bash
# build.sh OUT.appex ENTITLEMENTS|none
set -e
here=$(cd "$(dirname "$0")" && pwd); out=$1; sdk=$(xcrun --show-sdk-path); tool=$(dirname "$(dirname "$(dirname "$(xcrun --find swiftc)")")")
min=13.0; arch=$(uname -m); rm -rf "$out" obj; mkdir -p "$out/Contents/MacOS" "$out/Contents/Resources" obj
list=$here/protocols.json
xcrun swiftc -parse-as-library -application-extension -module-name ViaretoShortcuts -target $arch-apple-macosx$min -O -wmo \
  -emit-const-values-path obj/Try.swiftconstvalues -Xfrontend -const-gather-protocols-file -Xfrontend "$list" \
  -framework AppIntents -Xlinker -e -Xlinker _NSExtensionMain -o "$out/Contents/MacOS/viareto-shortcuts" "$here/Try.swift"
ls obj; echo "$here/Try.swift" > obj/sources; echo obj/Try.swiftconstvalues > obj/values
xcrun appintentsmetadataprocessor --output "$out/Contents/Resources" --toolchain-dir "$tool" --module-name ViaretoShortcuts --sdk-root "$sdk" \
  --xcode-version "$(xcodebuild -version | awk '/Build/ {print $3}')" --platform-family macOS --deployment-target $min --target-triple $arch-apple-macosx$min \
  --source-file-list obj/sources --swift-const-vals-list obj/values --force
cat > "$out/Contents/Info.plist" <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>CFBundleExecutable</key><string>viareto-shortcuts</string>
<key>CFBundleIdentifier</key><string>com.stokaro.viareto.shortcuts</string>
<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
<key>CFBundleName</key><string>Viareto</string><key>CFBundleDisplayName</key><string>Viareto</string>
<key>CFBundlePackageType</key><string>XPC!</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string><key>CFBundleVersion</key><string>0.1.0</string>
<key>CFBundleSupportedPlatforms</key><array><string>MacOSX</string></array>
<key>LSMinimumSystemVersion</key><string>13.0</string>
<key>EXAppExtensionAttributes</key><dict><key>EXExtensionPointIdentifier</key><string>com.apple.appintents-extension</string></dict>
</dict></plist>
P
if [ "$2" = none ]; then codesign --force --sign - "$out"; else codesign --force --sign - --entitlements "$2" "$out"; fi
find "$out" -type f
