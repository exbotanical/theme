#!/usr/bin/env bash
#desc           :Runs every gate: lock check, format, lint, the tests with a line coverage floor, and the lab's type check, unit tests, and bundle freshness.
#===============================================================================

set -euo pipefail

readonly COVERAGE_FLOOR=90

die() {
  printf '%s\n' "$@" >&2
  exit 1
}

# The binary embeds lab/dist/lab.js, so the committed bundle must be the build of the sources.
check_lab() {
  npm --prefix lab ci --silent
  npm --prefix lab run --silent build > /dev/null
  git diff --quiet -- lab/dist || die 'lab/dist differs from a build of lab/src; commit the output of npm --prefix lab run build'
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
