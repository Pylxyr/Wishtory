#!/usr/bin/env bash
# Downloads the signed feeds that the rolling `catalog-v1` release publishes now into <dir>
# (<name>.envelope.json for catalog, banners, rules and the manifest) and lists every asset name in
# <dir>/assets.txt. Needs the GitHub CLI with GH_TOKEN and GITHUB_REPOSITORY set.
#
# "The release does not exist yet" is the only case treated as nothing published. Any other
# failure (network, auth, rate limit) stops the caller, and so does a release without one of the
# four files (an upload that failed half-way leaves that): reading either as "first publish" would
# make the workflow publish a version number that may be lower than the live one, which every app
# ignores. ALLOW_MISSING=true goes on without the missing files, once the versions have been checked
# by hand (docs/game-catalog-updates.md, "When an upload failed").
set -euo pipefail
dir="${1:?usage: fetch-published.sh <dir>}"
mkdir -p "$dir"
: > "$dir/assets.txt"

# Three tries with a time limit each; a 404 is an answer. `timeout` is skipped where it is not the
# coreutils one (Windows has its own command of that name).
limit=()
if timeout --version >/dev/null 2>&1; then limit=(timeout 120); fi
attempt_gh() {
  local attempt out
  for attempt in 1 2 3; do
    if out="$("${limit[@]}" gh "$@" 2>&1)"; then
      printf '%s\n' "$out"
      return 0
    fi
    if grep -q 'HTTP 404' <<<"$out" || [ "$attempt" -eq 3 ]; then break; fi
    sleep "${RETRY_DELAY:-$((attempt * 5))}"
  done
  printf '%s\n' "$out"
  return 1
}

# An upload in progress looks like a failed one for a moment, because --clobber deletes a file before it
# sends the new one. So the list is read again a few times before a file counts as missing.
rounds=5
for round in $(seq "$rounds"); do
  if ! out="$(attempt_gh api "repos/${GITHUB_REPOSITORY:?}/releases/tags/catalog-v1" --jq '.assets[].name')"; then
    if grep -q 'HTTP 404' <<<"$out"; then
      echo "The catalog release does not exist yet: nothing is published."
      exit 0
    fi
    echo "Could not read the catalog release: $out" >&2
    exit 1
  fi
  printf '%s\n' "$out" > "$dir/assets.txt"
  missing=()
  failed=""
  for name in catalog banners rules manifest; do
    rm -f "$dir/$name.envelope.json"
    if grep -qx "$name.envelope.json" "$dir/assets.txt"; then
      if ! out="$(attempt_gh release download catalog-v1 --pattern "$name.envelope.json" --dir "$dir" --clobber)"; then
        failed="Could not download $name.envelope.json: $out"
        break
      fi
    else
      missing+=("$name.envelope.json")
    fi
  done
  if [ -z "$failed" ] && [ "${#missing[@]}" -eq 0 ]; then break; fi
  if [ "$round" -lt "$rounds" ]; then sleep "${RETRY_DELAY:-15}"; fi
done
if [ -n "$failed" ]; then
  echo "$failed" >&2
  exit 1
fi
if [ "${#missing[@]}" -gt 0 ] && [ "${ALLOW_MISSING:-}" != true ]; then
  {
    echo "::error::The catalog release exists but lacks: ${missing[*]}. Nothing is published from here."
    echo "An upload most likely failed half-way. Apps ignore a version lower than one they have, so first check that"
    echo "the version in the matching catalog/<name>.json is higher than the last one published (the published"
    echo "manifest names it under \"components\"), then run 'Publish signed game catalog' with 'allow_missing' ticked."
    echo "If the manifest is what is missing, give 'manifest_min' too."
  } >&2
  exit 1
fi
