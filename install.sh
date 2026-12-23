#!/bin/sh
# Installs or updates Hotkey Overlay for the current user, without root:
#
#   curl -fsSL https://github.com/oleksiialieksieienko/hotkey-overlay/releases/latest/download/install.sh | sh
#
# Downloads the latest release to a temporary folder, checks it, has it install
# itself (`hotkey-overlay install`), and removes the temporary folder.

set -eu

url=https://github.com/oleksiialieksieienko/hotkey-overlay/releases/latest/download
file=hotkey-overlay-linux-x86_64

fail() {
    echo "Hotkey Overlay is not installed: $1" >&2
    exit 1
}

check_system() {
    [ "$(uname -s) $(uname -m)" = "Linux x86_64" ] ||
        fail "it needs Linux on x86_64, this is $(uname -s) on $(uname -m)."
    case ":${XDG_CURRENT_DESKTOP:-}:" in
    *:KDE:*) ;;
    *) fail "it needs a KDE Plasma session. Run this in a terminal inside Plasma." ;;
    esac
    [ -n "${WAYLAND_DISPLAY:-}" ] ||
        fail "it needs a Wayland session. Choose Plasma (Wayland) on the login screen."
    version=$(plasmashell --version 2>/dev/null | sed -n 's/^plasmashell \([0-9][0-9]*\.[0-9][0-9]*\).*/\1/p')
    [ -n "$version" ] || fail "cannot find the version of KDE Plasma."
    major=${version%%.*}
    minor=${version#*.}
    [ "$major" -gt 6 ] || { [ "$major" -eq 6 ] && [ "$minor" -ge 8 ]; } ||
        fail "it needs KDE Plasma 6.8 or later, this is $version."
    for tool in curl sha256sum mktemp; do
        command -v "$tool" >/dev/null || fail "it needs $tool."
    done
}

download() {
    curl --proto '=https' -fsSL -o "$dir/$1" "$url/$1" || fail "cannot download $url/$1"
}

# In a function, so that nothing runs if the script arrives cut short.
main() {
    check_system
    dir=$(mktemp -d)
    trap 'rm -rf "$dir"' EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    echo "Downloading Hotkey Overlay"
    download "$file"
    download "$file.sha256"
    (cd "$dir" && sha256sum -c "$file.sha256" >/dev/null 2>&1) ||
        fail "the download is damaged. Try again."
    chmod +x "$dir/$file"
    "$dir/$file" install
}

main
