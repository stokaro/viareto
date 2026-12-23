#!/bin/bash
# Where the link to Full Disk Access leads.
sw_vers -productVersion; mkdir -p pics
limit() { perl -e 'alarm shift; exec @ARGV' "$@"; }
for name in Privacy_AllFiles Privacy_FilesAndFolders; do
  /usr/bin/open "x-apple.systempreferences:com.apple.preference.security?$name"; echo "$name: exit $?"; sleep 12
  limit 20 osascript -e 'tell application "System Events" to tell process "System Settings" to get name of every window'
  screencapture -x "pics/$name.png"; pkill -x "System Settings"; sleep 3
done
exit 0
