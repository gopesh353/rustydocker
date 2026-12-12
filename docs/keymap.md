# Using RustyDocker

Use the sidebar to switch between Projects, Containers, Images, Volumes, and
Networks. Search within a section or click **Refresh** to reload it. The
connection status appears in the sidebar and status bar.

## Containers

- If the list is empty, click **Run example** to start a small website. Click
  **Open in browser** once it starts. Use **Stop** when you’re done.
- Select a container to see **Logs**, **Stats**, **Inspect**, and **Terminal**.
  Use **Start**, **Stop**, and **Restart** to manage it. Published port mappings
  appear above the tabs.
- Click **Open terminal** to start a shell inside a running container. The
  container needs `sh`. Click the terminal area and type into the shell.
- Open **More** for **Pause**, **Saved commands**, and container removal.
  Use **Resume** to resume a paused container. Stop a running container before
  removing it.

## Projects

Use **Add project folder…** to select a local folder. If the folder picker is
unavailable, enter the full path. RustyDocker saves the project for the next
launch. Click **Forget folder** to remove the saved entry.

- **Compose projects** use the Compose file when the folder also contains a
  Dockerfile. Use **Start**, **Stop**, and **Restart** to control the services.
  **Remove project containers…** is a separate action.
- **Dockerfile projects** offer **Build & run…**. You can set TCP port
  mappings, environment variables, and host mounts before building. Published
  ports bind to `127.0.0.1`. Mounts are read-only by default. RustyDocker
  remembers ports and mounts, and passes environment values to Docker for
  the container being created.
- **View logs** opens a project container’s logs in the Containers section.

## Images, volumes, and networks

Select an item to inspect it or use **Remove selected**. Click **Clean up**
in the title bar to choose a resource type and see the items eligible for
removal. The Images view also offers **Review untagged images**. Deleting a
volume permanently deletes the data stored in it.

## Settings

Use **Settings** in the title bar to adjust the refresh interval and choose
whether to show stopped containers. The default config is
`~/.config/rustydocker/config.toml`, or under `$XDG_CONFIG_HOME/rustydocker`
when it is set. Pass `--config <path>` to choose another file.
