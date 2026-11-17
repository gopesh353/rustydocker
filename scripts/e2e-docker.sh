#!/usr/bin/env bash
# Live end-to-end smoke test against the local Docker daemon.
# SAFETY: only ever creates, mutates and removes resources prefixed
# `rustydocker-e2e-`. Never touches pre-existing containers/images/volumes.
set -euo pipefail
cd "$(dirname "$0")/.."

prefix="rustydocker-e2e-$$"
cleanup() {
  docker rm -f "${prefix}-a" "${prefix}-b" >/dev/null 2>&1 || true
  docker volume rm "${prefix}-vol" >/dev/null 2>&1 || true
  docker network rm "${prefix}-net" >/dev/null 2>&1 || true
}
trap cleanup EXIT

docker volume create "${prefix}-vol" >/dev/null
docker network create "${prefix}-net" >/dev/null
docker run -d --name "${prefix}-a" --network "${prefix}-net" alpine \
  sh -c 'echo rustydocker-e2e-ready; exec sleep 3600' >/dev/null
docker run -d --name "${prefix}-b" -v "${prefix}-vol:/data" alpine sleep 3600 >/dev/null

export RUSTYDOCKER_E2E_PREFIX="$prefix"
cargo test -p docker-core --features live-tests -- --ignored --nocapture
echo "e2e ok: $prefix"
