#!/usr/bin/env bash
#desc           :Runs every gate: lock check, format, lint, and the tests with a line coverage floor.
#===============================================================================

set -euo pipefail

readonly COVERAGE_FLOOR=90

main() {
  local root
  root=$(CDPATH="" cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
  cd -- "$root"
  cargo metadata --locked --format-version 1 > /dev/null
  cargo fmt --check
  cargo clippy --locked --all-targets -- -D warnings
  cargo llvm-cov --locked --fail-under-lines "$COVERAGE_FLOOR"
}

main "$@"
