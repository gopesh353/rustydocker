# RustyDocker Keymap Reference

RustyDocker is keyboard-first. Every action can be performed without taking your hands off the keyboard.

---

## Global Navigation

| Key | Description |
| :--- | :--- |
| `1` | Focus **Projects** panel (docker-compose) |
| `2` | Focus **Containers** panel |
| `3` | Focus **Images** panel |
| `4` | Focus **Volumes** panel |
| `5` | Focus **Networks** panel |
| `Tab` | Cycle through panels sequentially |
| `[` | Switch to previous panel |
| `]` | Switch to next panel |
| `/` | Focus filter input bar (fuzzy search across names/IDs/tags) |
| `b` | Open bulk prune / clean-up menu |
| `c` | Open custom command menu |
| `+` / `_` | Cycle screen mode: Normal / Half / Full-width detail view |
| `F2` | Open interactive configuration editor |
| `?` | Toggle in-app help overlay showing contextual bindings |
| `Esc` | Clear active filter or close open overlay / modal |
| `q` | Quit application |

---

## Panel-Specific Keybindings

### 1. Containers Panel (`2`)

| Key | Description |
| :--- | :--- |
| `j` / `Down` | Move selection down |
| `k` / `Up` | Move selection up |
| `g` | Jump to top of container list |
| `G` | Jump to bottom of container list |
| `m` | Switch to **Logs** tab (with auto-follow tail and live streaming) |
| `a` | Attach / follow read-only log stream |
| `s` | Start stopped container or Stop running container |
| `r` | Restart container |
| `p` | Pause / Unpause container |
| `d` | Remove container (requires confirmation if running) |
| `E` | Spawn interactive shell (`/bin/sh` or `/bin/bash`) in external terminal |
| `i` | Switch to **Inspect** tab (formatted JSON inspection) |
| `w` | Open container's first published HTTP port in default web browser |

### 2. Images Panel (`3`)

| Key | Description |
| :--- | :--- |
| `j` / `Down` | Move selection down |
| `k` / `Up` | Move selection up |
| `d` | Remove selected image |
| `b` | Prune dangling / untagged images |
| `i` | Inspect image metadata and layer history |

### 3. Volumes Panel (`4`)

| Key | Description |
| :--- | :--- |
| `j` / `Down` | Move selection down |
| `k` / `Up` | Move selection up |
| `d` | Remove selected volume |
| `b` | Prune all unused volumes |
| `i` | Inspect volume driver, mountpoint, and references |

### 4. Networks Panel (`5`)

| Key | Description |
| :--- | :--- |
| `j` / `Down` | Move selection down |
| `k` / `Up` | Move selection up |
| `d` | Remove selected network |
| `b` | Prune all unused networks |
| `i` | Inspect network driver, IPAM configuration, and attached containers |

### 5. Compose Projects Panel (`1`)

| Key | Description |
| :--- | :--- |
| `j` / `Down` | Move selection down |
| `k` / `Up` | Move selection up |
| `u` | Run `compose up -d` for selected project |
| `d` | Run `compose down` for selected project |
| `r` | Run `compose restart` for selected project |
| `m` | View logs for first service of project |
| `i` | View compose project configuration and discovered services |

---

## Overlays & Modals

- **Help Overlay (`?`)**: Shows active panel commands first, followed by global shortcuts. Press `?` or `Esc` to dismiss.
- **Bulk Prune Menu (`b`)**: Fast access to prune stopped containers, dangling images, unused volumes, and unused networks.
- **Config Editor (`F2`)**: In-app viewer and editor for `~/.config/rustydocker/config.toml` (auto-refresh frequency, theme overrides, custom commands).
- **Custom Commands (`c`)**: Execute custom shell commands defined in configuration against selected container.
