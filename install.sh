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
    awk -v target="$1" '
        { sub(/\r$/, ""); sub(/^\*/, "", $2) }
        $2 ~ ("^lsm-[0-9]+[.][0-9]+[.][0-9]+-" target "[.]tar[.]gz$") {
            count++
            if (NF != 2 || length($1) != 64 || $1 !~ /^[0-9a-fA-F]+$/ || length($2) > 128) exit 1
            entry = tolower($1) " " $2
        }
        END { if (count != 1) exit 1; print entry }
    ' "$2"
}

install_latest() {
    releases=https://github.com/fidelee/language-sum-manager/releases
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
        set -- --setup "$default_shell"
    fi
    for cmd in curl tar awk; do
        command -v "$cmd" >/dev/null 2>&1 || fail "Missing command: $cmd"
    done

    tmp=$(mktemp -d "${TMPDIR:-/tmp}/lsm-release.XXXXXXXX")
    trap 'rm -rf "$tmp"' EXIT
    trap 'exit 1' HUP INT TERM
    download "$releases/latest/download/SHA256SUMS" "$tmp/SHA256SUMS" 1048576
    entry=$(archive_entry "$cpu-$platform" "$tmp/SHA256SUMS") ||
        fail "Missing, invalid or duplicate SHA-256 for $cpu-$platform."
    expected=${entry%% *}
    archive=${entry#* }
    name=${archive%.tar.gz}
    version=${name#lsm-}
    version=${version%%-*}
    # A concurrent release must not change which archive we verify.
    file="$tmp/$archive"
    echo "Downloading $archive"
    download "$releases/download/v$version/$archive" "$file" 67108864
    if command -v sha256sum >/dev/null 2>&1; then
        actual=$(sha256sum "$file")
    else
        actual=$(shasum -a 256 "$file")
    fi
    [ "${actual%% *}" = "$expected" ] || fail 'Release archive SHA-256 mismatch.'
    tar -xzf "$file" -C "$tmp"
    sh "$tmp/$name/install.sh" "$@"
}

install_latest "$@"
