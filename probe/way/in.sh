#!/bin/bash
. /tmp/trial-$1/env; shift; cd /tmp; eval "$@"
