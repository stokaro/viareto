#!/bin/bash
# Updates an older build of the direct download to this one, on a disposable Mac
# only. A local server stands for the website and GitHub. It notes each request.
#
# usage: check-updates.sh IMAGE WEBSITE PICTURES
#
# IMAGE is the unsigned test image and WEBSITE the folder that `update-feed`
# has made for it. PICTURES gets the screen after the important steps.
set -euo pipefail

if [[ ${RUNNER_OS:-} != macOS || ${RUNNER_ENVIRONMENT:-} != github-hosted || ${VIARETO_TEST_SCREEN:-} != 1 ]]; then
    echo "The update test needs an unused GitHub-hosted Mac." >&2
    exit 1
fi

image=$1
website=$2
pictures=$3
data="$HOME/Library/Application Support/Viareto"
[[ ! -e $data ]] || { echo "Somebody uses this Viareto" >&2; exit 1; }
tools=$(echo "${CARGO_TARGET_DIR:-target}"/sparkle/*/bin)
work=$(mktemp -d "/Applications/ViaretoUpdates.XXXXXX")
installed="$work/Viareto.app"
program="$installed/Contents/MacOS/viareto"
browser="/Applications/Viareto Test Browser updates.app"
register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
agent=/System/Library/CoreServices/CoreServicesUIAgent.app
server=
mkdir -p "$pictures"
cleanup() {
    local result=$?
    if [[ $result != 0 ]]; then
        screencapture -x "$pictures/failure.png" || true
        cat "$work/requests" "$work/links" 2>/dev/null || true
        log show --last 5m --predicate 'process == "viareto" OR process == "Autoupdate" OR process == "Updater"' \
            --style compact 2>/dev/null | grep -i sparkle | tail -40 || true
    fi
    /usr/bin/pkill -f "^$work/" || true
    /usr/bin/pkill -f "^$browser/" || true
    if [[ -n $server ]]; then kill "$server" 2>/dev/null || true; fi
    hdiutil detach -quiet "$work/volume" 2>/dev/null || true
    "$register" -u "$installed" 2>/dev/null || true
    rm -rf "$work" "$browser" "$data"
    defaults delete com.stokaro.viareto 2>/dev/null || true
}
trap cleanup EXIT
fail() { echo "$1" >&2; exit 1; }
note() { echo "ok $1"; }
# wait_for SECONDS COMMAND...
wait_for() {
    local until=$((SECONDS + $1))
    shift
    while ! "$@" >/dev/null 2>&1; do
        if ((SECONDS >= until)); then "$@" || true; return 1; fi
        sleep 0.5
    done
}
driver() { "$work/driver" "$installed" "$@"; }
picture() { screencapture -x "$pictures/$1.png"; }

echo "Testing updates on macOS $(sw_vers -productVersion) $(uname -m)"
swiftc -warnings-as-errors xtask/src/check-browser-profiles.swift -o "$work/driver"

# What the server has: the real files, a damaged image, a feed with another
# signature, and a feed that somebody has changed.
name=$(basename "$image")
for site in good damaged foreign changed; do
    mkdir "$work/$site"
    cp "$website"/updates/* "$image" "$work/$site/"
done
python3 -I - "$work/damaged/$name" <<'END'
import os, sys
with open(sys.argv[1], "r+b") as image:
    image.seek(os.path.getsize(sys.argv[1]) // 2)
    byte = image.read(1)
    image.seek(-1, 1)
    image.write(bytes([byte[0] ^ 1]))
END
head -c 32 /dev/urandom | base64 >"$work/other-key"
"$tools/sign_update" --ed-key-file "$work/other-key" "$work/foreign/mac.xml"
sed -i '' 's/<title>/<title>A /' "$work/changed/mac.xml"
cat >"$work/server.py" <<'END'
import functools, http.server, json, sys
folder, log = sys.argv[1:]
class Site(http.server.SimpleHTTPRequestHandler):
    def parse_request(self):
        fine = super().parse_request()
        if fine:
            with open(log, "a") as requests:
                line = {"method": self.command, "path": self.path, "headers": dict(self.headers)}
                requests.write(json.dumps(line) + "\n")
        return fine
    def log_message(self, *_):
        pass
handler = functools.partial(Site, directory=folder)
http.server.ThreadingHTTPServer(("localhost", 8043), handler).serve_forever()
END
touch "$work/requests"
serve() { ln -sfn "$work/$1" "$work/site"; }
serve good
python3 -I "$work/server.py" "$work/site" "$work/requests" &
server=$!
wait_for 20 curl -sf -o /dev/null http://localhost:8043/mac.xml || fail "The server does not answer"
: >"$work/requests"

# The older build is this one with another number. Only the last signature
# changes, as the framework and the extensions are the same.
mkdir "$work/volume"
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$work/volume" "$image"
ditto "$work/volume/Viareto.app" "$installed"
hdiutil detach -quiet "$work/volume"
new=$(plutil -extract CFBundleShortVersionString raw "$installed/Contents/Info.plist")
old=0.9.0
for key in CFBundleShortVersionString CFBundleVersion; do
    plutil -replace "$key" -string "$old" "$installed/Contents/Info.plist"
done
codesign --force --sign - --options runtime --entitlements release/paddle/Test.entitlements "$installed"
codesign --verify --deep --strict "$installed"
"$register" -f "$installed"
version() { plutil -extract CFBundleShortVersionString raw "$installed/Contents/Info.plist"; }
is_version() { [[ $(version) == "$1" ]] || { version; return 1; }; }

# A browser that writes down what it gets.
cat >"$work/browser.applescript" <<END
on open location link
    do shell script "echo " & quoted form of link & " >> '$work/links'"
end open location
END
osacompile -s -o "$browser" "$work/browser.applescript"
plutil -replace CFBundleIdentifier -string com.example.updates "$browser/Contents/Info.plist"
plutil -replace LSUIElement -bool true "$browser/Contents/Info.plist"
plutil -replace CFBundleURLTypes -json '[{"CFBundleURLName":"Web","CFBundleURLSchemes":["http","https"]}]' \
    "$browser/Contents/Info.plist"
codesign --force --sign - "$browser"
"$register" -f "$browser"
mkdir -p "$data"
cat >"$data/settings.json" <<'END'
{
  "schema_version": 1,
  "language": "en",
  "primary": { "type": "browser", "browser": "com.example.updates" },
  "links": { "expand": false },
  "browsers": [{ "target": { "type": "browser", "browser": "com.example.updates" }, "shown": true }]
}
END
touch "$work/links"
arrived() { [[ $(grep -cxF "$1" "$work/links") == 1 ]] || { cat "$work/links"; return 1; }; }
# As a click does: macOS decides which application gets the link.
click() { open "$1" && wait_for 40 arrived "$1"; }
default_browser() {
    osascript -l JavaScript -e 'ObjC.import("AppKit");
        $.NSWorkspace.sharedWorkspace.URLForApplicationToOpenURL($.NSURL.URLWithString("https://a.example/")).path.js'
}
is_default() { [[ $(default_browser) == "$installed" ]] || { default_browser; return 1; }; }
running() { /usr/bin/pgrep -f "^$program\$|^$program "; }
is_running_once() { [[ $(running | wc -l | tr -d ' ') == 1 ]] || { running; return 1; }; }
settings() { open -a "$installed"; driver see "Check for updates automatically"; }

# The first start. Viareto becomes the default browser, as the user wants it.
open -a "$installed"
driver press "Done"
settings
# Free mode offers two other browsers. What the user has has to last, too.
driver press "Start 14-Day Free Trial"
driver see "All features are available until"
driver press "Make Default…"
"$work/driver" "$agent" press 'Use “Viareto”'
wait_for 20 is_default || fail "Viareto is not the default browser"
click https://a.example/before || fail "No link arrives before the update"
note "the older build is the default browser and opens links"
[[ ! -s $work/requests ]] || fail "It asked the server before the user wanted that"
note "nothing is asked before the user wants it"

requested() { jq -r .path "$work/requests" | grep -qxF "$1"; }
check() {
    : >"$work/requests"
    settings
    driver press "$1"
}
still_works() {
    is_version "$old" || fail "The version changed"
    codesign --verify --deep --strict "$installed" || fail "The application is damaged"
    click "https://a.example/after-$1" || fail "No link arrives after $1"
    is_running_once || fail "Viareto does not run once"
}
for site in foreign changed; do
    serve "$site"
    check "Check Now…"
    driver see "Update Error"
    picture "$site"
    if requested "/$name"; then fail "It took an image from a feed without the right signature"; fi
    driver press "Cancel Update"
    still_works "$site"
    note "a feed that is $site offers nothing"
done

serve damaged
check "Check Now…"
driver press "Install Update"
driver see "Update Error"
requested "/$name" || fail "It did not get the damaged image"
picture damaged
driver press "Cancel Update"
still_works damaged
note "a damaged image is not installed"

# On a later start it asks whether it may look by itself. It looks right after
# the answer, when the last check was long ago, and not before.
serve good
/usr/bin/pkill -f "^$program"
wait_for 20 eval '! running' || fail "Viareto does not end"
defaults delete com.stokaro.viareto SULastCheckTime
: >"$work/requests"
open -gj -a "$installed"
wait_for 150 driver see "Check Automatically" || fail "It does not ask whether it may look"
[[ ! -s $work/requests ]] || fail "It looked before the answer"
picture question
driver press "Check Automatically"
wait_for 30 requested /mac.xml || fail "It does not look by itself"
note "it asks whether it may look by itself"

# What it finds then does not come to the front.
sleep 5
driver missing "Install Update"
settings
driver see "Viareto $new is available"
driver scroll 1
sleep 1
picture found
note "a new version that it finds by itself waits for the user"

# The user installs it while a link waits for an answer.
driver press "Show Update…"
driver see "Install Update"
driver see "Last check: Today"
sleep 2
picture offer
driver press "Install Update"
driver see "Install and Relaunch"
picture ready
open 'viareto:open?url=https%3A%2F%2Fa.example%2Fwaits&prompt'
driver see "Always use my choice for a.example"
before=$(running)
driver press "Install and Relaunch"
sleep 5
[[ $(running) == "$before" ]] || fail "Viareto ended while the picker was open"
is_version "$old" || fail "It was replaced while the picker was open"
picture waits
note "it does not end while the picker is open"
driver use "Viareto Test Browser updates"
wait_for 40 arrived https://a.example/waits || fail "The link that waited is lost"
wait_for 60 is_version "$new" || fail "The new version is not installed"
wait_for 30 is_running_once || fail "The new version does not run"
[[ $(running) != "$before" ]] || fail "The old program still runs"
note "the new version is installed and runs"

codesign --verify --deep --strict "$installed"
is_default || fail "Viareto is not the default browser any more"
click https://a.example/new || fail "No link arrives after the update"
[[ $(jq -r .primary.browser "$data/settings.json") == com.example.updates ]] || fail "The settings are gone"
settings
driver see "All features are available until"
driver press "Check Now…"
driver see "up to date"
picture updated
note "it is still the default browser, with its settings and its trial, and up to date"
[[ -z $(sort "$work/links" | uniq -d) ]] || fail "A link came twice"

# Everything that the server learned since the good files were there.
python3 -I - "$work/requests" "$name" "$old" "$new" <<'END'
import json, re, sys
log, image, old, new = sys.argv[1:]
notes = image.removesuffix(".dmg")
paths = {"/mac.xml", "/" + image, f"/{notes}.en.md", f"/{notes}.ru.md"}
known = {"host", "user-agent", "accept", "accept-language", "accept-encoding",
         "connection", "cache-control", "pragma", "if-modified-since", "range", "priority"}
requests = [json.loads(line) for line in open(log)]
assert requests, "no request"
for request in requests:
    headers = {key.lower(): value for key, value in request["headers"].items()}
    assert request["method"] == "GET" and request["path"] in paths, request
    assert set(headers) <= known, request
    agent = headers["user-agent"]
    assert re.fullmatch(rf"Viareto/({re.escape(old)}|{re.escape(new)})( .*)?", agent), agent
print(json.dumps(requests[0]))
print(sorted({request["path"] for request in requests}))
END
note "the server saw the versions of Viareto and Sparkle, and nothing about the user"
