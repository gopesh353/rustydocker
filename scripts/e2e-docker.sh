#!/usr/bin/env bash
# Live end-to-end smoke test against the local Docker daemon.
# SAFETY: only ever creates, mutates and removes resources prefixed
# `rustydocker-e2e-`. Never touches pre-existing containers/images/volumes.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

prefix="rustydocker-e2e-$$"
compose_dir="/tmp/${prefix}-compose"
printf -v folder_project_id '%032x' "$$"
export RUSTYDOCKER_E2E_IMAGE="${RUSTYDOCKER_E2E_IMAGE:-alpine:3.22}"
cleanup() {
  if [[ -f "$compose_dir/compose.yaml" ]]; then
    (cd "$compose_dir" && docker compose -p "$prefix" down -v --remove-orphans) >/dev/null 2>&1 || true
  fi
  if [[ -f "$compose_dir/saved project/compose.yaml" ]]; then
    (cd "$compose_dir/saved project" && docker compose -p "${prefix}-saved" down -v --remove-orphans) >/dev/null 2>&1 || true
  fi
  docker rm -f "rustydocker-${folder_project_id}" >/dev/null 2>&1 || true
  docker image rm "rustydocker-project:${folder_project_id}" >/dev/null 2>&1 || true
  rm -rf "$compose_dir"
  docker rm -f "${prefix}-a" "${prefix}-b" >/dev/null 2>&1 || true
  docker volume rm "${prefix}-vol" "${prefix}-reviewed" "${prefix}-created-after-review" >/dev/null 2>&1 || true
  docker network rm "${prefix}-net" >/dev/null 2>&1 || true
}
trap cleanup EXIT

docker volume create "${prefix}-vol" >/dev/null
docker network create "${prefix}-net" >/dev/null
docker run -d --name "${prefix}-a" --network "${prefix}-net" "$RUSTYDOCKER_E2E_IMAGE" \
  sh -c 'echo rustydocker-e2e-ready; exec sleep 3600' >/dev/null
docker run -d --name "${prefix}-b" -v "${prefix}-vol:/data" "$RUSTYDOCKER_E2E_IMAGE" sleep 3600 >/dev/null

# A throwaway compose project so project discovery and actions are covered too.
mkdir -p "$compose_dir"
cat >"$compose_dir/compose.yaml" <<'YAML'
services:
  one:
    image: ${RUSTYDOCKER_E2E_IMAGE}
    command: ["sh", "-c", "echo one-ready; exec sleep 3600"]
  two:
    image: ${RUSTYDOCKER_E2E_IMAGE}
    command: ["sh", "-c", "echo two-ready; exec sleep 3600"]
YAML
(cd "$compose_dir" && docker compose -p "$prefix" up -d) >/dev/null

export RUSTYDOCKER_E2E_PREFIX="$prefix"
export RUSTYDOCKER_E2E_COMPOSE="$prefix"
export RUSTYDOCKER_E2E_COMPOSE_DIR="$compose_dir"
export RUSTYDOCKER_E2E_FOLDER_ID="$folder_project_id"
cargo test -p docker-core --features live-tests -- --ignored --nocapture --test-threads=1
echo "e2e ok: $prefix"
