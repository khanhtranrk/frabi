# Architecture and integration

Frabi is a single Bevy application. Drabi manages Windows game execution and
owns the configuration and data that feed the game library. The compositor
controls focus and the lifetime of the Frabi window.

## Drabi CLI contract

| Invocation | Result |
| --- | --- |
| `drabi game library` | JSON array with game ID and name, optional local artwork paths, installation metadata, playtime and recent history |
| `drabi game session status` | JSON value `"idle"`, `{"game":"<id>"}`, or `"busy"` for the current compositor |
| `drabi game session start -- <id>` | Starts a detached managed launch and writes its log path to stdout |

Frabi reads the catalog when it opens and refreshes session status
asynchronously. Drabi validates the game ID and keeps an operating-system
lock through game execution and post-exit cleanup. The compositor display
environment must match between the launch and status commands.

## Render and system work

Bevy updates selection borders and labels in place when navigating within
a library page. Artwork is decoded on demand on the task pool. Visible
textures are cached for the active screen and released as its contents change.

The hardware settings queue runs commands on background workers, coalesces
slider changes and rate-limits DDC/CI writes. Application launch delegates
desktop entry handling to GIO. Hardware and application errors can be
diagnosed independently from game session state. The optional power menu
keeps confirmation in the UI and sends authorized requests through logind.
