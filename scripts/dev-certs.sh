#!/bin/sh
set -eu

if [ "$#" -ne 1 ]; then
    echo "Usage: $0 DIR" >&2
    exit 2
fi
case "$1" in
    /*) dir=$1 ;;
    *) dir=$PWD/$1 ;;
esac
exec "$(dirname "$0")/xtask.sh" dev-certs "$dir"
