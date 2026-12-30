#!/bin/sh
# Compatibility entry point for a local source checkout.
set -eu
root=$(CDPATH='' cd -P "$(dirname "$0")/.." && pwd)
exec sh "$root/install.sh" "$@"
