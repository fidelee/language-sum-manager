#!/bin/sh
# Run only after the whole script has been received through stdin.
set -eu
umask 077

fail() {
    printf 'lsm: %s\n' "$*" >&2
    exit 1
}

download() {
    # Allow GitHub's asset CDN redirects only over HTTPS. Do not read .curlrc.
    status=$(curl -q --silent --show-error --location --max-redirs 6 \
        --proto '=https' --proto-redir '=https' --connect-timeout 15 \
        --max-time 300 --max-filesize "$3" --output "$2" \
        --write-out '%{http_code}' "$1") || fail "Download failed: $1"
    [ "$status" = 200 ] || fail "HTTP $status downloading $1"
    [ "$(wc -c < "$2")" -le "$3" ] || fail 'Download exceeds the size limit.'
}

# Select exactly one stable archive, regardless of other platforms in the manifest.
archive_entry() {
    awk -v target="$1" -v extension="$3" '
        { sub(/\r$/, ""); sub(/^\*/, "", $2) }
        $2 ~ ("^lsm-[0-9]+[.][0-9]+[.][0-9]+-" target "[.]" extension "$") {
            count++
            if (NF != 2 || length($1) != 64 || $1 !~ /^[0-9a-fA-F]+$/ || length($2) > 128) exit 1
            entry = tolower($1) " " $2
        }
        END { if (count != 1) exit 1; print entry }
    ' "$2"
}

sha256_file() {
    if command -v sha256sum >/dev/null 2>&1; then
        digest=$(sha256sum < "$1") || return 1
    else
        digest=$(shasum -a 256 < "$1") || return 1
    fi
    printf '%s\n' "${digest%% *}"
}

# Explicit Wine mode only. Query the Windows process, not the Unix host CPU.
wine_target() {
    wine_cmd=wine
    command -v wine >/dev/null 2>&1 || wine_cmd=wine64
    command -v "$wine_cmd" >/dev/null 2>&1 || fail 'Wine is required for --wine.'
    "$wine_cmd" cmd.exe /d /c set PROCESSOR_ARCHITE > "$tmp/cpu"
    native=$(awk -F= '
        { sub(/\r+$/, "") }
        $1 == "PROCESSOR_ARCHITEW6432" { native = $2 }
        $1 == "PROCESSOR_ARCHITECTURE" { cpu = $2 }
        END { print native ? native : cpu }
    ' "$tmp/cpu")
    case "$native" in
        ARM64) cpu=aarch64 ;;
        AMD64) cpu=x86_64 ;;
        *) fail 'A 64-bit ARM or x86 Wine prefix is required.' ;;
    esac
    "$wine_cmd" cmd.exe /d /c set USERPROFILE > "$tmp/profile"
    profile=$(awk '/^USERPROFILE=/ { sub(/^USERPROFILE=/, ""); sub(/\r+$/, ""); print }' "$tmp/profile")
    case "$profile" in
        [Cc]:\\users\\*) account=${profile#*\\users\\} ;;
        *) fail 'Expected a Wine user profile under C:\users.' ;;
    esac
    case "$account" in
        ''|.|..|*/*|*\\*|*'
'*) fail 'Invalid Wine user profile.' ;;
    esac
    drive=${WINEPREFIX:-"$HOME/.wine"}/drive_c
    case "$drive" in /*) ;; *) fail 'WINEPREFIX must be absolute.' ;; esac
    user_dir="$drive/users/$account"
    [ -d "$user_dir" ] || fail 'Wine user profile is missing.'
    bindir="$user_dir/.local/bin"
    for dir in "$drive/users" "$user_dir" "$user_dir/.local" "$bindir"; do
        [ ! -L "$dir" ] || fail "Refusing a symlink in the Wine install path: $dir"
    done
}

install_wine() {
    # Never expand unrelated ZIP entries, including paths outside the package.
    declared=$(unzip -p "$file" "$name/TARGET")
    [ "$declared" = "$cpu-$platform" ] || fail 'Windows ZIP target mismatch.'
    unzip -p "$file" "$name/SHA256SUMS" > "$tmp/inner"
    inner=$(awk '
        { sub(/\r$/, "") }
        NF != 2 || $2 != "lsm.exe" || length($1) != 64 || $1 !~ /^[a-fA-F0-9]+$/ { exit 1 }
        END { if (NR != 1) exit 1; print tolower($1) }
    ' "$tmp/inner") || fail 'Invalid lsm.exe SHA-256 manifest.'
    dest="$bindir/lsm.exe"
    mkdir -p "$bindir"
    if [ -L "$dest" ] || { [ -e "$dest" ] && [ ! -f "$dest" ]; }; then
        fail "Refusing to overwrite $dest"
    fi
    if [ -f "$dest" ] && [ "$force" = no ] && [ "$(sha256_file "$dest")" != "$inner" ]; then
        fail "Existing $dest differs. Pass --force to replace it."
    fi
    stage=$(mktemp -d "$bindir/.lsm-install.XXXXXXXX")
    unzip -p "$file" "$name/lsm.exe" > "$stage/lsm.exe"
    [ "$(sha256_file "$stage/lsm.exe")" = "$inner" ] || fail 'Wine executable SHA-256 mismatch.'
    "$wine_cmd" "$stage/lsm.exe" --version > "$tmp/version"
    version_line=$(tr -d '\r' < "$tmp/version")
    [ "$version_line" = "lsm $version" ] || fail 'Unexpected Windows executable version.'
    mv -f "$stage/lsm.exe" "$dest"
    printf '%s\nInstalled %s (%s)\n' "$version_line" "$dest" "$declared"
}

install_latest() {
    releases=https://github.com/fidelee/language-sum-manager/releases
    mode=unix
    offline=''
    extension='tar[.]gz'
    if [ "${1:-}" = --wine ]; then
        mode=wine
        platform=pc-windows-gnullvm
        extension=zip
        force=no
        shift
        while [ "$#" -gt 0 ]; do
            case "$1" in
                --force) force=yes; shift ;;
                --offline) offline=${2:?expected a directory with SHA256SUMS and ZIP}; shift 2 ;;
                *) fail "Unknown Wine option: $1" ;;
            esac
        done
        command -v unzip >/dev/null 2>&1 || fail 'Missing command: unzip'
    else
        case "$(uname -s)" in
            Darwin) platform=apple-darwin; default_shell=zsh ;;
            Linux) platform=unknown-linux-gnu; default_shell=bash ;;
            *) fail 'Use this installer on macOS or Linux.' ;;
        esac
        case "$(uname -m)" in
            arm64|aarch64) cpu=aarch64 ;;
            x86_64|amd64) cpu=x86_64 ;;
            *) fail 'A 64-bit x86 or ARM processor is required.' ;;
        esac
        if [ "$#" -eq 0 ]; then
            login_shell=${SHELL:-}
            case "${login_shell##*/}" in
                bash|zsh|fish) default_shell=${login_shell##*/} ;;
            esac
            if [ "$platform" = apple-darwin ] && [ -f "${ZDOTDIR:-$HOME}/.zshrc" ]; then
                default_shell=zsh
            fi
            set -- --setup "$default_shell"
        fi
        command -v tar >/dev/null 2>&1 || fail 'Missing command: tar'
    fi
    command -v awk >/dev/null 2>&1 || fail 'Missing command: awk'
    if [ -z "$offline" ]; then
        command -v curl >/dev/null 2>&1 || fail 'Missing command: curl'
    fi

    tmp=$(mktemp -d "${TMPDIR:-/tmp}/lsm-release.XXXXXXXX")
    stage=''
    trap 'if [ -n "$stage" ]; then rm -rf "$stage"; fi; rm -rf "$tmp"' EXIT
    trap 'exit 1' HUP INT TERM
    if [ "$mode" = wine ]; then wine_target; fi
    if [ -n "$offline" ]; then
        offline=$(CDPATH='' cd -P "$offline" && pwd)
        cp "$offline/SHA256SUMS" "$tmp/SHA256SUMS"
    else
        download "$releases/latest/download/SHA256SUMS" "$tmp/SHA256SUMS" 1048576
    fi
    entry=$(archive_entry "$cpu-$platform" "$tmp/SHA256SUMS" "$extension") ||
        fail "Missing, invalid or duplicate SHA-256 for $cpu-$platform."
    expected=${entry%% *}
    archive=${entry#* }
    name=${archive%.tar.gz}
    name=${name%.zip}
    version=${name#lsm-}
    version=${version%%-*}
    # A concurrent release must not change which archive we verify.
    file="$tmp/$archive"
    if [ -n "$offline" ]; then
        cp "$offline/$archive" "$file"
    else
        echo "Downloading $archive"
        download "$releases/download/v$version/$archive" "$file" 67108864
    fi
    [ "$(sha256_file "$file")" = "$expected" ] || fail 'Release archive SHA-256 mismatch.'
    if [ "$mode" = wine ]; then
        install_wine
    else
        tar -xzf "$file" -C "$tmp"
        sh "$tmp/$name/install.sh" "$@"
    fi
}

install_latest "$@"
