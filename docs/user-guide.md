# Using Frabi

## Prepare the game library

Frabi reads and manages games through Drabi's CLI. You can register games in
Drabi with `drabi game add` or `drabi game install`, or use **Tools** inside
Frabi. Check the frontend catalog with `drabi game library`. For artwork, set
`STEAMGRIDDB_API_KEY` in Drabi's environment and use
`drabi game artwork <id>`. Frabi reads the artwork already cached by Drabi
and displays fallback tiles when artwork is missing.

Use `frabi --drabi /path/to/drabi` if PATH resolves to an older Drabi
installation. Paths in examples are placeholders for your installed binaries.

On-screen hints follow the last device you used: keyboard keycaps for keyboard
input, or Xbox/PlayStation button glyphs for a controller. Hints change in place
as soon as input switches devices.

With a mouse or pointer, hover tiles, menu rows, confirm choices, form fields
and picker rows to focus them, and click to activate them. The Library tabs and
hint actions such as Tools, System, Details, Manage, Back, Play, Select, Close,
Activate, Toggle, Cancel and Open or select are clickable. The backdrop of a
modal or the system menu blocks clicks to the screen underneath.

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
Frabi remains open while starting a game. With `close_when_unfocused` enabled,
Urabi closes Frabi when another window takes focus, including windows opened
by Drabi's installer or uninstaller. Use the Station shortcut configured in
Urabi to reopen it.

Drabi tracks one managed launch per compositor session. Frabi displays
**Running** and disables Play while that session is held. Closing Frabi
leaves the managed launch running. Drabi releases the session after game
cleanup finishes. Manage refuses to open while a game is running. Shortcuts
that invoke the ordinary `drabi run` command remain available from the
desktop environment and use the normal CLI launch behavior.

## Add and install games

Open **Tools** with T or the X controller button from the library screen.
**Add game** registers an executable that is already installed. **Install
game** runs an installer and registers the resulting game. Both open an
in-app form:

- Use Up/Down or the D-pad to move between fields.
- Enter or A opens the file picker on path fields and cycles runtime or
  boolean toggles.
- Left/Right or the D-pad changes toggles.
- Type text with a keyboard. Backspace deletes a character.
- Esc or B cancels the form. Select **Save** to run the command.

Path fields open an in-app file picker that lists directories before files.
Use Up/Down to move, Enter/A to open a directory or select a file, and Esc/B
to go up or cancel. Directory fields include **Use this folder**. The picker
never opens an external dialog, so it does not steal focus from Frabi.

When a command finishes, Frabi shows Drabi's output in a result modal. Close
it with Enter/A or Esc/B. If the command fails, the error text is shown and
any installed files are left in place. Add can register an executable left
behind by a failed install.

## Manage a game

Open a game's details with Enter/A, then press M or Y. The Manage menu
contains:

- **Refresh artwork** reloads artwork through `drabi game artwork`.
- **Create shortcut** and **Remove shortcut** call the matching Drabi
  commands.
- **Uninstall** runs `drabi game uninstall`; prefix files are kept.
- **Remove game** deletes only the Drabi registration, artwork and history.

Uninstall and Remove require confirmation: move to the action and press
Enter/A. Cancel is selected by default. Other actions run immediately in the
background and show their output when finished. The library reloads after
actions that change games, keeping the selected game when it still exists.

## Runtime tools and the system menu

**Tools** also provides **Check runtime** (`drabi doctor`) and **Check for UMU
update** (`drabi update`).

To show the optional system menu, add `--system` to the Frabi command and use
F1 or Start. Restart and Shutdown require an explicit confirmation. The
system's Polkit policy governs authorization. Logout closes the Frabi client.
Use Urabi's quit binding to end the compositor session.

## Storage and troubleshooting

- Drabi keeps registrations, artwork, play history and runtime files in its
  existing XDG directories. Session launch logs are under
  `${XDG_DATA_HOME:-$HOME/.local/share}/drabi/logs`.
- If Frabi exits before showing a window, run it from a terminal and read the
  diagnostic. Verify `drabi game library` and `drabi game session status`
  work with the same Drabi executable.
- If artwork refresh reports a missing title match, provide
  `STEAMGRIDDB_API_KEY` or run `drabi game artwork <id>` with a provider ID in
  a terminal. Frabi shows Drabi's error text when the command cannot continue.
