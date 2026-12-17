#!/bin/sh

set -eu

fail() {
    printf 'frabi: %s\n' "$*" >&2
    exit 1
}

main() {
    [ "$#" -eq 0 ] || fail 'Usage: sh uninstall.sh'
    if [ "$(id -u)" -eq 0 ] && [ -n "${SUDO_USER:-}" ]; then
        fail 'Run this uninstaller as your user, without sudo; it will request sudo only to remove /usr/bin/frabi.'
    fi
    bin_dir=${FRABI_BIN_DIR:-/usr/bin}
    case $bin_dir in
        /*) ;;
        *) fail 'FRABI_BIN_DIR must be an absolute path.' ;;
    esac
    if [ -w "$bin_dir" ]; then
        rm -f -- "$bin_dir/frabi" || fail "Could not remove $bin_dir/frabi."
    else
        command -v sudo >/dev/null 2>&1 || fail "Removing $bin_dir/frabi requires root privileges; install sudo or run as root."
        sudo rm -f -- "$bin_dir/frabi" || fail "Could not remove $bin_dir/frabi with sudo."
    fi
    printf 'Removed frabi from %s\n' "$bin_dir"
}

main "$@"
