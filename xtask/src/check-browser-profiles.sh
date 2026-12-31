#!/bin/bash
# The sandboxed application and the real Chrome, on a disposable Mac only. It
# makes two profiles, gives access to them in the panel of the system and opens
# links in both. A local page notes the language of the profile that asked.
set -euo pipefail

if [[ ${RUNNER_OS:-} != macOS || ${RUNNER_ENVIRONMENT:-} != github-hosted || ${VIARETO_TEST_SCREEN:-} != 1 ]]; then
    echo "The profile test needs an unused GitHub-hosted Mac." >&2
    exit 1
fi

unset VIARETO_DATA_DIR
app=$1
pictures=${2:-}
chrome="/Applications/Google Chrome.app"
[[ -d $chrome ]] || { echo "Chrome is not installed" >&2; exit 1; }
profiles="$HOME/Library/Application Support/Google/Chrome"
[[ ! -e "$profiles/Local State" ]] || { echo "Somebody uses this Chrome" >&2; exit 1; }
container="$HOME/Library/Containers/com.stokaro.viareto/Data"
data="$container/Library/Application Support/Viareto"
[[ ! -e "$data/settings.json" ]] || { echo "Somebody uses this Viareto" >&2; exit 1; }
work=$(mktemp -d "/Applications/ViaretoProfiles.XXXXXX")
installed="$work/Viareto.app"
program="$installed/Contents/MacOS/viareto"
register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
server=
cleanup() {
    /usr/bin/pkill -f "^$work/" || true
    /usr/bin/pkill -f "^$chrome/Contents/MacOS/" || true
    if [[ -n $server ]]; then kill "$server" 2>/dev/null || true; fi
    if [[ -d $installed ]]; then "$register" -u "$installed" || true; fi
    rm -rf "$data" "$profiles" "$work"
}
trap cleanup EXIT
echo "Testing profiles on macOS $(sw_vers -productVersion) with Chrome $(plutil -extract CFBundleShortVersionString raw "$chrome/Contents/Info.plist")"

# As after the user has opened Chrome for the first time.
sudo xattr -dr com.apple.quarantine "$chrome" || true
/usr/bin/pkill -f "^$chrome/Contents/MacOS/" || true
mkdir -p "$profiles/Default" "$profiles/Profile 1"
touch "$profiles/First Run"
echo '{"profile":{"info_cache":{"Default":{"name":"Household"},"Profile 1":{"name":"Office"}},"last_used":"Default"}}' >"$profiles/Local State"
echo '{"intl":{"accept_languages":"cs","selected_languages":"cs"}}' >"$profiles/Default/Preferences"
echo '{"intl":{"accept_languages":"fr","selected_languages":"fr"}}' >"$profiles/Profile 1/Preferences"

cat >"$work/server.py" <<'END'
import http.server, sys
class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if "favicon" not in self.path:
            with open(sys.argv[1], "a") as log:
                log.write((self.headers.get("Accept-Language") or "-")[:2] + " " + self.path + "\n")
        self.send_response(200)
        self.end_headers()
        self.wfile.write(b"<title>Page</title>")
    def log_message(self, *_):
        pass
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page)
open(sys.argv[2], "w").write(str(server.server_port))
server.serve_forever()
END
python3 -I "$work/server.py" "$work/pages" "$work/port" &
server=$!
for _ in {1..100}; do [[ -s $work/port ]] && break; sleep 0.1; done
port=$(cat "$work/port")

ditto "$app" "$installed"
codesign --verify --deep --strict "$installed"
"$register" -f "$installed"
# The system makes the container with the first start.
"$program" --version
[[ -d $container ]] || { echo "No App Sandbox container" >&2; exit 1; }
swiftc -warnings-as-errors xtask/src/check-browser-profiles.swift -o "$work/driver"
mkdir -p "$data"
cat >"$data/settings.json" <<END
{
  "schema_version": 1,
  "language": "en",
  "primary": { "type": "browser", "browser": "com.google.Chrome", "profile": "Default" },
  "links": { "expand": false },
  "rules": [{
    "id": "office", "name": "Links from work",
    "matchers": [{ "type": "domain", "values": ["office.localhost"] }],
    "target": { "type": "browser", "browser": "com.google.Chrome", "profile": "Profile 1" }
  }]
}
END

touch "$work/expected"
# Each link has to come once, in the language of its profile.
send() {
    local language=$1 link=$2 path=/${2#http://*/}
    echo "$language $path" >>"$work/expected"
    open -gj -a "$installed" "$link"
    for _ in {1..300}; do
        if grep -qF " $path" "$work/pages" 2>/dev/null; then break; fi
        sleep 0.2
    done
    sleep 1
    diff -u "$work/expected" "$work/pages"
}
picture() {
    if [[ -n $pictures ]]; then mkdir -p "$pictures"; screencapture -x "$pictures/$1.png"; fi
}

# Nobody has given access yet. The profiles from the settings count all the
# same, and Chrome does not run.
send fr "http://office.localhost:$port/cold?a=1&b=%20x"
send cs "http://home.localhost:$port/warm"
send fr "http://office.localhost:$port/again"
[[ ! -e "$data/access.json" ]]

# The user gives access in the panel of the system, after the window of the
# first start.
open -a "$installed"
"$work/driver" "$installed" press "Done"
sleep 1
open -a "$installed"
"$work/driver" "$installed" press "Browsers"
"$work/driver" "$installed" see "Allow Google Chrome…"
picture ask
"$work/driver" "$installed" missing "Office"
"$work/driver" "$installed" press "Allow Google Chrome…"
"$work/driver" "$installed" see "Allow"
sleep 1
picture panel
"$work/driver" "$installed" press "Allow"
"$work/driver" "$installed" see "Office"
"$work/driver" "$installed" see "Household"
"$work/driver" "$installed" missing "Allow Google Chrome…"
picture allowed
[[ $(jq -r '.folders | keys[]' "$data/access.json") == "$profiles" ]]
send fr "http://office.localhost:$port/allowed"

# The permission is still there after a restart.
/usr/bin/pkill -f "^$program" || true
for _ in {1..50}; do /usr/bin/pgrep -f "^$program" >/dev/null || break; sleep 0.2; done
# It starts in the menu bar, and the second time it shows its settings.
open -gj -a "$installed"
sleep 3
open -a "$installed"
"$work/driver" "$installed" press "Browsers"
"$work/driver" "$installed" see "Office"
"$work/driver" "$installed" missing "Allow Google Chrome…"
send cs "http://home.localhost:$port/restarted"

# The files with the links are private, and no name says anything about them.
links="$container/tmp/Viareto Links"
[[ $(find "$links" -name '*.crwebloc' | wc -l) -gt 0 ]]
[[ -z $(find "$links" -name '*localhost*') ]]
[[ -z $(find "$links" -type f ! -perm 600) ]]
echo "The sandboxed application opened each link once in its profile of Chrome, before and after it got access to the list."
