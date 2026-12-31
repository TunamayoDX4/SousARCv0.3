#!/bin/sh
set +x
set -eu

if ! CDPATH= cd -- "$(dirname "$0")/.." 2>/dev/null; then
    echo 'SousARC workspace unavailable' >&2
    exit 1
fi
# Keep interactive stdin/stdout. Cargo's own error report can
# repeat the entire command, including paths and environment.
cargo xtask "$@" 2>/dev/null || {
    status=$?
    echo 'SousARC xtask failed' >&2
    exit "$status"
}
