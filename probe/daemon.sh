#!/bin/bash
# The entries that the snaps of browsers bring, on a disposable Linux of GitHub Actions.
[ -n "$GITHUB_ACTIONS" ] || exit 1
mkdir -p pics; sudo snap install chromium > /dev/null 2>&1; for s in brave opera vivaldi; do sudo snap install $s 2>&1 | tail -1; done
cd /var/lib/snapd/desktop/applications; ls -la
for f in *.desktop; do echo "=== $f"; grep -v '^\(Name\|GenericName\|Comment\|Keywords\)\[' $f | head -40; done
snap info chromium | head -40; cat /snap/chromium/current/meta/snap.yaml | sed -n '/^apps/,/^[a-z]*:$/p' | head -60
