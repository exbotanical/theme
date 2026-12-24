#!/usr/bin/env bash
#desc           :Writes the e2e fixture configuration into e2e/.fixture and serves the lab with it.
#===============================================================================

set -euo pipefail

readonly PORT=${LAB_PORT:-18341}

main() {
  local root fixture
  root=$(CDPATH="" cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
  fixture=$root/.fixture
  rm -rf -- "$fixture"
  mkdir -p -- "$fixture/palettes"
  printf '%s\n' "palettes = '$fixture/palettes'" "selection = '$fixture/selected'" \
    '[lab]' "preview = '$fixture/preview.html'" \
    '[[targets]]' "template = '$fixture/out.tmpl'" "output = '$fixture/out/colors'" > "$fixture/config.toml"
  printf '%s\n' 'default = true' '' '[colors]' "  bg = '#282a36'" "  fg = '#f8f8f2'" > "$fixture/palettes/base.toml"
  printf '%s\n' "extends = 'base'" '' '[colors]' "  bg = '#424050'" > "$fixture/palettes/soft.toml"
  printf '%s\n' '<p id="sample" style="background:{{ palette.colors.bg }}">{{ name }} {{ palette.colors.bg }}</p>' > "$fixture/preview.html"
  printf '%s\n' '{{ name }} {{ palette.colors.bg }}' > "$fixture/out.tmpl"
  exec "$root/../../target/debug/theme" --config "$fixture/config.toml" lab --port "$PORT" --host system --host "127.0.0.1:${PROXY_PORT:-18342}"
}

main "$@"
