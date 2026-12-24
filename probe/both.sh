#!/bin/bash
[ -n "$GITHUB_ACTIONS" ] || exit 1
bash probe/pkg.sh; bash probe/share.sh
