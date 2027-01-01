#!/bin/bash
# Called from the workspace root with the package for the Mac App Store, the
# number of the build and, when it has provisioning profiles, the folder with the
# entitlements that it was signed with. It looks into the finished package.
set -euo pipefail

package=$1
number=$2
rights=${3:-}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail() { echo "$1" >&2; exit 1; }

/usr/sbin/pkgutil --expand-full "$package" "$work/package"
apps=("$work"/package/*.pkg/Payload/Viareto.app)
[[ ${#apps[@]} == 1 && -d ${apps[0]} ]] || fail "Expected one application in $package"
app=${apps[0]}
[[ $(grep -c 'install-location="/Applications"' "$work"/package/*.pkg/PackageInfo) == 1 ]] \
    || fail "The package installs outside /Applications"

bash xtask/src/verify-sandbox.sh "$app" "$rights"

inside=$app/Contents
for program in "$inside"/MacOS/{viareto,viareto-cli} \
    "$inside"/PlugIns/ViaretoSafari.appex/Contents/MacOS/ViaretoSafari \
    "$inside"/PlugIns/ViaretoShare.appex/Contents/MacOS/ViaretoShare; do
    found=$(/usr/bin/lipo -archs "$program" | tr ' ' '\n' | sort | paste -sd ' ' -)
    [[ $found == "arm64 x86_64" ]] || fail "$program has $found"
done
# Without the adapter nobody could buy anything, and without the free mode nobody
# would have to. `bundle.rs` turns on both together.
for architecture in arm64 x86_64; do
    /usr/bin/lipo "$inside/MacOS/viareto" -thin "$architecture" -output "$work/program"
    /usr/bin/otool -L "$work/program" | grep -q /StoreKit.framework/ || fail "No StoreKit in the $architecture part"
    if LC_ALL=C grep -aFq -e "ViaretoPaddle.v1." -e "direct-activate =" "$work/program"; then
        fail "The $architecture part includes the direct-download license adapter or offer"
    fi
    for product in full trial; do
        grep -aq "com.stokaro.viareto.$product" "$work/program" || fail "The $architecture part has no product $product"
    done
done
version=$(plutil -extract CFBundleShortVersionString raw "$inside/Info.plist")
for bundle in "$app" "$inside"/PlugIns/*.appex; do
    info=$bundle/Contents/Info.plist
    # App Store Connect compares the extensions with the application.
    [[ $(plutil -extract CFBundleVersion raw "$info") == "$number" ]] || fail "Another build number in $info"
    [[ $(plutil -extract CFBundleShortVersionString raw "$info") == "$version" ]] || fail "Another version in $info"
    # App Store Connect refuses an extension whose program has another name than
    # its folder (error 90362).
    if [[ $bundle == *.appex ]]; then
        program=$(plutil -extract CFBundleExecutable raw "$info")
        [[ $program == "$(basename "$bundle" .appex)" ]] || fail "$bundle has the program $program"
        [[ -x $bundle/Contents/MacOS/$program ]] || fail "No program $program in $bundle"
    fi
    # Xcode writes these. Without them App Store Connect takes the build for one
    # of a beta version.
    [[ $(plutil -extract CFBundleSupportedPlatforms.0 raw "$info") == MacOSX ]] || fail "No platform in $info"
    [[ $(plutil -extract DTPlatformName raw "$info") == macosx ]] || fail "Another platform in $info"
    [[ $(plutil -extract DTSDKName raw "$info") == macosx[0-9]* ]] || fail "No SDK in $info"
    [[ $(plutil -extract DTXcode raw "$info") =~ ^[0-9]{4}$ ]] || fail "No version of Xcode in $info"
    for field in BuildMachineOSBuild DTCompiler DTPlatformBuild DTPlatformVersion DTSDKBuild DTXcodeBuild; do
        [[ -n $(plutil -extract "$field" raw "$info") ]] || fail "No $field in $info"
    done
    if [[ -n $rights ]]; then
        [[ -s $bundle/Contents/embedded.provisionprofile ]] || fail "No provisioning profile in $bundle"
    elif [[ -e $bundle/Contents/embedded.provisionprofile ]]; then
        fail "Unexpected provisioning profile in $bundle"
    fi
done
[[ $(plutil -extract LSApplicationCategoryType raw "$inside/Info.plist") == public.app-category.* ]]

# App Store Connect refuses a file with the mark of a download, and one that
# only its owner can read.
marked=$(/usr/bin/xattr -r "$app" | grep -c com.apple.quarantine || true)
[[ $marked == 0 ]] || fail "$marked files have the quarantine attribute"
unreadable=$(find "$app" ! -perm -444)
[[ -z $unreadable ]] || fail "Not everybody can read: $unreadable"

# It wants the largest size of the icon as well.
/usr/bin/iconutil -c iconset "$inside/Resources/Viareto.icns" -o "$work/icon.iconset"
[[ $(sips -g pixelWidth "$work/icon.iconset/icon_512x512@2x.png" | awk '/pixelWidth/ {print $2}') == 1024 ]] \
    || fail "The icon has no picture of 1024 pixels"

[[ $(plutil -extract NSPrivacyCollectedDataTypes raw "$inside/Resources/PrivacyInfo.xcprivacy") == 0 ]] \
    || fail "The privacy manifest does not say that nothing is collected"

about=$inside/Resources/About
for file in LICENSE NOTICE THIRD_PARTY_NOTICES.md BUILD-INFO.json licenses/dependencies.md licenses/PolyForm-Strict-1.0.0.txt; do
    [[ -s $about/$file ]] || fail "No $file in the package"
done
case $package in
    *-unsigned.pkg) ;;
    *) /usr/sbin/pkgutil --check-signature "$package" | tee "$work/signature"
       grep -q '3rd Party Mac Developer Installer' "$work/signature" || fail "Another certificate on the package" ;;
esac
echo "Verified $(basename "$package"), version $version, build $number."
