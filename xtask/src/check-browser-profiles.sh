#!/bin/bash
# The sandboxed application with the real Chrome, Firefox and Edge, on a disposable
# Mac only. It makes two profiles in each, gives access to them in the panel of the
# system and opens links in them. A local page notes the language of the profile
# that asked. Firefox and Edge need the script that the user lets Viareto save.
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
firefox=/Applications/Firefox.app
[[ -d $firefox ]] || { echo "Firefox is not installed" >&2; exit 1; }
foxes="$HOME/Library/Application Support/Firefox"
[[ ! -e "$foxes/profiles.ini" ]] || { echo "Somebody uses this Firefox" >&2; exit 1; }
edge="/Applications/Microsoft Edge.app"
[[ -d $edge ]] || { echo "Edge is not installed" >&2; exit 1; }
edges="$HOME/Library/Application Support/Microsoft Edge"
[[ ! -e "$edges/Local State" ]] || { echo "Somebody uses this Edge" >&2; exit 1; }
vivaldi=/Applications/Vivaldi.app
vivaldis="$HOME/Library/Application Support/Vivaldi"
if [[ -d $vivaldi && -e "$vivaldis/Local State" ]]; then echo "Somebody uses this Vivaldi" >&2; exit 1; fi
scripts="$HOME/Library/Application Scripts/com.stokaro.viareto"
[[ ! -e "$scripts/viareto-open" ]] || { echo "The script is there already" >&2; exit 1; }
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
    /usr/bin/pkill -f "^$firefox/Contents/MacOS/" || true
    /usr/bin/pkill -f "^$edge/Contents/MacOS/" || true
    if [[ -d $vivaldi ]]; then
        /usr/bin/pkill -f "^$vivaldi/Contents/MacOS/" || true
        rm -rf "$vivaldis"
    fi
    if [[ -n $server ]]; then kill "$server" 2>/dev/null || true; fi
    if [[ -d $installed ]]; then "$register" -u "$installed" || true; fi
    rm -rf "$data" "$profiles" "$foxes" "$edges" "$work"
    rm -f "$scripts/viareto-open"
}
trap cleanup EXIT
echo "Testing profiles on macOS $(sw_vers -productVersion) with Chrome $(plutil -extract CFBundleShortVersionString raw "$chrome/Contents/Info.plist")"

# As after the user has opened each for the first time.
sudo xattr -dr com.apple.quarantine "$chrome" "$firefox" "$edge" || true
/usr/bin/pkill -f "^$firefox/Contents/MacOS/" || true
/usr/bin/pkill -f "^$chrome/Contents/MacOS/" || true
mkdir -p "$profiles/Default" "$profiles/Profile 1"
touch "$profiles/First Run"
echo '{"profile":{"info_cache":{"Default":{"name":"Household"},"Profile 1":{"name":"Office"}},"last_used":"Default"}}' >"$profiles/Local State"
echo '{"intl":{"accept_languages":"cs","selected_languages":"cs"}}' >"$profiles/Default/Preferences"
echo '{"intl":{"accept_languages":"fr","selected_languages":"fr"}}' >"$profiles/Profile 1/Preferences"
mkdir -p "$edges/Default" "$edges/Profile 1"
touch "$edges/First Run"
echo '{"profile":{"info_cache":{"Default":{"name":"North"},"Profile 1":{"name":"South"}},"last_used":"Default"}}' >"$edges/Local State"
echo '{"intl":{"accept_languages":"nl","selected_languages":"nl"}}' >"$edges/Default/Preferences"
echo '{"intl":{"accept_languages":"es","selected_languages":"es"}}' >"$edges/Profile 1/Preferences"
if [[ -d $vivaldi ]]; then
    sudo xattr -dr com.apple.quarantine "$vivaldi" || true
    mkdir -p "$vivaldis/Default" "$vivaldis/Profile 1"
    touch "$vivaldis/First Run"
    echo '{"profile":{"info_cache":{"Default":{"name":"East"},"Profile 1":{"name":"West"}},"last_used":"Default"},"browser":{"show_picker_on_startup":false}}' >"$vivaldis/Local State"
    echo '{"intl":{"accept_languages":"pl","selected_languages":"pl"}}' >"$vivaldis/Default/Preferences"
    echo '{"intl":{"accept_languages":"pt","selected_languages":"pt"}}' >"$vivaldis/Profile 1/Preferences"
fi

printf '[General]\nStartWithLastProfile=1\nVersion=2\n' >"$work/profiles.ini"
number=0
for name in Garden Studio; do
    folder="$foxes/Profiles/test.$name"
    mkdir -p "$folder"
    printf '\n[Profile%s]\nName=%s\nIsRelative=1\nPath=Profiles/test.%s\n' "$number" "$name" "$name" >>"$work/profiles.ini"
    number=$((number + 1))
    language=de
    if [[ $name == Studio ]]; then language=it; fi
    cat >"$folder/user.js" <<END
user_pref("intl.accept_languages", "$language");
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
END
done
mv "$work/profiles.ini" "$foxes/profiles.ini"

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
    "id": "incognito", "name": "Chrome in private",
    "matchers": [{ "type": "domain", "values": ["incognito.localhost"] }],
    "target": { "type": "private", "app": "com.google.Chrome" }
  }, {
    "id": "private", "name": "Firefox in private",
    "matchers": [{ "type": "domain", "values": ["private.localhost"] }],
    "target": { "type": "private", "app": "org.mozilla.firefox" }
  }, {
    "id": "window", "name": "A window of its own",
    "matchers": [{ "type": "domain", "values": ["window.localhost"] }],
    "target": { "type": "browser", "browser": "com.google.Chrome", "profile": "Profile 1" },
    "new_window": true
  }, {
    "id": "arguments", "name": "An argument of the user",
    "matchers": [{ "type": "domain", "values": ["arguments.localhost"] }],
    "target": { "type": "browser", "browser": "com.google.Chrome" },
    "launch": { "arguments": ["--profile-directory=Profile 1"], "confirmed": true }
  }, {
    "id": "vivaldi", "name": "Links for Vivaldi",
    "matchers": [{ "type": "domain", "values": ["vivaldi.localhost"] }],
    "target": { "type": "browser", "browser": "com.vivaldi.Vivaldi", "profile": "Profile 1" }
  }, {
    "id": "office", "name": "Links from work",
    "matchers": [{ "type": "domain", "values": ["office.localhost"] }],
    "target": { "type": "browser", "browser": "com.google.Chrome", "profile": "Profile 1" }
  }, {
    "id": "studio", "name": "Links from the studio",
    "matchers": [{ "type": "domain", "values": ["studio.localhost"] }],
    "target": { "type": "browser", "browser": "org.mozilla.firefox", "profile": "Profiles/test.Studio" }
  }, {
    "id": "south", "name": "Links from the south",
    "matchers": [{ "type": "domain", "values": ["south.localhost"] }],
    "target": { "type": "browser", "browser": "com.microsoft.edgemac", "profile": "Profile 1" }
  }, {
    "id": "garden", "name": "Links from the garden",
    "matchers": [{ "type": "domain", "values": ["garden.localhost"] }],
    "target": { "type": "browser", "browser": "org.mozilla.firefox", "profile": "Profiles/test.Garden" }
  }]
}
END

touch "$work/expected"
# Each link has to come once, in the language of its profile. For a browser
# without a profile that is any one.
send() {
    local language=$1 link=$2 path=/${2#http://*/}
    open -gj -a "$installed" "$link"
    for _ in {1..300}; do
        if grep -qF " $path" "$work/pages" 2>/dev/null; then break; fi
        sleep 0.2
    done
    sleep 1
    if [[ $language == any ]]; then
        language=$(grep -F " $path" "$work/pages" | head -1 | cut -d ' ' -f 1)
    fi
    echo "$language $path" >>"$work/expected"
    diff -u "$work/expected" "$work/pages"
}
picture() {
    if [[ -n $pictures ]]; then
        mkdir -p "$pictures"
        screencapture -x "$pictures/$1.png"
        if [[ -n ${2:-} ]]; then
            "$work/driver" "$installed" scroll 1
            sleep 1
            screencapture -x "$pictures/$1-$2.png"
        fi
    fi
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

# Without the script a link for a profile of Firefox opens all the same.
send any "http://studio.localhost:$port/without"
/usr/bin/pkill -f "^$firefox/Contents/MacOS/" || true
sleep 2
open -a "$installed"
"$work/driver" "$installed" see "Add Script…"
"$work/driver" "$installed" missing "Allow Firefox…"
picture script-ask end
"$work/driver" "$installed" press "Add Script…"
"$work/driver" "$installed" see "Save Script"
sleep 1
picture script-panel
"$work/driver" "$installed" press "Save Script"
"$work/driver" "$installed" see "Show in Finder"
[[ $(stat -f %Lp "$scripts/viareto-open") == 700 ]]
picture script-added end

# The list needs the folder of Firefox too.
"$work/driver" "$installed" press "Allow Firefox…"
"$work/driver" "$installed" see "Allow"
sleep 1
"$work/driver" "$installed" press "Allow"
"$work/driver" "$installed" see "Studio"
picture script-profiles
/usr/bin/pkill -f "^$firefox/Contents/MacOS/" || true
sleep 3
send it "http://studio.localhost:$port/script?q=\$(id)&r=%20x"
send de "http://garden.localhost:$port/other"
sleep 3
send it "http://studio.localhost:$port/running"
send de "http://garden.localhost:$port/running-too"
# Edge runs already, past the page that it shows once after its installation.
open -g -a "$edge" --args --no-first-run about:blank
sleep 10
send es "http://south.localhost:$port/edge"
# What else needs an argument. The language says that Chrome got the one of the
# user, because the rule names no profile.
send fr "http://arguments.localhost:$port/argument"
before=$("$work/driver" "$chrome" windows 1)
send fr "http://window.localhost:$port/window"
"$work/driver" "$chrome" windows $((before + 1))
send any "http://incognito.localhost:$port/incognito"
"$work/driver" "$chrome" title "Incognito"
send any "http://private.localhost:$port/private"
"$work/driver" "$firefox" title "Private Browsing"
# The machines of GitHub do not have Vivaldi. Install it before for this part.
if [[ -d $vivaldi ]]; then
    # A new profile shows its own page first and forgets the link.
    open -g -a "$vivaldi" --args --no-first-run about:blank
    sleep 15
    open -g -n -a "$vivaldi" --args "--profile-directory=Profile 1" about:blank
    sleep 10
    send pt "http://vivaldi.localhost:$port/vivaldi"
fi
# Chrome keeps the way that needs no script.
send fr "http://office.localhost:$port/beside"

# A script that somebody has changed does not run.
echo 'touch /tmp/viareto-script-ran' >>"$scripts/viareto-open"
send any "http://studio.localhost:$port/changed"
[[ ! -e /tmp/viareto-script-ran ]]
open -a "$installed"
"$work/driver" "$installed" see "Replace Script…"
picture script-changed end

# The files with the links are private, and no name says anything about them.
links="$container/tmp/Viareto Links"
[[ $(find "$links" -name '*.crwebloc' | wc -l) -gt 0 ]]
[[ -z $(find "$links" -name '*localhost*') ]]
[[ -z $(find "$links" -type f ! -perm 600) ]]
echo "The sandboxed application opened each link once in its profile of Chrome, Firefox and Edge, also in private and new windows and with an argument of the user. A changed script did not run."
