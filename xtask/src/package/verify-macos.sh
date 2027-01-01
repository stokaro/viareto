#!/bin/bash
# Looks into the disk image for macOS. On a machine where nobody works it also
# installs the application, opens links, upgrades it and removes it.
#
# usage: verify-macos.sh IMAGE VERSION OLDEST SETTINGS KEPT [paddle]
#
# SETTINGS has the rules for the links. What explains a failure goes to KEPT.
#
# Each line "ok WHAT" or "FAILED WHAT" is one check. Lines after "FAILED" say why.
set -u
image=$1
version=$2
oldest=$3
settings=$4
kept=$5
channel=${6:-development}
prepared=
number=${version%%[-+]*}
work=$(mktemp -d)
volume=$work/volume
app=$volume/Viareto.app
installed=/Applications/Viareto.app
log=$work/links.log
updater=@rpath/Sparkle.framework/Versions/B/Sparkle
register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
echo "system macOS $(sw_vers -productVersion) $(uname -m)"
data="$HOME/Library/Application Support/Viareto"
browser() { echo "/Applications/Viareto Test Browser $1.app"; }
clean() {
    if [ -n "$prepared" ]; then
        cp "$log" "$kept/" 2>/dev/null
        # As browsers of macOS do, they stay after a link.
        pkill -f "^/Applications/Viareto Test Browser "
        rm -rf "$(browser first)" "$(browser second)"
    fi
    hdiutil detach -quiet "$volume" 2>/dev/null
    rm -rf "$work"
}
trap clean EXIT

step() {
    what=$1
    shift
    if output=$("$@" 2>&1); then
        echo "ok $what"
    else
        echo "FAILED $what"
        printf '%s\n' "$output" | tail -n 40 | sed 's/^/    /'
        # The first failure is the one to look at.
        if [ -n "${VIARETO_TEST_SCREEN:-}" ] && [ ! -e "$kept/screen.png" ]; then
            screencapture -x "$kept/screen.png"
            cp -R "$data" "$kept/" 2>/dev/null
        fi
        return 1
    fi
}
is() { [ "$1" = "$2" ] || { echo "\"$1\" is not \"$2\""; return 1; }; }

open_image() {
    hdiutil verify -quiet "$image" && mkdir "$volume" &&
        hdiutil attach -quiet -nobrowse -readonly -mountpoint "$volume" "$image"
}
has_only_the_application() {
    is "$(find "$volume" -mindepth 1 -maxdepth 1 -not -name '.*' -exec basename {} \; | sort | tr '\n' ' ')" \
        "Applications Viareto.app " && is "$(readlink "$volume/Applications")" /Applications
}
# Sparkle has programs of its own. has_updater looks at them.
programs() { find "$app" -path '*/MacOS/*' -not -path '*/Sparkle.framework/*' -type f; }
is_for_both() {
    programs >"$work/programs"
    is "$(wc -l <"$work/programs" | tr -d ' ')" 5 || return 1
    while read -r program; do
        is "$(lipo -archs "$program" | tr ' ' '\n' | sort | tr '\n' ' ')" "arm64 x86_64 " || return 1
        minimum=$(xcrun vtool -show-build "$program" | awk '$1 == "minos" {print $2}' | tr '\n' ' ')
        wanted=$oldest
        # App Intents are newer than the oldest macOS for Viareto.
        case $program in *ViaretoShortcuts.appex*) wanted=13.0 ;; esac
        is "$minimum" "$wanted $wanted " || { echo "$program"; return 1; }
        # Everything else would have to be in the bundle.
        others=$(otool -L "$program" | grep '^	' | grep -v '^	/usr/lib/\|^	/System/' | awk '{print $1}' | sort -u)
        allowed=
        case $channel/$program in paddle/*/MacOS/viareto) allowed=$updater ;; esac
        is "$others" "$allowed" || return 1
    done <"$work/programs"
}
value() { plutil -extract "$2" raw -o - "$app/$1/Info.plist"; }
is_declared() {
    is "$(value Contents CFBundleIdentifier)" com.stokaro.viareto &&
        is "$(value Contents CFBundleShortVersionString)" "$number" &&
        is "$(value Contents LSMinimumSystemVersion)" "$oldest" &&
        is "$(value Contents LSUIElement)" true &&
        is "$(value Contents CFBundleURLTypes.0.CFBundleURLSchemes.0)" http &&
        is "$(value Contents CFBundleURLTypes.0.CFBundleURLSchemes.1)" https &&
        is "$(value Contents CFBundleURLTypes.1.CFBundleURLSchemes.0)" viareto &&
        is "$(value Contents CFBundleDocumentTypes.0.LSItemContentTypes.0)" public.html &&
        is "$(value Contents CFBundleDocumentTypes.1.LSItemContentTypes.0)" com.stokaro.viareto.rules &&
        is "$(value Contents NSUserActivityTypes.0)" NSUserActivityTypeBrowsingWeb &&
        is "$(value Contents NSServices.0.NSMessage)" openLinks &&
        is "$(value Contents NSServices.1.NSMessage)" chooseForLinks &&
        [ -s "$app/Contents/Resources/$(value Contents CFBundleIconFile).icns" ]
}
# has_extension PLACE IDENTIFIER
has_extension() {
    inside=Contents/$1.appex/Contents
    is "$(value "$inside" CFBundleIdentifier)" "com.stokaro.viareto.$2" &&
        is "$(value "$inside" CFBundleShortVersionString)" "$number" &&
        codesign -d --entitlements - --xml "$app/Contents/$1.appex" |
        grep -q com.apple.security.app-sandbox
}
has_the_one_for_safari() {
    has_extension PlugIns/ViaretoSafari safari &&
        is "$(plutil -extract version raw -o - "$app/$inside/Resources/manifest.json")" "$number"
}
has_the_one_for_shortcuts() {
    has_extension Extensions/ViaretoShortcuts shortcuts || return 1
    # Without this description macOS knows of no action.
    described=$app/$inside/Resources/Metadata.appintents/extract.actionsdata
    is "$(plutil -extract actions raw -o - "$described" | wc -l | tr -d ' ')" 11 &&
        is "$(plutil -extract entities raw -o - "$described" | sort | tr '\n' ' ')" "Browser LinkContext "
}
has_translations() {
    local language services actions
    for language in en ru; do
        services=$app/Contents/Resources/$language.lproj/ServicesMenu.strings
        actions=$app/Contents/Extensions/ViaretoShortcuts.appex/Contents/Resources/$language.lproj/Localizable.strings
        [ -s "$services" ] && [ -s "$actions" ] &&
            plutil -lint "$services" "$actions" || return 1
    done
}
has_notices() {
    for name in LICENSE NOTICE THIRD_PARTY_NOTICES.md licenses/dependencies.md \
        licenses/PolyForm-Strict-1.0.0.txt BUILD-INFO.json; do
        [ -s "$app/Contents/Resources/About/$name" ] || { echo "there is no $name"; return 1; }
    done
}
is_signed() {
    codesign --verify --deep --strict "$app" || return 1
    # The limits of a program for users.
    codesign -d --verbose=2 "$app" 2>&1 | grep 'flags=.*runtime' || { codesign -d --verbose=2 "$app"; return 1; }
}
starts() {
    for architecture in arm64 x86_64; do
        arch "-$architecture" /usr/bin/true 2>/dev/null || { echo "no $architecture here"; continue; }
        for program in viareto viareto-cli; do
            said=$(arch "-$architecture" "$app/Contents/MacOS/$program" --version) || return 1
            is "${said##* }" "$version" || return 1
        done
    done
}
has_checkout() {
    local architecture program="$work/desktop" libraries
    [ -n "${VIARETO_CHECKOUT_URL:-}" ] || return 1
    for architecture in arm64 x86_64; do
        lipo "$app/Contents/MacOS/viareto" -thin "$architecture" -output "$program" || return 1
        # The preference key identifies the Swift adapter. The checkout
        # URL is used only by the Rust code for the direct purchase.
        LC_ALL=C grep -aFq "ViaretoPaddle.v1.$PADDLE_ENV" "$program" ||
            { echo "No $PADDLE_ENV license adapter in $architecture"; return 1; }
        LC_ALL=C grep -aFq "$VIARETO_CHECKOUT_URL" "$program" ||
            { echo "No checkout in $architecture"; return 1; }
        libraries=$(otool -L "$program") || return 1
        [[ $libraries != *"/StoreKit.framework/"* ]] ||
            { echo "Unexpected StoreKit in $architecture"; return 1; }
    done
}
has_updater() {
    local framework=$app/Contents/Frameworks/Sparkle.framework part info=Contents rights
    is "$(find "$app/Contents/Frameworks" -mindepth 1 -maxdepth 1 -exec basename {} \;)" Sparkle.framework || return 1
    for part in Sparkle Autoupdate Updater.app/Contents/MacOS/Updater; do
        is "$(lipo -archs "$framework/Versions/B/$part" | tr ' ' '\n' | sort | tr '\n' ' ')" "arm64 x86_64 " || return 1
        is "$(xcrun vtool -show-build "$framework/Versions/B/$part" | awk '$1 == "minos" {print $2}' | sort -u)" "$oldest" || return 1
        codesign -d --verbose=2 "$framework/Versions/B/${part%/Contents/*}" 2>&1 | grep -q 'flags=.*runtime' || { echo "$part"; return 1; }
    done
    [ ! -e "$framework/XPCServices" ] && [ ! -e "$framework/Versions/B/XPCServices" ] || return 1
    LC_ALL=C grep -aFq ViaretoUpdates "$app/Contents/MacOS/viareto" || { echo "no adapter"; return 1; }
    is "$(value $info SUPublicEDKey)" "$VIARETO_UPDATE_PUBLIC_KEY" &&
        is "$(value $info SURequireSignedFeed)" true &&
        is "$(value $info SURequireFeedBundleIdentifier)" true &&
        is "$(value $info SUVerifyUpdateBeforeExtraction)" true &&
        is "$(value $info SUAllowsAutomaticUpdates)" false &&
        is "$(value $info SUEnableSystemProfiling)" false || return 1
    # Sparkle asks the user when nobody has decided it here.
    ! value $info SUEnableAutomaticChecks >/dev/null 2>&1 || return 1
    rights=$(codesign -d --entitlements - --xml "$app" 2>/dev/null)
    if [ "$PADDLE_ENV" = live ]; then
        is "$(value $info SUFeedURL)" https://viareto.com/updates/mac.xml &&
            is "$rights" "" &&
            ! value $info NSAppTransportSecurity >/dev/null 2>&1 || return 1
        [ -s "$app/Contents/Resources/About/licenses/Sparkle.txt" ]
    else
        case $(value $info SUFeedURL) in http://localhost:*) ;; *) return 1 ;; esac
    fi
}
has_no_updater() {
    is "$(find "$app" -iname '*sparkle*')" "" || return 1
    ! grep -q '<key>SU' "$app/Contents/Info.plist" &&
        ! LC_ALL=C grep -aFq -e ViaretoUpdates -e "updates-automatic =" "$app/Contents/MacOS/viareto"
}
is_accepted() { spctl --assess --type execute --verbose=2 "$app" 2>&1 | grep 'source=Notarized Developer ID'; }

step "the image opens" open_image || exit 0
step "it has the application and the way to install it" has_only_the_application
step "both architectures and the oldest macOS" is_for_both
step "macOS learns what it opens" is_declared
step "the extension for Safari is there" has_the_one_for_safari
step "the extension for the share menu is there" has_extension PlugIns/ViaretoShare share
step "the extension for Shortcuts is there" has_the_one_for_shortcuts
step "Services and Shortcuts have their translations" has_translations
step "the notices are there" has_notices
step "the signature is complete" is_signed
step "the programs start" starts
if [ "$channel" = paddle ]; then
    step "only the direct checkout is linked into both slices" has_checkout
    step "it can update itself, and only with a signature" has_updater
else
    step "it has no updater" has_no_updater
fi
case $image in
*-unsigned.dmg | *-not-notarized.dmg) ;;
*)
    step "Gatekeeper accepts it" is_accepted
    step "it says so without a network" xcrun stapler validate "$image"
    ;;
esac

[ "$channel" != paddle ] && [ -n "${VIARETO_TEST_SCREEN:-}" ] || exit 0
[ ! -e "$installed" ] || { echo "FAILED to install, because $installed is there already"; exit 0; }

# Two browsers that write down what they get.
prepare() {
    for name in first second; do
        fake=$(browser $name)
        cat >"$work/$name.applescript" <<END
on open location link
    do shell script "echo " & quoted form of ("$name " & link) & " >> '$log'"
end open location
END
        osacompile -s -o "$fake" "$work/$name.applescript" &&
            plutil -replace CFBundleIdentifier -string "com.example.$name" "$fake/Contents/Info.plist" &&
            plutil -replace LSUIElement -bool true "$fake/Contents/Info.plist" &&
            plutil -replace CFBundleURLTypes -json \
                '[{"CFBundleURLName":"Web","CFBundleURLSchemes":["http","https"]}]' "$fake/Contents/Info.plist" &&
            codesign --force --sign - "$fake" && "$register" -f "$fake" || return 1
    done
    mkdir -p "$data" && sed 's/@SECOND@/com.example.second/; s/@GONE@/com.example.gone/' "$settings" >"$data/settings.json"
}
browsers() {
    osascript -l JavaScript -e 'ObjC.import("AppKit");
        const link = $.NSURL.URLWithString("https://a.example/");
        ObjC.deepUnwrap($.NSWorkspace.sharedWorkspace.URLsForApplicationsToOpenURL(link).valueForKey("path")).join("\n")'
}
cli() { "$installed/Contents/MacOS/viareto-cli" "$@"; }
# The Finder registers what the user puts there.
put() { ditto "$1" "$installed" && "$register" -f "$installed"; }
older() {
    ditto "$app" "$work/older.app" && chmod -R u+w "$work/older.app" &&
        plutil -replace CFBundleShortVersionString -string 0.0.1 "$work/older.app/Contents/Info.plist" &&
        plutil -replace CFBundleVersion -string 0.0.1 "$work/older.app/Contents/Info.plist" &&
        codesign --force --sign - "$work/older.app" && put "$work/older.app"
}
is_listed() { browsers | tee /dev/stderr | grep -xF "$installed"; }
is_not_listed() { ! browsers | grep Viareto.app; }
# opens LINK [BROWSER]
opens() { open -a "$installed" --stderr "$kept/viareto.log" "$1" && arrives "$@"; }
opens_at_once() {
    open -a "$installed" "$1" &
    open -a "$installed" "$2" &
    arrives "$1" && arrives "$2" second
}
# arrives LINK [BROWSER]
arrives() {
    for _ in $(seq 150); do
        grep -qxF "${2:-first} $1" "$log" 2>/dev/null && return 0
        sleep 0.2
    done
    cat "$log"
    pgrep -fl Viareto
    return 1
}
# Shares a link as an app does it. macOS leaves a new extension off.
shares() {
    pluginkit -e use -i com.stokaro.viareto.share || return 1
    osascript -l JavaScript - "$1" <<'END' || return 1
function run([link]) {
    ObjC.import("AppKit");
    $.NSApplication.sharedApplication;
    const service = $.NSSharingService.sharingServiceNamed("com.stokaro.viareto.share");
    if (service.isNil()) throw new Error("the share menu does not have it");
    service.performWithItems($.NSArray.arrayWithObject($.NSURL.URLWithString(link)));
    // The answers come through the run loop, which `delay` does not run.
    $.NSRunLoop.currentRunLoop.runUntilDate($.NSDate.dateWithTimeIntervalSinceNow(8));
}
END
    arrives "$1"
}
is_there_once() { is "$(pgrep -x viareto | wc -l | tr -d ' ')" 1 && is "$(sort "$log" | uniq -d)" ""; }
ends() {
    osascript -e 'tell application id "com.stokaro.viareto" to quit' || pkill -x viareto
    for _ in $(seq 50); do
        pgrep -x viareto >/dev/null || return 0
        sleep 0.2
    done
    return 1
}
primary() { cli primary set --app com.example.first && cli primary; }
upgrade() {
    rm -rf "$installed" && put "$app" &&
        is "$(plutil -extract CFBundleShortVersionString raw -o - "$installed/Contents/Info.plist")" "$number"
}
keeps_settings() { is "$(cli primary --json | plutil -extract target.browser raw -o - -)" com.example.first; }
left() { find ~/Library -iname '*viareto*' -prune 2>/dev/null | sed "s|^$HOME/||" | sort; }
leaves_what_the_docs_say() {
    left >"$work/left"
    cat "$work/left"
    # docs/settings.md has this list.
    ! grep -vxF -e 'Library/Application Support/Viareto' -e 'Library/Preferences/com.stokaro.viareto.plist' \
        -e 'Library/Caches/com.stokaro.viareto' -e 'Library/HTTPStorages/com.stokaro.viareto' \
        -e 'Library/Containers/com.stokaro.viareto.safari' -e 'Library/Containers/com.stokaro.viareto.share' \
        -e 'Library/Containers/com.stokaro.viareto.shortcuts' \
        -e 'Library/Application Scripts/com.stokaro.viareto.safari' \
        -e 'Library/Application Scripts/com.stokaro.viareto.share' \
        -e 'Library/Application Scripts/com.stokaro.viareto.shortcuts' "$work/left"
}

prepared=true
step "two browsers for the test" prepare || exit 0
step "an older build installs" older
step "macOS lists it as a browser" is_listed
step "the settings take a browser" primary
step "a link opens in the primary browser" opens https://a.example/first
step "the next link opens" opens https://a.example/second
step "a rule opens a link in the second browser" opens https://wiki.second.example/ second
step "two links at once open" opens_at_once https://a.example/one https://second.example/two
step "without its browser, a link opens in the primary one" opens https://gone.example/
step "a link opens from the share menu" shares https://a.example/shared
step "one application, and no link twice" is_there_once
step "it ends" ends
step "the new build takes its place" upgrade
step "the settings are still there" keeps_settings
step "a link opens after the upgrade" opens https://a.example/third
step "one application after the upgrade" is_there_once
step "it ends again" ends
step "remove" rm -rf "$installed"
step "macOS does not list it any more" is_not_listed
step "only the settings are left" leaves_what_the_docs_say
