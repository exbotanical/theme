#!/usr/bin/env bash
#desc           :Runs every gate: lock check, format, lint, the tests with a line coverage floor, and the lab's type check, unit tests, and bundle freshness.
#===============================================================================

set -euo pipefail

readonly COVERAGE_FLOOR=90

# The binary embeds lab/dist/lab.js, which the build writes, so the lab builds before cargo runs.
check_lab() {
  npm --prefix lab ci --silent
  npm --prefix lab run --silent build > /dev/null
  npm --prefix lab test --silent
}

main() {
  local root
  root=$(CDPATH="" cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
  cd -- "$root"
  check_lab
  cargo metadata --locked --format-version 1 > /dev/null
  cargo fmt --check
  cargo clippy --locked --all-targets -- -D warnings
  cargo llvm-cov --locked --fail-under-lines "$COVERAGE_FLOOR"
}

main "$@"
