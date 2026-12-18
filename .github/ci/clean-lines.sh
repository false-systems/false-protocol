#!/usr/bin/env bash
# The clean-lines gate. Enforces the "Clean-lines" section of the README:
#   1. four dependencies, no more (and no dev/build dependencies)
#   2. no product or platform names in src/
#
# It is intentionally a small, dependency-free script: the thing enforcing
# "clean" must itself add nothing to the build.
set -euo pipefail

allowed="serde serde_json sha2 thiserror"
forbidden='ahti|conduit|cdevents|toimija|sykli|ohjaa|vessa|tapio|selko|polku|teko|kisko|sauma'

fail=0

# --- 1. Dependency gate: four runtime deps, no dev/build deps ---
if grep -qE '^\[(dev-dependencies|build-dependencies)\]' Cargo.toml; then
  echo "clean-lines: [dev-dependencies] and [build-dependencies] are forbidden" >&2
  fail=1
fi

deps=$(awk '/^\[dependencies\]/{f=1;next} /^\[[a-z-]+\]/{f=0} f' Cargo.toml \
  | grep -vE '^\s*#' | grep -vE '^\s*$' \
  | sed -E 's/^[[:space:]]*([A-Za-z0-9_-]+).*/\1/')

for d in $deps; do
  if ! echo " $allowed " | grep -q " $d "; then
    echo "clean-lines: forbidden dependency '$d' (allowed: $allowed)" >&2
    fail=1
  fi
done
echo "clean-lines: dependencies = $(echo "$deps" | tr '\n' ' ')"

# --- 2. No product or platform names in src/ ---
if found=$(grep -rniE "$forbidden" src/); then
  echo "$found" >&2
  echo "clean-lines: forbidden name found in src/" >&2
  fail=1
fi

if [ "$fail" -ne 0 ]; then
  echo "clean-lines: FAILED" >&2
  exit 1
fi
echo "clean-lines: OK"
