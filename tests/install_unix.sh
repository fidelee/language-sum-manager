#!/bin/sh
# Run with a trusted unpacked binary distribution matching the current process.
set -eu
umask 077
src=$(CDPATH='' cd "$1" && pwd)
lab=$(mktemp -d "${TMPDIR:-/tmp}/lsm-install.XXXXXXXX")
trap 'rm -r "$lab"' EXIT
export HOME="$lab/user" LSM_HOME="$lab/state" ZDOTDIR="$lab/zsh"
mkdir -p "$HOME" "$lab/bundle"
cd "$lab/bundle"
for f in install.sh lsm SHA256SUMS TARGET; do cp "$src/$f" .; done
dest="$HOME/LSM Tools"
install_lsm() { sh install.sh --bin-dir "$dest" --setup zsh "$@"; }
expect_failure() {
  if install_lsm "$@"; then echo 'Expected installation rejection' >&2; exit 1; fi
}
install_lsm
install_lsm
test "$(grep -Fc '# >>> language-sum-manager >>>' "$ZDOTDIR/.zshrc")" = 1
test "$("$dest/lsm" plugins | tail -1)" = '83 plugins'
cmp "$dest/lsm" "$src/lsm"
echo 'keep' > "$dest/lsm"
expect_failure
test "$(cat "$dest/lsm")" = keep
install_lsm --force
echo wrong > TARGET
expect_failure --force
cp "$src/TARGET" .
echo bad >> lsm
expect_failure --force
cmp "$dest/lsm" "$src/lsm"
test -z "$(find "$dest" -name '.lsm-install.*' -print)"
echo "PASS $(cat TARGET) installer"
