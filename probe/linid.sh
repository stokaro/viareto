#!/bin/bash
# What the processes of the browsers say about themselves on Linux, on a disposable machine of GitHub Actions.
[ -n "$GITHUB_ACTIONS" ] || exit 1; mkdir -p pics
sudo install -d /etc/apt/keyrings
curl -fsSL https://repo.vivaldi.com/stable/linux_signing_key.pub | gpg --dearmor | sudo tee /etc/apt/keyrings/vivaldi.gpg > /dev/null
echo "deb [arch=amd64 signed-by=/etc/apt/keyrings/vivaldi.gpg] https://repo.vivaldi.com/stable/deb/ stable main" | sudo tee /etc/apt/sources.list.d/vivaldi-probe.list > /dev/null
sudo curl -fsSLo /etc/apt/keyrings/brave.gpg https://brave-browser-apt-release.s3.brave.com/brave-browser-archive-keyring.gpg
echo "deb [arch=amd64 signed-by=/etc/apt/keyrings/brave.gpg] https://brave-browser-apt-release.s3.brave.com/ stable main" | sudo tee /etc/apt/sources.list.d/brave-probe.list > /dev/null
sudo apt-get update -qq 2>&1 | tail -2; sudo apt-get install -y -qq brave-browser vivaldi-stable xvfb 2>&1 | tail -1
for b in google-chrome-stable microsoft-edge-stable brave-browser-stable vivaldi-stable firefox; do
  echo "== $b"; echo "  leads to $(readlink -f /usr/bin/$b)"; grep -n "exec\|HERE\b" "$(readlink -f /usr/bin/$b)" 2>/dev/null | grep -av "^Binary" | cut -c1-160 | tail -8 | sed 's/^/  script: /'
  grep -l "Exec=.*$b" /usr/share/applications/*.desktop | while read -r f; do echo "  entry $(basename $f): $(grep -m1 '^Exec=' $f) $(grep '^NoDisplay' $f)"; done
  d=$(mktemp -d); (xvfb-run -a /usr/bin/$b --no-sandbox --user-data-dir=$d --no-first-run about:blank > /dev/null 2>&1 &) ; sleep 7
  for p in $(pgrep -u $(id -u)); do e=$(readlink /proc/$p/exe 2>/dev/null); case $e in */chrome|*/msedge|*/brave|*/vivaldi-bin|*/firefox|*/firefox-bin) ;; *) continue;; esac; tr '\0' '\n' < /proc/$p/cmdline | grep -q -- "--type=\|-contentproc" && continue; echo "  process: exe $e, first argument '$(head -zn1 /proc/$p/cmdline | tr '\0' '|' | cut -c1-150)', $(tr -cd '\0' < /proc/$p/cmdline | wc -c) zeros, group $(cut -c1-120 /proc/$p/cgroup)"; done
  pkill -u $(id -u) -x "chrome|msedge|brave|vivaldi-bin|firefox|firefox-bin"; sleep 2
done
exit 0
