# Frabi

Frabi is a fullscreen, controller-friendly launcher for games registered in
[Drabi](https://github.com/khanhtranrk/drabi). It shows local SteamGridDB
artwork and recently played games, and manages the Drabi library through
Drabi's CLI. Frabi also works as the Station client for the Urabi compositor.

## Quick start

Frabi runs on Linux and needs a graphical session, a working GPU driver,
Rust 1.89 or newer, pkg-config, and the libudev development headers to build.
Use [Drabi v0.1.3](https://github.com/khanhtranrk/drabi/releases/tag/v0.1.3)
or a build that provides `drabi game library` and `drabi game session status`.

```sh
cargo build --locked
./target/debug/frabi --drabi /path/to/drabi
```

With a compatible Drabi on PATH, run `./target/debug/frabi`. To install
Frabi for the current user, run `cargo install --path . --locked`.

## Controls

| Action | Keyboard | Controller |
| --- | --- | --- |
| Navigate | Arrow keys | D-pad |
| Select, play, or open | Enter | A |
| Go back | Escape | B |
| Switch tabs | Q / E | LB / RB |
| Manage the selected game | M | Y |
| Open Tools | T | X |
| Open the optional system menu | F1 | Start |

On-screen hints follow the last input device used. Controller hints show
Xbox glyphs by default and PlayStation face glyphs when a DualShock or
DualSense controller is detected.

The **Library** and **Recently played** tabs show Drabi games. On the game
details screen, **Manage** offers artwork refresh, shortcut creation and
removal, uninstall and removal of the registration. **Tools** offers Add game,
Install game, runtime diagnostics and UMU updates. Destructive actions ask
for confirmation, and their Drabi output is shown when they finish.

Text fields such as ID, Name, paths and arguments need a keyboard. Controller
and D-pad navigate fields and toggles; file and folder paths open an in-app
picker instead of an external dialog.

See the [user guide](docs/user-guide.md) for Urabi setup, runtime tools,
storage, and troubleshooting. The [architecture guide](docs/architecture.md)
documents the CLI contract and the game launch lifecycle. See
[AGENTS.md](AGENTS.md) for build and verification commands.

## Contributing

All changes follow an issue-first, pull-request-based workflow. See [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md).
