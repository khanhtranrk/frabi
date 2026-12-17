# Frabi: game-library UI for Drabi

## Intent

Frabi should be a complete, controller-friendly front end for a Drabi game
library. The applications browser, hardware settings, and Frabi preferences
are not needed and add maintenance cost. Setup and maintenance should be
possible from Frabi itself, without remembering Drabi CLI commands.

The user picked approach B: manage existing games plus add/install games.
Approach A (manage only) was too limited; approach C (cover every Drabi
command) was rejected because `game edit` is editor-driven and the remaining
proton/wine/prefix commands are rarely used from a couch.

## Goals

- Remove the Applications and Settings screens and the code that only serves
  them.
- Keep the library, recently played, game details, artwork, and optional
  `--system` power menu.
- Add game management from the details screen: refresh artwork, create/remove
  shortcut, uninstall, remove registration.
- Add game registration and installer launch from a Tools menu.
- Keep Drabi as the single owner of game data. Frabi only calls its CLI and
  reads its JSON.
- Keep the interface usable with a controller for navigation, and with a
  keyboard for text entry.

## Non-goals

- Editing `game.toml` or invoking `drabi game edit`.
- Proton/Wine discovery, prefix inspection, and runner registration.
- Replacing Drabi's installer or artwork implementation.
- A settings screen, display/audio controls, or application launching.
- Controller-only text entry (typing a name or path with a D-pad).

## Anti-goals

- A UI that silently mutates Drabi state without confirmation.
- Blocking Bevy's update thread on a subprocess.
- Duplicating Drabi's validation or writing its files directly.
- Losing the user's library selection after a refresh.

## Constraints

- `AGENTS.md`: read the catalog and session status through Drabi's CLI; keep
  subprocess waits off Bevy's update thread; preserve cover entities on focus
  changes; confirm destructive actions.
- Drabi is available at `/usr/bin/drabi`; `--drabi` still selects another
  executable.
- `drabi game add` works non-interactively when `--id`, `--name`, `--exe`,
  `--runtime`, `--prefix`, and `--working-dir` are supplied. It emits an
  artwork warning on stderr but exits successfully.
- `drabi game install` runs an installer; it may open a GUI window and take a
  long time.
- Frabi runs fullscreen under Urabi. An external file dialog would take focus
  and may trigger Urabi's `close_when_unfocused`, so file selection stays
  in-app.

## Approaches considered

1. **A: manage existing games only.** Smallest diff. Still needs the CLI for
   `game add` and `game install`.
2. **B: A plus add/install forms.** Covers everyday setup. Needs text input
   and a file picker, but no new dependencies if both are in-app.
3. **C: expose every Drabi command.** Includes editor-driven and rare
   runtime/prefix commands. Too much UI for little use.

B is selected.

## Design

### Modules after the change

| Path | Responsibility |
| --- | --- |
| `src/main.rs` | CLI args, Bevy setup, library state, input routing, session refresh |
| `src/drabi.rs` | All Drabi CLI commands and JSON types |
| `src/ui/screens.rs` | Library/Recent grid, details, manage menu |
| `src/ui/forms.rs` | Text fields, add/install forms, validation |
| `src/ui/picker.rs` | In-app file/directory picker |
| `src/ui/modal.rs` | Confirmation, job progress/result, shared modal rendering |
| `src/ui/textures.rs` | Unchanged artwork decoding/cache |
| `src/ui/system_menu.rs` | Unchanged optional power menu |
| `src/system.rs` | Unchanged logind actions |

Deleted: `src/applications.rs`, `src/ui/hardware.rs`,
`src/ui/hardware_settings.rs`. Deleted dependencies: `walkdir`, `tempfile`,
`directories` (home comes from `$HOME`).

### Screens and input

`Screen` becomes `Library` and `Recent`. `View` becomes `Grid` and `Details`.
The header keeps two tabs; `Q`/`E` or `LB`/`RB` still switch them.

Details screen:

- `Enter`/`A`: play, when the session is idle.
- `M`/`Y` (North): open the Manage menu.
- `Esc`/`B`: back.

Manage menu rows:

1. Refresh artwork
2. Create shortcut
3. Remove shortcut
4. Uninstall
5. Remove game

`Uninstall` and `Remove game` open a confirmation modal. Uninstall asks whether
to purge the dedicated prefix; default is no. All other rows run immediately
and show the command output in a result modal.

Library screen:

- `T`/`X` (West): open Tools.
- Tools rows: Add game, Install game, Check runtime (`doctor`), Check for UMU
  update (`update`).

`doctor` and `update` show their text output in a result modal.

### Drabi command layer

`src/drabi.rs` keeps `library`, `running`, and `play`, and adds:

| Function | Command |
| --- | --- |
| `artwork` | `game artwork <id>` |
| `create_shortcut` | `game create-shortcut <id>` |
| `remove_shortcut` | `game remove-shortcut <id>` |
| `uninstall` | `game uninstall <id> [--purge]` |
| `remove` | `game remove <id>` |
| `add` | `game add --id --name --exe --runtime [--prefix] [--working-dir] [--runner]` |
| `install` | `game install <installer> [--id] [--runtime] [--prefix] [--isolated-prefix] [--runner] [--arg]` |
| `doctor` | `doctor` |
| `update` | `update` |

All new functions return `Result<String>` with combined stdout/stderr so the
UI can show Drabi's message. Argument construction is a pure function so it can
be unit-tested without running Drabi. `play` returns the log path printed by
`session start`.

Every mutating command runs on `IoTaskPool` and reports through a job resource.
After add, install, remove, or uninstall succeeds, Frabi reloads the library
and keeps the selected game by ID when it still exists.

### Forms

`forms.rs` owns a `Form` with an ordered list of fields. Supported field types:

- `Text`: single-line, appended/backspaced at the end.
- `Path { kind: File | Directory }`: text plus a Browse action.
- `Toggle`: two values, switched with Left/Right.
- `Action`: Save, Cancel, Browse.

Keyboard: characters append; Backspace deletes; Tab/Down and Shift-Tab/Up move
between fields; Left/Right toggle; Enter activates; Escape cancels. Gamepad:
D-pad moves, A activates, B cancels. Text fields require a keyboard; the form
footer says so when a text field is focused.

Add form fields:

- ID (required, non-empty, no whitespace)
- Name (required, non-empty)
- Executable (required file)
- Runtime (umu/wine, default umu)
- Prefix (optional directory)
- Working directory (optional directory; empty means the executable's parent)
- Runner (optional text)

Install form fields:

- Installer (required file)
- ID (optional)
- Runtime (umu/wine, default umu)
- Prefix (optional directory)
- Isolated prefix (toggle, default off)
- Runner (optional text)
- Installer arguments (optional text, passed as one `--arg`)

Validation happens before the command runs; the first invalid field is focused
and the reason is shown in the form. No Drabi process starts with invalid
input.

### File picker

`picker.rs` reads a directory with `std::fs::read_dir` and shows directories,
then files. `File` pickers show all files; `Directory` pickers show only
directories. The first row is `..` unless already at the root. Enter on a
directory descends; Enter on a file selects it and returns to the form. Back
goes to the parent directory; Back at the starting directory cancels. Read
errors are shown in the picker, not panicked. Hidden entries are shown.

The picker starts at the current field's existing path, otherwise `$HOME`,
otherwise `/`.

### Modal and job state

`modal.rs` defines one resource:

```rust
enum Modal {
    Closed,
    Confirm { title: String, message: String, action: PendingAction },
    Form(FormState),
    Picker(PickerState),
    Output { title: String, message: String },
}
```

Input order is: system menu, modal, details, tabs, grid. A modal consumes input
while open. `PendingAction` is a small enum naming the Drabi command and its
arguments, so confirmation does not store closures.

A `Job` resource holds at most one active `Task<Result<String>>` and its label.
While active, the modal shows the label and a "working" message. On completion
the modal becomes `Output` (success or error). Destructive actions are disabled
while a job is active.

### Preferences

`Preferences`, `preferences.json` reading/writing, `recent_first`, and `motion`
are removed. Recently played keeps its existing last-played ordering. Existing
preference files are left untouched. Artwork transitions stay enabled; the
texture code is unchanged.

The optional `--system` power menu is kept; it is not a settings screen.

### Tests

- `drabi.rs`: argument construction for add/install/uninstall, including
  optional flags and values with spaces.
- `forms.rs`: required-field validation, ID whitespace rejection, toggle
  behavior, and that an invalid form produces no command.
- `picker.rs`: directory listing order and parent navigation using a temporary
  directory.
- `modal.rs`: confirmation only returns the action after the confirming input.
- `screens.rs`: update the existing artwork-entity test for the smaller
  `Library`/`View` types.

### Documentation

Update `README.md`, `docs/user-guide.md`, `docs/architecture.md`, and
`AGENTS.md` code map: remove Applications/Settings instructions, document
Manage/Tools, and list the new Drabi commands. Keep the Drabi CLI contract
table current.

## What is left to the builder

- Exact field order and labels, as long as the fields above exist.
- Whether Add/Install live in one Tools menu or two separate entries.
- The wording of confirmations and result messages.
- Whether to keep the Recently played tab (the design assumes yes).
- Test fixture details for `drabi game add`; the implementation should not
  write to the user's real Drabi data during tests.
