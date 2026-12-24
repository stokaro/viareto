# shellcheck shell=sh
# patiently COMMAND... runs an installation again when it fails, because a
# mirror that does not answer is no fault of a package.
patiently() {
    "$@" && return
    sleep 30
    "$@" && return
    sleep 90
    "$@"
}
