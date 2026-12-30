#!/bin/sh
set +x
set -eu

exec "$(dirname "$0")/../../../scripts/xtask.sh" test-wasm "$@"
