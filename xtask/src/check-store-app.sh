#!/bin/bash
# The edition that the Mac App Store sells, from `cargo xtask store-app`, with the
# local store of Xcode, on a disposable Mac only. It presses the buttons in the
# settings and sends links to three browsers made for the check: in the free mode,
# in the trial, with a purchase and after a restart.
set -euo pipefail

if [[ ${RUNNER_OS:-} != macOS || ${RUNNER_ENVIRONMENT:-} != github-hosted || ${VIARETO_TEST_SCREEN:-} != 1 ]]; then
    echo "The store test needs an unused GitHub-hosted Mac." >&2
    exit 1
fi

unset VIARETO_DATA_DIR
app=$1
pictures=${2:-}
container="$HOME/Library/Containers/com.stokaro.viareto/Data"
data="$container/Library/Application Support/Viareto"
[[ ! -e "$data/settings.json" ]] || { echo "Somebody uses this Viareto" >&2; exit 1; }
work=$(mktemp -d "/Applications/ViaretoStore.XXXXXX")
installed="$work/Viareto.app"
program="$installed/Contents/MacOS/viareto"
register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
cleanup() {
    /usr/bin/pkill -f "^$work/" || true
    for bundle in "$work"/*.app; do "$register" -u "$bundle" || true; done
    # The store can leave a receipt that belongs to root.
    rm -rf "$data" "$work" 2>/dev/null || sudo -n rm -rf "$work"
}
trap cleanup EXIT

browser() {
    local bundle="$work/$1.app" info
    cat >"$work/browser.applescript" <<END
on open location link
    do shell script "echo $1 " & quoted form of link & " >> '$work/links'"
end open location
END
    osacompile -s -o "$bundle" "$work/browser.applescript"
    info=$bundle/Contents/Info.plist
    plutil -replace CFBundleIdentifier -string "com.example.viareto.store-$1" "$info"
    plutil -replace LSUIElement -bool true "$info"
    plutil -replace CFBundleURLTypes -json '[{"CFBundleURLName":"Web","CFBundleURLSchemes":["http","https"]}]' "$info"
    codesign --force --sign - "$bundle"
    "$register" -f "$bundle"
}
browser first
browser second
browser third

# The local store knows a program by its identifier from its next start on, and
# takes only one that a debugger may look into.
VIARETO_STORE_HOST=com.stokaro.viareto bash xtask/src/check-store.sh
ditto "$app" "$installed"
cp apps/viareto/macos/Sandbox.entitlements "$work/debug.entitlements"
plutil -insert 'com\.apple\.security\.get-task-allow' -bool true "$work/debug.entitlements"
codesign --force --sign - --options runtime --entitlements "$work/debug.entitlements" "$installed"
codesign --verify --deep --strict "$installed"
"$register" -f "$installed"
"$program" --version
[[ -d $container ]] || { echo "No App Sandbox container" >&2; exit 1; }
mkdir -p "$data"
cat >"$data/settings.json" <<'END'
{
  "schema_version": 1,
  "language": "en",
  "primary": { "type": "browser", "browser": "com.example.viareto.store-first" },
  "links": { "expand": false },
  "browsers": [
    { "target": { "type": "browser", "browser": "com.example.viareto.store-first" }, "shown": true },
    { "target": { "type": "browser", "browser": "com.example.viareto.store-second" }, "shown": true },
    { "target": { "type": "browser", "browser": "com.example.viareto.store-third" }, "shown": true }
  ],
  "rules": [{
    "id": "third", "name": "Links for the third",
    "matchers": [{ "type": "domain", "values": ["rule.example"] }],
    "target": { "type": "browser", "browser": "com.example.viareto.store-third" }
  }]
}
END
xcrun swiftc -warnings-as-errors xtask/src/check-browser-profiles.swift -o "$work/driver"
drive() { "$work/driver" "$installed" "$@"; }
shoot() { if [[ -n $pictures ]]; then /usr/sbin/screencapture -x "$pictures/$1.png"; fi; }

touch "$work/expected" "$work/links"
number=0
# A link has to come once, and to this browser.
send() {
    number=$((number + 1))
    local link="https://rule.example/$number"
    open -gj -a "$installed" "$link"
    for _ in {1..100}; do
        if grep -qF " $link" "$work/links"; then break; fi
        sleep 0.2
    done
    sleep 1
    echo "$1 $link" >>"$work/expected"
    diff -u "$work/expected" "$work/links"
}

# Asks as an action of Shortcuts does, over the socket of the application.
cat >"$work/act.py" <<'END'
import json, socket, sys
line = socket.socket(socket.AF_UNIX)
line.settimeout(60)
line.connect(sys.argv[1])
reader = line.makefile()
line.sendall((json.dumps({"version": 5, "command": sys.argv[2:], "input": ""}) + "\n").encode())
ready = reader.readline()
assert ready.startswith("ready "), ready
line.sendall(b"yours\n")
answer = json.loads(reader.readline())
print(answer["status"], answer["problem"])
sys.exit(answer["status"])
END
act() { python3 -I "$work/act.py" "$container/.viareto/links.sock" "$@"; }
third=(--app com.example.viareto.store-third)
# The link has to wait in the picker, which offers the two browsers only.
chosen() {
    number=$((number + 1))
    local link="https://rule.example/$number" browser=$1
    shift
    act open "$@" --json -- "$link"
    drive see "$browser"
    drive missing third
    drive press "$browser"
    for _ in {1..100}; do
        if grep -qF " $link" "$work/links"; then break; fi
        sleep 0.2
    done
    sleep 1
    echo "$browser $link" >>"$work/expected"
    diff -u "$work/expected" "$work/links"
}

send first
echo "The free mode opens a link and leaves the rule out."
open -a "$installed"
drive press Done
chosen second "${third[@]}"
chosen first
if act start "${third[@]}" --json; then echo "An action started the third browser" >&2; exit 1; fi
echo "An action of Shortcuts has the same two browsers and no rule."

# A terminal is no way around it either.
quit() {
    /usr/bin/pkill -f "^$program" || true
    for _ in {1..50}; do pgrep -f "^$program" >/dev/null || break; sleep 0.1; done
}
if "$installed/Contents/MacOS/viareto-cli" --version 2>/dev/null; then
    echo "The command-line program runs outside its sandbox" >&2
    exit 1
fi
quit
if "$program" --resident; then echo "The program stayed without its application" >&2; exit 1; fi
typed() {
    number=$((number + 1))
    "$program" "https://rule.example/$number" || true
    sleep 2
    echo "$1 https://rule.example/$number" >>"$work/expected"
    diff -u "$work/expected" "$work/links"
}
typed first
echo "A terminal has the same limit."
open -a "$installed"
sleep 2
open -a "$installed"
drive press General
drive see "One payment, no subscription."
shoot offer
drive press "Start Free Trial"
drive see "All features are available until"
send third
echo "The trial applies the rule."
drive press "Buy for \$1.00"
drive see "Thank you for buying Viareto!"
shoot owned
send third
number=$((number + 1))
act open "${third[@]}" --json -- "https://plain.example/$number"
sleep 2
echo "third https://plain.example/$number" >>"$work/expected"
diff -u "$work/expected" "$work/links"
quit
typed third
# The link itself starts the application now.
send third
open -a "$installed"
drive press General
drive see "Thank you for buying Viareto!"
drive missing "Start Free Trial"
jq -e '[paths | map(tostring) | join(".")] | any(test("trial|purchase|owned|store\\."; "i")) | not' "$data/settings.json" >/dev/null
echo "The purchase counts at once, after a restart and outside the settings."
