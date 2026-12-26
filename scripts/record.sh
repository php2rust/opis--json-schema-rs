#!/usr/bin/env bash
# Record vectors from real PHP (the oracle) for the Rust tests.
#
#   scripts/record.sh CRATE TARGET
#
# Each target runs oracle/recorders/<target>.php in the oracle image and
# writes its JSON to crates/<CRATE>/tests/data/<target>.json. Set
# PHP_BIN to run another PHP instead, or ORACLE_IMAGE to run the PHP of
# another Docker image (say which version in the commit).
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
crate=${1:?usage: scripts/record.sh CRATE TARGET}
target=${2:?usage: scripts/record.sh CRATE TARGET}
recorder=oracle/recorders/$target.php
[[ -f $recorder ]] || { echo "no recorder $recorder" >&2; exit 2; }
mkdir -p "crates/$crate/tests/data"
out=crates/$crate/tests/data/$target.json
if [[ -n ${PHP_BIN:-} ]]; then
  "$PHP_BIN" "$recorder" > "$out"
elif [[ -n ${ORACLE_IMAGE:-} ]]; then
  docker run --rm -v "$root:/work:ro" -w /work --entrypoint php "$ORACLE_IMAGE" \
    -d display_errors=stderr "$recorder" > "$out"
else
  # The first run builds the image; its log must not go into the JSON.
  docker compose -f oracle/compose.yaml build --quiet >&2
  docker compose -f oracle/compose.yaml run --rm -T php "$recorder" > "$out"
fi
echo "wrote $out"
