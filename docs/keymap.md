# Using RustyDocker

RustyDocker is **mouse-first**. Every action is a visible, labelled button; there
are no keyboard shortcuts to learn. Text boxes (search, settings) still accept
typing, of course.

---

## The layout

| Area | What it does |
| :--- | :--- |
| **Left rail** | Switches between Projects, Containers, Images, Volumes and Networks. The number shows how many items are in each section. |
| **Title bar** | Theme toggle, Settings, and Help. |
| **Panel header** | The section title, a one-line explanation, a search box, and a Refresh button. |
| **Action row** | Buttons that act on the selected item, with plain-language labels. |
| **Details** | Logs, Stats and Inspect tabs for the selected container. |
| **Status bar** | What to do next, a colour legend, layout, refresh speed, and connection state. |

---

## Containers

1. Click a container in the list.
2. Use the buttons above its details:
   - **Start** / **Stop** — run or stop the container.
   - **Restart** — stop and start it again.
   - **Pause** / **Resume** — freeze it without stopping it.
   - **Open terminal** — open a lightweight shell inside the running container, in a Terminal tab in the app. Type a command and press Enter (or click Run); scrollback appears in place. No external terminal window.
   - **Run command…** — run one of your saved commands inside it.
   - **Open in browser** — open its first published HTTP port.
   - **Remove** — delete it (asks for confirmation).
3. Use the **Logs**, **Stats**, **Inspect** and **Terminal** tabs to look inside.

## Compose projects

1. Click a project.
2. Use **Start**, **Stop** or **Restart** to act on all of its services.
3. **View logs** switches to the Containers section and streams the first
   service's logs.

## Images, volumes and networks

1. Click an item to select it. Clicking an image also shows its layers.
2. Use **Remove selected** to delete it, or **Prune unused** to clean up things
   Docker no longer needs.

---

## Overlays

- **Help** (title bar) — the same guide, always available.
- **Settings** (title bar) — refresh interval and whether stopped containers are
  listed. Changes are saved to `~/.config/rustydocker/config.toml`.
- **Remove / Clean up** — destructive actions always show a confirmation dialog
  with the item name. Click **Cancel** or the dimmed background to back out.

## Status colours

| Dot | Meaning |
| :--- | :--- |
| Green | Running normally |
| Amber | Paused or restarting |
| Grey | Stopped |

Colour is used **only** for these dots. Everything else is black, white and grey.
