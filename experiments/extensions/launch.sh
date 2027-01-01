#!/bin/sh
set -eu
cd "$(dirname "$0")"
exec "$(cd ../.. && pwd)"/.venv/bin/python demo.py "$@"
