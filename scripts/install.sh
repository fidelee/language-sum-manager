#!/bin/sh
# Install the adjacent distribution or build a locked source tree.
set -eu
umask 022
script_dir=$(CDPATH='' cd -P "$(dirname "$0")" && pwd)
bindir=${LSM_BIN_DIR:-"$HOME/.local/bin"}
setup=''
force=0
while [ "$#" -gt 0 ]; do
  case "$1" in
    --bin-dir) bindir=${2:?expected directory}; shift 2 ;;
    --setup) setup=${2:?expected bash, zsh or fish}; shift 2 ;;
    --force) force=1; shift ;;
    --help|-h) printf '%s\n' 'sh install.sh [--bin-dir /absolute/path] [--setup bash|zsh|fish] [--force]'; exit 0 ;;
    *) echo "Unknown option $1" >&2; exit 2 ;;
  esac
done
case "$bindir" in /*) ;; *) echo 'An absolute --bin-dir is required' >&2; exit 2 ;; esac
case "$bindir" in *:*|*"'"*|*'
'*) echo "Unsupported bin directory" >&2; exit 2 ;; esac
case "$setup" in ''|bash|zsh|fish) ;; *) echo 'Choose bash, zsh or fish' >&2; exit 2 ;; esac
case "$(uname -s)" in
  Darwin) os=apple-darwin ;;
  Linux) os=unknown-linux-gnu ;;
  *) echo 'This script supports macOS and Linux' >&2; exit 2 ;;
esac
case "$(uname -m)" in
  x86_64|amd64) arch=x86_64 ;;
  aarch64|arm64) arch=aarch64 ;;
  *) echo 'An x86_64 or arm64 CPU is required' >&2; exit 2 ;;
esac
if [ "$os" = apple-darwin ] && [ -z "$setup" ]; then
  login_shell=${SHELL:-}
  if [ "${login_shell##*/}" = zsh ] || [ -f "${ZDOTDIR:-$HOME}/.zshrc" ]; then
    setup=zsh
  fi
fi
target=$arch-$os
sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}
if [ -f "$script_dir/lsm" ]; then
  [ "$(cat "$script_dir/TARGET")" = "$target" ] || { echo "Expected package for $target" >&2; exit 1; }
  expected=$(awk '$2=="lsm" {print $1}' "$script_dir/SHA256SUMS")
  actual=$(sha256_file "$script_dir/lsm")
  [ -n "$expected" ] && [ "$actual" = "$expected" ] || { echo 'SHA-256 verification failed' >&2; exit 1; }
  src="$script_dir/lsm"
else
  root=$(CDPATH='' cd -P "$script_dir/.." && pwd)
  [ -f "$root/Cargo.lock" ] || { echo 'Extract the full source or binary distribution first' >&2; exit 1; }
  command -v cargo >/dev/null 2>&1 || { echo 'Install Rust with Cargo from https://rustup.rs first' >&2; exit 1; }
  build_dir=${CARGO_TARGET_DIR:-"$root/target"}
  case "$build_dir" in /*) ;; *) build_dir="$PWD/$build_dir" ;; esac
  cargo build --manifest-path "$root/Cargo.toml" --release --locked --bin lsm --target-dir "$build_dir"
  src="$build_dir/release/lsm"
  expected=$(sha256_file "$src")
fi
mkdir -p "$bindir"
dst="$bindir/lsm"
if [ -L "$dst" ] || [ -d "$dst" ]; then echo "Refusing to overwrite $dst" >&2; exit 1; fi
if [ -e "$dst" ] && [ "$force" = 0 ] && [ "$(sha256_file "$dst")" != "$expected" ]; then
  echo "Existing $dst differs. Pass --force to replace it." >&2; exit 1
fi
stage=$(mktemp "$bindir/.lsm-install.XXXXXX")
trap 'rm -f "$stage"' EXIT
trap 'exit 1' HUP INT TERM
cp "$src" "$stage"
[ -n "$expected" ] && [ "$(sha256_file "$stage")" = "$expected" ] || { echo 'Staged SHA-256 verification failed' >&2; exit 1; }
chmod 755 "$stage"
"$stage" --version
mv -f "$stage" "$dst"
printf 'Installed %s (%s)\n' "$dst" "$target"
if [ -n "$setup" ]; then
  case "$setup" in
    bash) profile="$HOME/.bashrc" ;;
    zsh) profile="${ZDOTDIR:-$HOME}/.zshrc" ;;
    fish) profile="${XDG_CONFIG_HOME:-$HOME/.config}/fish/config.fish" ;;
  esac
  mkdir -p "$(dirname "$profile")"
  if [ ! -f "$profile" ] || ! grep -Fqx '# >>> language-sum-manager >>>' "$profile"; then
    {
      printf '\n%s\n' '# >>> language-sum-manager >>>'
      if [ "$setup" = fish ]; then
        printf "fish_add_path '%s'\nlsm init fish | source\n" "$bindir"
      else
        printf "export PATH='%s':\"\$PATH\"\n" "$bindir"
        printf 'eval "$(lsm init %s)"\n' "$setup"
      fi
      printf '%s\n' '# <<< language-sum-manager <<<'
    } >> "$profile"
  fi
  printf 'Open a new %s shell to load %s\n' "$setup" "$profile"
else
  printf "For bash or zsh, run export PATH='%s':\"\$PATH\"\n" "$bindir"
  printf '%s\n' 'Then run eval "$(lsm init bash)" or eval "$(lsm init zsh)"'
fi
# A piped installer must never read another script line as the directory.
if [ -t 1 ] && [ -z "${LSM_HOME:-}${CI:-}${LSM_NONINTERACTIVE:-}" ] &&
   ( : </dev/tty ) 2>/dev/null; then
  "$dst" __setup-home </dev/tty
fi
