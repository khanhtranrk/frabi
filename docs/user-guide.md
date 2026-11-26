# Using Frabi

## Prepare the game library

Register games in Drabi with `drabi game add` or `drabi game install`.
Check the frontend catalog with `drabi game library`. For artwork, set
`STEAMGRIDDB_API_KEY` in Drabi's environment and use
`drabi game artwork <id>`. Frabi reads the artwork already cached by Drabi
and displays fallback tiles when artwork is missing.

Use `frabi --drabi /path/to/drabi` if PATH resolves to an older Drabi
installation. Paths in examples are placeholders for your installed binaries.

## Use Frabi in Urabi

Set Urabi's Station command in its configuration
(`$XDG_CONFIG_HOME/urabi/urabi.toml`, or `~/.config/urabi/urabi.toml`).

```toml
[station]
exec_command = ["/path/to/frabi", "--drabi", "/path/to/drabi"]
fullscreen = true
close_when_unfocused = true
```

With both commands installed on PATH, `exec_command = ["frabi"]` is enough.
Frabi remains open while starting a game or application. With
`close_when_unfocused` enabled, Urabi closes Frabi when another window takes
focus. Use the Station shortcut configured in Urabi to reopen it.

Drabi tracks one managed launch per compositor session. Frabi displays
**Running** and disables Play while that session is held. Closing Frabi
leaves the managed launch running. Drabi releases the session after game
cleanup finishes. Shortcuts that invoke the ordinary `drabi run` command
remain available in Applications and use the normal CLI launch behavior.

## Applications and settings

The Applications tab reads visible XDG desktop entries from the user and
system data directories. Select an entry with Enter or A to open it through
`gio launch`. The GLib command-line tools package provides `gio`.
D-Bus-activated apps may open through an existing desktop session.

In Settings, use Up/Down to select a row and Left/Right to switch display
devices or adjust a slider. Enter/A activates **Mute**, **Refresh devices**,
or a preference.

| Feature | Runtime tool |
| --- | --- |
| Kernel backlight, including ddcci | `brightnessctl` |
| External monitor DDC/CI | `ddcutil` |
| Default PipeWire volume and mute | `wpctl` |
| Optional restart and shutdown | `busctl` and systemd-logind |

Hardware calls use `timeout` from GNU coreutils and your existing user
permissions. For external brightness, the monitor must support DDC/CI and
the user must have access to its I²C adapter. Frabi refreshes readings when
Settings opens or when you choose **Refresh devices**.

To show the system menu, add `--system` to the Frabi command and use F1
or Start. Restart and Shutdown require an explicit confirmation. The
system's Polkit policy governs authorization. Logout closes the Frabi client.
Use Urabi's quit binding to end the compositor session.

## Storage and troubleshooting

- Frabi saves preferences under `${XDG_CONFIG_HOME:-$HOME/.config}/frabi/preferences.json`.
  It reads legacy Drabi Station preferences when there is no Frabi preferences file.
- Drabi keeps registrations, artwork, play history and runtime files in its
  existing XDG directories. Session launch logs are under
  `${XDG_DATA_HOME:-$HOME/.local/share}/drabi/logs`.
- If Frabi exits before showing a window, run it from a terminal and read the
  diagnostic. Verify `drabi game library` and `drabi game session status`
  work with the same Drabi executable.
- If brightness or audio is unavailable, check the tool, device access and
  session services, then select **Refresh devices**.
