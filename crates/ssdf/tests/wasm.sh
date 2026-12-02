#!/bin/sh
set -eu

exec "$(dirname "$0")/../../../scripts/xtask.sh" test-wasm "$@"
