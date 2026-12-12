# Workspace API notes

## GPUI Kit

The application initializes GPUI Kit, registers its assets and theme, and
opens a window backed by a `RustyDocker` entity. Panel views build elements from
the entity's state. Button handlers use `cx.listener` to update state and
`cx.notify()` to request a rerender.

Use `scripts/ui-shot.sh` to capture the running Linux app under Xvfb. It uses
ImageMagick and Mesa lavapipe. For example, set `RUSTYDOCKER_PANEL=images` to
capture the Images view. The script connects to the local Docker Engine.

## Docker service

The UI sends `Request` messages to `docker-core` and applies the resulting
`Event` messages. The service keeps Docker calls and Compose subprocesses
off the UI thread. The GPUI bridge wakes the entity when events arrive.

The core uses Bollard 0.21.1 query builders such as
`ListContainersOptionsBuilder::new().all(true).build()`. Logs and stats are
streams of results. Model fields can be absent, so preserve the distinction
between missing values and zero values when mapping responses.

For the resolved crate versions, use `cargo metadata --locked` and consult
the sources Cargo downloaded into its registry cache.
