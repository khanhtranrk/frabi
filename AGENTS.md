# Working on Frabi

## Mandatory contribution workflow

Follow [CONTRIBUTING.md](CONTRIBUTING.md) before making changes. Reuse or create an issue, work on a dedicated branch, validate changes, and open or update a linked PR targeting the default branch. Never commit or push directly to the default branch, merge a PR, or bypass the workflow. Use English for repository-facing contributions. Report blockers and actual validation results. Leave merging to the maintainer.


Read [README.md](README.md), the [user guide](docs/user-guide.md), and the
[architecture guide](docs/architecture.md) before changing launch, session,
or navigation behavior.

## Code map

| Path | Responsibility |
| --- | --- |
| `src/main.rs` | CLI arguments, Bevy setup, input, library state, preferences and session refresh |
| `src/drabi.rs` | Drabi CLI commands and JSON response types |
| `src/applications.rs` | XDG desktop entry discovery and GIO launch |
| `src/system.rs` | Optional system actions through logind |
| `src/ui/screens.rs` | Library, game details, applications and settings views |
| `src/ui/textures.rs` | Local image decoding, texture lifetime and artwork transitions |
| `src/ui/hardware.rs` | Display and audio commands and parsers |
| `src/ui/hardware_settings.rs` | Asynchronous hardware work and slider request coalescing |
| `src/ui/system_menu.rs` | Power menu and confirmation flow |

## Invariants

- Read the game catalog and session status through Drabi's CLI. Drabi owns
  game registration, artwork management, Proton, UMU and playtime.
- Frabi stays open while starting an app or game. Urabi owns focus and
  applies its Station window policy.
- Keep subprocess waits and image decoding off Bevy's update thread.
- Preserve cover entities when keyboard or controller focus changes within
  a library page.
- Use GIO to launch desktop files. Keep hardware controls usable independently
  and run them with the current user's permissions.
- Confirm restart and shutdown before requesting them through logind.

## Verification

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
```

For changes to compositor integration, use an isolated XDG setup and run Frabi
inside Urabi nested. Use game and application fixtures when testing focus and
session recovery. Use fixture commands for hardware writes and power requests.
