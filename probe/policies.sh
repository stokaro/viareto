#!/bin/bash
# The preferences of a configuration profile, as the system keeps them.
mkdir -p pics; C=target/debug/viareto-cli
say() { echo; echo "== $*"; }
say "nobody manages it"; $C policies
say "written by the user"; defaults write com.stokaro.viareto Organization Mine; $C policies; defaults delete com.stokaro.viareto
say "the example"; plutil -lint release/policies/viareto.mobileconfig
plutil -extract PayloadContent.0 xml1 -o /tmp/managed.plist release/policies/viareto.mobileconfig && plutil -lint /tmp/managed.plist
cat > /tmp/watch.swift <<'SWIFT'
import Foundation
let app = "com.stokaro.viareto" as CFString
var last: Bool? = nil
for i in 0..<80 {
  CFPreferencesAppSynchronize(app)
  let forced = CFPreferencesAppValueIsForced("Organization" as CFString, app)
  if forced != last { print("watch: \(Double(i) / 4) s forced \(forced)"); fflush(stdout); last = forced }
  usleep(250_000)
}
SWIFT
swiftc -o /tmp/watch /tmp/watch.swift && /tmp/watch > pics/watch.txt & W=$!
sleep 8
sudo mkdir -p "/Library/Managed Preferences"; sudo cp /tmp/managed.plist "/Library/Managed Preferences/com.stokaro.viareto.plist"; sudo chmod 644 "/Library/Managed Preferences/com.stokaro.viareto.plist"; echo "written at $(date +%T)"
for i in $(seq 1 30); do $C policies | grep -q "Managed by" && break; sleep 1; done; echo "seen after $i tries"
$C policies; say rules; $C rules list; $C rules test https://wiki.corp.example/; $C rules export; echo "exit $?"
say "locked"; $C settings export | head -5; $C policies --json | head -40
wait $W; cat pics/watch.txt
say "taken away"; sudo mv "/Library/Managed Preferences/com.stokaro.viareto.plist" /tmp/gone.plist; sleep 3; $C policies
