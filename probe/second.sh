#!/bin/bash
# A second copy of Viareto in another place, on a disposable Mac of GitHub Actions.
[ -n "$GITHUB_ACTIONS" ] || exit 1
echo "== macOS $(sw_vers -productVersion)"; mkdir -p pics t; cargo xtask bundle > t/bundle.log 2>&1 || { tail t/bundle.log; exit 1; }
sudo cp -R target/bundle/Viareto.app /Applications/; mkdir -p "$HOME/Copies"; cp -R target/bundle/Viareto.app "$HOME/Copies/"
D="$HOME/Library/Application Support/Viareto"; mkdir -p "$D"; echo '{"welcomed":true}' > "$D/memory.json"
echo '{"schema_version":1,"primary":{"type":"browser","browser":"com.apple.Safari"},"links":{"expand":false},"history":{"keep":true}}' > "$D/settings.json"
runs() { echo "  programs: $(pgrep -fl Viareto.app/Contents/MacOS | sed 's/^[0-9]* //' | tr '\n' ' ')"; }
look() { osascript -e 'tell application "System Events" to get {name, frontmost, name of every window} of (every process whose name is "viareto" or name is "Viareto")' 2>&1 | cut -c1-200 | sed 's/^/  windows: /'; echo "  in front: $(osascript -e 'tell application "System Events" to get name of first process whose frontmost is true' 2>&1)"; }
closes() { osascript -e 'tell application "System Events" to keystroke "w" using command down' 2>&1 | cut -c1-100; sleep 1; }
links() { python3 -c 'import json,sys; print("  history:", [l["link"] for l in json.load(open(sys.argv[1]))["links"]])' "$D/history.json" 2>/dev/null || echo "  history: none"; }
/usr/bin/open -a Safari about:blank; sleep 6
echo "== the first copy"; /usr/bin/open -g /Applications/Viareto.app; sleep 5; runs; look
echo "== the second copy by the user"; /usr/bin/open -a Safari; sleep 1; /usr/bin/open -n "$HOME/Copies/Viareto.app"; sleep 1.6; runs; look; screencapture -x pics/1-second.png; sleep 3; runs; look; closes; look
echo "== again, without -n"; /usr/bin/open "$HOME/Copies/Viareto.app"; sleep 4; runs; look; closes
echo "== the second copy with a link"; /usr/bin/open -n -a "$HOME/Copies/Viareto.app" "https://example.com/second"; sleep 5; runs; look; links; screencapture -x pics/2-link.png
echo "== the same copy again"; /usr/bin/open /Applications/Viareto.app; sleep 3; runs; look; closes
exit 0
