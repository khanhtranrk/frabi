# Architecture and integration

Frabi is a single Bevy application. Drabi manages Windows game execution and
owns the configuration and data that feed the game library. Frabi exits while
a game runs and Drabi starts it again when the managed session ends.

## Drabi CLI contract

| Invocation | Result |
| --- | --- |
| `drabi game library` | JSON array with game ID and name, optional local artwork paths, installation metadata, playtime and recent history |
| `drabi game session status` | JSON value `"idle"`, `{"game":"<id>"}`, or `"busy"` for the current compositor |
| `drabi game session start -- <id>` | Starts a detached managed launch and writes its log path to stdout; `--on-exit` names a command to run after the session lock is released |
| `drabi game add --id ... --name ... --exe ... --runtime ...` | Registers an installed game |
| `drabi game install <installer> ...` | Runs an installer and registers the game |
| `drabi game artwork <id>` | Refreshes cached artwork |
| `drabi game create-shortcut <id>` / `remove-shortcut <id>` | Manages desktop shortcuts |
| `drabi game uninstall <id>` | Runs the Drabi uninstaller; Frabi pipes `yes` to its prompt after its own confirmation |
| `drabi game remove <id>` | Removes the registration, artwork and history |
| `drabi doctor` | Checks runtime prerequisites |
| `drabi update` | Checks for UMU updates |

Frabi reads the catalog when it opens and refreshes session status
asynchronously. Drabi validates the game ID and keeps an operating-system
lock through game execution and post-exit cleanup. The compositor display
environment must match between the launch and status commands.

## Render and background work

Bevy updates selection borders and labels in place when navigating within
a library page. Artwork is decoded on demand on the task pool and retained in
a bounded least-recently-used cache shared by tabs, pagination and details.
Cached textures appear directly instead of replaying fade-in; catalog or
artwork refreshes clear the cache and memory pressure evicts artwork outside
the current view.

Drabi commands run on background tasks, including add, install and install
output capture. One command runs at a time while its modal displays progress.
When a command changes games, Frabi reloads the catalog and preserves the
selected game ID; artwork refreshes clear the texture cache so rewritten files
reload. Forms and confirmations use modal state, and file selection uses an
in-app picker backed by `std::fs::read_dir`. The optional power menu keeps
confirmation in the UI and sends authorized requests through logind.

Input hints remember whether the last input came from a keyboard or a
controller and render only that device's key or button glyphs. Hint bars update
in place when the active device changes, without rebuilding artwork. Controller
names select PlayStation face glyphs for DualShock/DualSense devices and Xbox
glyphs otherwise.
