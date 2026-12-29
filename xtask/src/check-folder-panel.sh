#!/bin/bash
# Open one system folder panel, on a fresh and otherwise unused runner only.
set -euo pipefail

if [[ ${RUNNER_OS:-} != macOS || ${RUNNER_ENVIRONMENT:-} != github-hosted || ${VIARETO_TEST_SCREEN:-} != 1 ]]; then
    echo "The folder panel test needs an unused GitHub-hosted Mac." >&2
    exit 1
fi

echo "Testing the system folder panel on macOS $(sw_vers -productVersion) $(uname -m)"
identifier=com.example.viareto.panel-test
container="$HOME/Library/Containers/$identifier"
[[ ! -e $container && ! -L $container ]] || { echo "Test container in use" >&2; exit 1; }
state="$container/Data/State"
outside=
child=
work=$(mktemp -d "/Applications/ViaretoPanel.XXXXXX")
app="$work/FolderPanel.app"
register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
cleanup() {
    if [[ -n $child ]]; then
        kill "$child" 2>/dev/null || true
        wait "$child" 2>/dev/null || true
    fi
    if [[ -d $app ]]; then "$register" -u "$app" || true; fi
    if [[ -n $outside ]]; then rm -rf "$outside"; fi
    if [[ -d $state ]]; then rm -rf "$state"; fi
    rm -rf "$work"
}
trap cleanup EXIT

# Keep the ordinary CLI, its inherited entitlements and all release products
# unchanged. AppKit runs the window test in a separate sandbox.
unset VIARETO_DATA_DIR
export VIARETO_PANEL_HOME=$HOME
outside=$(mktemp -d "$HOME/ViaretoExternal.XXXXXXXX")
name=${outside##*/}
chosen="$outside/Chosen Folder"
neighbor="$outside/Sibling"
mkdir "$chosen" "$neighbor"
printf chosen > "$chosen/marker"
printf other > "$neighbor/marker"

cargo test --locked --no-run -p viareto --test windows \
    --features probe,viareto-system/mac-app-sandbox,viareto-platform-macos/mac-app-sandbox --message-format=json-render-diagnostics >"$work/build"
built=$(jq -er 'select(.reason == "compiler-artifact" and .target.name == "windows" and .executable != null) | .executable' "$work/build")
[[ -x $built ]]
executable="$app/Contents/MacOS/FolderPanel"
mkdir -p "$app/Contents/MacOS"
cp "$built" "$executable"
info="$app/Contents/Info.plist"
plutil -create xml1 "$info"
plutil -insert CFBundleIdentifier -string "$identifier" "$info"
plutil -insert CFBundleExecutable -string FolderPanel "$info"
plutil -insert CFBundlePackageType -string APPL "$info"
codesign --force --sign - --entitlements apps/viareto/macos/Sandbox.entitlements "$app"
codesign --verify --strict "$app"
swiftc -warnings-as-errors xtask/src/check-folder-panel.swift -o "$work/confirm"

"$executable" folder-panel choose "$name" >"$work/choose" &
child=$!
for ((i = 0; i < 200; i++)); do
    if [[ -s $state/ready ]]; then break; fi
    kill -0 "$child" 2>/dev/null || break
    sleep 0.1
done
[[ -s $state/ready ]] || { echo "No system folder panel was ready" >&2; exit 1; }
"$work/confirm" "$child" "$app"
# The driver can only request a press. Require the application to get
# the actual selection and complete the permission checks on its own.
wait "$child"
child=
grep -Fx 'The selection released access in the original process.' "$work/choose"
grep -Fx 'Passed external folder test: choose' "$work/choose"
shared="$chosen/viareto.json"
# Check both the field and the contents. A grant must not travel under
# another name inside the shared document.
check_scope() {
    jq -e --slurpfile local "$state/shared.json" '
        ($local[0].grant | type == "string" and length > 0) and
        all(.. | objects; has("grant") | not) and
        all(.. | strings; contains($local[0].grant) | not)
    ' "$shared" >/dev/null
}
check_scope
cp "$shared" "$work/before"

"$executable" folder-panel reopen "$name" | grep -Fx 'Passed external folder test: reopen'
if cmp -s "$work/before" "$shared"; then
    echo "The second launch did not update the external settings" >&2
    exit 1
fi
check_scope
cp "$shared" "$work/after"
"$executable" folder-panel disconnect "$name" | grep -Fx 'Passed external folder test: disconnect'
[[ ! -e $state/shared.json ]]
jq -e '.primary.type == "prompt" and all(.. | objects; has("grant") | not)' "$state/settings.json" >/dev/null
cmp "$work/after" "$shared"
"$executable" folder-panel disconnected "$name" | grep -Fx 'Passed external folder test: disconnected'
cmp "$work/after" "$shared"
[[ $(cat "$neighbor/marker") == other && ! -e $neighbor/viareto.json ]]
echo "An external folder chosen with AppKit survived a restart. Its neighbor remained inaccessible."
