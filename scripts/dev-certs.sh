#!/bin/sh
set +x
set -eu

if [ "$#" -ne 1 ]; then
    echo "Usage: dev-certs.sh DIR" >&2
    exit 2
fi
case "$1" in
    /*) dir=$1 ;;
    *) dir=$PWD/$1 ;;
esac
"$(dirname "$0")/xtask.sh" dev-certs "$dir" 2>/dev/null || {
    status=$?
    echo 'SousARC certificate setup failed' >&2
    exit "$status"
}
