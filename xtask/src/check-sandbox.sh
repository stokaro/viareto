#!/bin/bash
# A disposable macOS runner. Never install a test handler on a user's desktop.
set -euo pipefail

if [[ ${RUNNER_OS:-} != macOS || ${RUNNER_ENVIRONMENT:-} != github-hosted || ${VIARETO_TEST_SCREEN:-} != 1 ]]; then
    echo "The sandbox link test needs an unused GitHub-hosted Mac." >&2
    exit 1
fi

unset VIARETO_DATA_DIR
app=$1
# Register just the installed copy. Launching the executable in the build
# directory can also register that copy and its embedded Share extension.
work=$(mktemp -d "/Applications/ViaretoSandbox.XXXXXX")
data=
probe_folder=
action_folder=
installed="$work/Viareto.app"
extension="$installed/Contents/PlugIns/ViaretoShare.appex"
trap 'cleanup' EXIT
cleanup() {
    local bundle
    if [[ -d $extension ]]; then
        pluginkit -e default -i com.stokaro.viareto.share || true
        pluginkit -r "$extension" || true
    fi
    for bundle in "$work/Browser.app" "$work/Shared.app" "$installed" "$work/Actions.app"; do
        if [[ -d $bundle ]]; then
            /usr/bin/pkill -f "^$bundle/Contents/MacOS/" || true
            # The action test launches its own binaries directly.
            if [[ $bundle != "$work/Actions.app" ]]; then
                "$register" -u "$bundle" || true
            fi
        fi
    done
    if [[ -n $data ]]; then rm -rf "$data"; fi
    if [[ -n $probe_folder ]]; then rm -rf "$probe_folder"; fi
    if [[ -n $action_folder ]]; then rm -rf "$action_folder"; fi
    rm -rf "$work"
}
register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
ditto "$app" "$installed"
codesign --verify --deep --strict "$installed"
"$register" -f "$installed"
bash xtask/src/check-apple-strings.sh --hosted "$installed"
program=$installed/Contents/MacOS/viareto
"$program" --version | grep -F 'Viareto '
# The application must actually have acquired its own container.
home="$HOME/Library/Containers/com.stokaro.viareto/Data"
[[ -d $home ]] || { echo "No App Sandbox container" >&2; exit 1; }

# Use the actual default path. Never take over an existing set of data.
support="$home/Library/Application Support"
mkdir -p "$support"
mkdir "$support/Viareto"
data="$support/Viareto"
browser() {
    local bundle="$work/$1.app" id=$2 log=$3 info
    cat >"$work/browser.applescript" <<END
on open location link
    do shell script "echo " & quoted form of link & " >> '$work/$log'"
end open location
END
    osacompile -s -o "$bundle" "$work/browser.applescript"
    info=$bundle/Contents/Info.plist
    plutil -replace CFBundleIdentifier -string "$id" "$info"
    plutil -replace LSUIElement -bool true "$info"
    plutil -replace CFBundleURLTypes -json '[{"CFBundleURLName":"Web","CFBundleURLSchemes":["http","https"]}]' "$info"
    codesign --force --sign - "$bundle"
    "$register" -f "$bundle"
}
identifier=com.example.viareto.sandbox-browser
shared_id=com.example.viareto.sandbox-share
browser Browser "$identifier" links
browser Shared "$shared_id" shared

# A saved rule with a profile from another edition must report the problem
# and still deliver the link exactly once.
cat >"$data/settings.json" <<END
{
  "schema_version": 1,
  "primary": { "type": "browser", "browser": "$identifier" },
  "links": { "expand": false },
  "history": { "keep": true },
  "rules": [{
    "id": "sharing", "name": "Share",
    "matchers": [{ "type": "channel", "values": ["share"] }],
    "target": { "type": "browser", "browser": "$shared_id" }
  }, {
    "id": "stale", "name": "Old profile",
    "matchers": [{ "type": "domain", "values": ["saved.example"] }],
    "target": { "type": "browser", "browser": "$identifier", "profile": "OldProfile" }
  }]
}
END
first=https://plain.example/one
second=https://saved.example/two
printf '%s\n' "$first" "$second" >"$work/expected"
send() {
    "$program" "$1" || return 1
    received "$1"
}
received() {
    for _ in {1..100}; do
        if grep -qxF "$1" "$work/links" 2>/dev/null; then return; fi
        sleep 0.2
    done
    echo "The test browser did not receive $1" >&2
    return 1
}
send "$first"
send "$second" 2>"$work/notice" || { cat "$work/notice"; exit 1; }
grep -F 'OldProfile' "$work/notice"
grep -qF "$first" "$data/history.json"
grep -qF "$second" "$data/history.json"
sleep 1
diff -u "$work/expected" "$work/links"
echo "The sandboxed application opened both links once and reported the unavailable profile."

# Open the installed bundle before the first share request without changing
# the default browser.
before=https://plain.example/before
printf '%s\n' "$before" >>"$work/expected"
open -gj -a "$installed" "$before"
received "$before"
pluginkit -a "$extension"
pluginkit -e use -i com.stokaro.viareto.share

xcrun swiftc -parse-as-library -target "$(uname -m)-apple-macosx14.0" -warnings-as-errors \
    xtask/src/check-sandbox-share.swift -o "$work/share-check"
if ! "$work/share-check" "$work"; then
    pluginkit -mAvvv -i com.stokaro.viareto.share >&2 || true
    exit 1
fi

# Require the share rule for all three addresses, including the query and
# fragment of the first one. A duplicate in either browser fails the test.
printf '%s\n' 'https://one.example/share?x=1&n=2#last' \
    https://two.example/share https://three.example/share >"$work/from-share"
sleep 1
diff -u "$work/expected" "$work/links"
diff -u <(sort "$work/from-share") <(sort "$work/shared")
jq -r --arg browser "$shared_id" '.links[] | select(.target.browser == $browser) | .link' \
    "$data/history.json" | sort >"$work/history"
diff -u <(sort "$work/from-share") "$work/history"
echo "The sandboxed Share extension delivered each link once through the share rule."

# A sandbox with a test entry point can call the Swift actions directly.
# Both copies it starts inherit that sandbox, including the private socket.
# The installed application and the signed helper in it stay untouched.
action_id=com.example.viareto.action-test
action_home="$HOME/Library/Containers/$action_id/Data"
[[ ! -e $action_home ]] || { echo "The action container already exists" >&2; exit 1; }
action_folder="$action_home/Library/Application Support/Viareto"
host="$work/Actions.app"
bin="$host/Contents/MacOS"
mkdir -p "$bin"
info="$host/Contents/Info.plist"
plutil -create xml1 "$info"
plutil -insert CFBundleIdentifier -string "$action_id" "$info"
plutil -insert CFBundleExecutable -string Actions "$info"
plutil -insert CFBundlePackageType -string APPL "$info"
plutil -insert LSUIElement -bool true "$info"
for copy in viareto viareto-cli; do
    cp "$app/Contents/MacOS/$copy" "$bin/$copy"
    codesign --force --sign - --entitlements apps/viareto/macos/Helper.entitlements "$bin/$copy"
done
xcrun swiftc -parse-as-library -target "$(uname -m)-apple-macosx13.0" -D VIARETO_HOSTED \
    -warnings-as-errors crates/platform-macos/shortcuts/{Actions,Application,Browsers,FocusFilter}.swift \
    xtask/src/check-sandbox-actions.swift -o "$bin/Actions"
codesign --force --sign - --entitlements apps/viareto/macos/Sandbox.entitlements "$host"
codesign --verify --deep --strict "$host"
"$bin/Actions"
action_link='https://actions.example/one?test=1#end'
received "$action_link"
printf '%s\n' "$action_link" >>"$work/expected"
sleep 1
diff -u "$work/expected" "$work/links"
diff -u <(sort "$work/from-share") <(sort "$work/shared")
jq -e --arg link "$action_link" '[.links[] | select(.link == $link)] | length == 1' \
    "$action_folder/history.json" >/dev/null
echo "The sandboxed action delivered one link, once."

# Exercise the sandbox helper as a separate test application. Only the copy
# gets the app entitlements. In the actual bundle the helper inherits them.
# An in-container directory needs no file panel or access to personal files.
probe_id=com.example.viareto.folder-test
probe_home="$HOME/Library/Containers/$probe_id/Data"
[[ ! -e "$probe_home" ]] || { echo "The probe container already exists" >&2; exit 1; }
bundle="$work/FolderTest.app"
probe="$bundle/Contents/MacOS/FolderTest"
mkdir -p "$bundle/Contents/MacOS"
cp "$app/Contents/MacOS/viareto-cli" "$probe"
info="$bundle/Contents/Info.plist"
plutil -create xml1 "$info"
plutil -insert CFBundleIdentifier -string "$probe_id" "$info"
plutil -insert CFBundleExecutable -string FolderTest "$info"
plutil -insert CFBundlePackageType -string APPL "$info"
codesign --force --sign - --entitlements apps/viareto/macos/Sandbox.entitlements "$bundle"
codesign --verify --strict "$bundle"
"$probe" --version
[[ -d "$probe_home" ]] || { echo "No probe container" >&2; exit 1; }
probe_folder=$(mktemp -d "$probe_home/ViaretoProbe.XXXXXX")
chosen="$probe_folder/Chosen Folder"
local_data="$probe_folder/Local"
mkdir "$chosen" "$local_data"
export VIARETO_DATA_DIR=$local_data
echo '{"schema_version":1,"alternative":{"type":"browser","browser":"com.example.other"}}' >"$local_data/settings.json"
"$probe" settings folder "$chosen"
jq -e '.grant | type == "string" and length > 0' "$local_data/shared.json" >/dev/null
cp "$chosen/viareto.json" "$work/before"
"$probe" alternative set --prompt
"$probe" settings folder --json | jq -e '.problem == null' >/dev/null
if cmp -s "$work/before" "$chosen/viareto.json"; then
    echo "The new process did not update the folder" >&2
    exit 1
fi
jq -e 'has("grant") | not' "$chosen/viareto.json" >/dev/null
"$probe" settings export | jq -e '.alternative.type == "prompt" and (has("grant") | not)' >/dev/null
# A bookmark can follow a move. A second folder can also take its
# place. Keep changes local until the user chooses the folder again.
mv "$chosen" "$chosen.moved"
mkdir "$chosen"
cp "$chosen.moved/viareto.json" "$work/current"
"$probe" primary set --prompt
"$probe" settings folder --json | jq -e '.problem | type == "string" and length > 0' >/dev/null
"$probe" settings export | jq -e '.primary.type == "prompt" and .alternative.type == "prompt"' >/dev/null
cmp "$work/current" "$chosen.moved/viareto.json"
[[ ! -e "$chosen/viareto.json" ]]
echo "Both folders were left alone. Local settings still work."
"$probe" settings folder --off
[[ ! -e "$local_data/shared.json" && -f "$local_data/settings.json" ]]
jq -e 'has("grant") | not' "$local_data/settings.json" >/dev/null
echo "Another process reopened the settings folder. The grant stayed local and was removed."
