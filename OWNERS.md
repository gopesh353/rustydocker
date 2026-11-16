# Worker ownership map (Phase 1)

Five workers run **in this same worktree**. Only edit the files listed under your
name. If you need a shared file changed (`Cargo.toml`, `lib.rs`, `views/mod.rs`,
`state.rs`, `app.rs`, `types.rs`, `command.rs`), message the coordinator instead
of editing it.

| Worker | Owns | Must not touch |
|---|---|---|
| W1 `core` | `crates/docker-core/src/{containers.rs, logs.rs, stats.rs, error.rs}` and the **internals** of `client.rs` (keep `spawn`, `ServiceHandle`, `EventSink` and the request match structure) | every `crates/app/**`, `types.rs`, `command.rs`, `lib.rs` |
| W2 `shell` | `crates/ui-kit/**`, `crates/app/src/{app.rs, state.rs, keys.rs}`, `crates/app/src/views/detail/mod.rs` | `crates/docker-core/**`, the five panel views, `config.rs` |
| W3 `containers-ui` | `crates/app/src/views/containers.rs`, `views/detail/{logs.rs, stats.rs}`, `crates/app/src/terminal.rs` | `state.rs`, `app.rs`, `views/mod.rs`, other views |
| W4 `resources-ui` | `crates/app/src/views/{images.rs, volumes.rs, networks.rs}`, `views/detail/inspect.rs`, `crates/docker-core/src/{images.rs, volumes.rs, networks.rs}` | `containers.rs`, `client.rs`, `types.rs` |
| W5 `compose` | `crates/app/src/views/projects.rs`, `crates/docker-core/src/compose.rs`, `crates/app/src/config.rs` | everything else (integration wires it) |

## Rules

1. **Contracts are frozen.** `crates/docker-core/src/types.rs` and `command.rs`
   define the data model and request/event enums. Add variants only with the
   coordinator's approval; never rename or delete existing items.
2. **Build in your own target dir** so we do not serialize on the cargo lock:
   `CARGO_TARGET_DIR=target/w1 cargo build -p docker-core` (use your number).
3. **Never run git writes** (`add`, `commit`, `checkout`, `stash`, `reset`). You
   may run `git status` / `git diff`. The coordinator commits.
4. **Never touch pre-existing Docker resources.** Tests may only create and
   remove names starting with `rustydocker-test-` or `rustydocker-e2e-`. The
   container `openshorts-backend` is off limits. No `docker system prune`.
5. **No blocking work on the UI thread.** Every daemon call goes through the
   `docker-core` service; the UI only sends `Request` and drains `Event`.
6. **Finish with evidence:** the exact commands you ran plus a short result
   summary, and a list of files you changed.
7. **Do not add dependencies yourself.** Ask the coordinator; they edit the
   workspace manifest to keep it conflict-free.
