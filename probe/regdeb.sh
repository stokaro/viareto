#!/bin/bash
# The packages for Debian of the browsers with a repository of their own: the desktop entry, the version and the folder with the profiles.
[ -n "$GITHUB_ACTIONS" ] || exit 1; mkdir -p t; . /etc/os-release; echo "$PRETTY_NAME"; sudo apt-get update -qq; sudo apt-get install -y -qq xvfb dbus-x11 > /dev/null 2>&1
export DISPLAY=:77; (Xvfb :77 -screen 0 1280x800x24 > /dev/null 2>&1 &); sleep 2
key() { curl -fsSL "$1" | sudo gpg --dearmor --yes -o /etc/apt/keyrings/$2.gpg 2>/dev/null || curl -fsSL "$1" | sudo tee /etc/apt/keyrings/$2.gpg > /dev/null; sudo chmod 644 /etc/apt/keyrings/$2.gpg; }
repo() { echo "deb [arch=amd64 signed-by=/etc/apt/keyrings/$1.gpg] $2" | sudo tee /etc/apt/sources.list.d/try-$1.list > /dev/null; }
sudo mkdir -p /etc/apt/keyrings
key https://dl.google.com/linux/linux_signing_key.pub google; repo google "https://dl.google.com/linux/chrome/deb/ stable main"
key https://packages.microsoft.com/keys/microsoft.asc microsoft; repo microsoft "https://packages.microsoft.com/repos/edge stable main"
for c in "" -beta -nightly; do n=release; [ -n "$c" ] && n=${c#-}; key https://brave-browser-apt-$n.s3.brave.com/brave-browser$c-archive-keyring.gpg brave$c; repo brave$c "https://brave-browser-apt-$n.s3.brave.com/ stable main"; done
key https://repo.vivaldi.com/stable/linux_signing_key.pub vivaldi; repo vivaldi "https://repo.vivaldi.com/stable/deb/ stable main"; repo vivaldi2 "https://repo.vivaldi.com/snapshot/deb/ stable main"; sudo cp /etc/apt/keyrings/vivaldi.gpg /etc/apt/keyrings/vivaldi2.gpg
key https://deb.opera.com/archive.key opera; repo opera "https://deb.opera.com/opera-stable/ stable non-free"
key https://packages.mozilla.org/apt/repo-signing-key.gpg mozilla; repo mozilla "https://packages.mozilla.org/apt mozilla main"
key https://repo.librewolf.net/pubkey.gpg librewolf; repo librewolf "https://repo.librewolf.net librewolf main"
key https://ppa.floorp.app/KEY.gpg floorp; repo floorp "https://ppa.floorp.app/amd64/ ./"
key https://repository.mullvad.net/deb/mullvad-keyring.asc mullvad; repo mullvad "https://repository.mullvad.net/deb/stable stable main"
sudo apt-get update 2>&1 | grep -i "^E\|^W" | cut -c1-160 | head
lists() { find $HOME/.config $HOME/.mozilla $HOME/.librewolf $HOME/.floorp $HOME/.waterfox $HOME/.zen $HOME/.mullvad-browser $HOME/.local/share -maxdepth 6 \( -name 'Local State' -o -name profiles.ini \) 2>/dev/null | sort; }
for p in google-chrome-stable google-chrome-beta google-chrome-unstable google-chrome-canary microsoft-edge-stable microsoft-edge-beta microsoft-edge-dev microsoft-edge-canary brave-browser brave-browser-beta brave-browser-nightly brave-origin brave-origin-beta brave-origin-nightly vivaldi-stable vivaldi-snapshot opera-stable opera-beta opera-developer firefox firefox-beta firefox-devedition firefox-nightly firefox-esr librewolf floorp mullvad-browser; do
  ls /usr/share/applications > t/a0.txt; sudo apt-get install -y -qq --allow-downgrades -o Dpkg::Options::=--force-confold $p > t/$p.txt 2>&1 || { echo "$p | not installed: $(grep '^E' t/$p.txt | head -1 | cut -c1-100)"; continue; }
  ls /usr/share/applications > t/a1.txt; e=$(comm -13 t/a0.txt t/a1.txt | tr '\n' ' '); [ -n "$e" ] || e=$(dpkg -L $p | grep 'applications/.*\.desktop$' | xargs -r -n1 basename | tr '\n' ' '); v=$(dpkg-query -W -f '${Version}' $p)
  d=$(echo $e | awk '{print $1}'); x=$(grep -m1 '^Exec=' /usr/share/applications/$d 2>/dev/null | sed 's/^Exec=//; s/ .*//'); lists > t/l0.txt; case $p in *chrome*|*edge*|*brave*|vivaldi*|opera*) f=--no-sandbox;; *) f=;; esac
  (timeout 40 dbus-run-session -- $x $f about:blank > t/run.txt 2>&1 &); for i in 1 2 3 4 5 6 7 8 9 10 11 12; do sleep 2; lists > t/l1.txt; cmp -s t/l0.txt t/l1.txt || break; done; sleep 2; lists > t/l1.txt
  echo "$p | $e| $v | $(comm -13 t/l0.txt t/l1.txt | sed "s|$HOME/||" | tr '\n' ';') | $x"; pkill -f "$x"; sleep 1
done; exit 0
