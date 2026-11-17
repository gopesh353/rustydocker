#!/usr/bin/env bash
# Live end-to-end smoke test against the local Docker daemon.
# SAFETY: only ever creates, mutates and removes resources prefixed
# `rustydocker-e2e-`. Never touches pre-existing containers/images/volumes.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

prefix="rustydocker-e2e-$$"
compose_dir="/tmp/${prefix}-compose"
cleanup() {
  if [[ -f "$compose_dir/compose.yaml" ]]; then
    (cd "$compose_dir" && docker compose -p "$prefix" down -v --remove-orphans) >/dev/null 2>&1 || true
  fi
  rm -rf "$compose_dir"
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

# A throwaway compose project so project discovery and actions are covered too.
mkdir -p "$compose_dir"
cat >"$compose_dir/compose.yaml" <<'YAML'
services:
  one:
    image: alpine
    command: ["sh", "-c", "echo one-ready; exec sleep 3600"]
  two:
    image: alpine
    command: ["sh", "-c", "echo two-ready; exec sleep 3600"]
YAML
(cd "$compose_dir" && docker compose -p "$prefix" up -d) >/dev/null

export RUSTYDOCKER_E2E_PREFIX="$prefix"
export RUSTYDOCKER_E2E_COMPOSE="$prefix"
export RUSTYDOCKER_E2E_COMPOSE_DIR="$compose_dir"
cargo test -p docker-core --features live-tests -- --ignored --nocapture --test-threads=1
echo "e2e ok: $prefix"
