#!/usr/bin/env sh
set -eu

case "${1-}" in
  "") cargo build ;;
  --debug) cargo build ;;
  --run) cargo run ;;
  --release) cargo build --release ;;
  *)
    echo "Usage: $0 [--run|--release|--debug]" >&2
    exit 2
    ;;
esac
