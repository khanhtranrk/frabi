# Frabi

Frabi is a fullscreen, controller-friendly launcher for games registered in
[Drabi](https://github.com/khanhtranrk/drabi). It shows local SteamGridDB
artwork and recently played games, and manages the Drabi library through
Drabi's CLI. Frabi also works as the Station client for the Urabi compositor.

## Install on Linux

Release binaries support x86-64 and AArch64 (ARM64) on Linux with GNU libc
2.35 or newer. Ubuntu 22.04 and compatible newer distributions can use these
binaries. The installer verifies the release as your user and installs the
executable to `/usr/bin/frabi`, requesting `sudo` for that file operation.

### Installation and updates

Install or update to the latest stable release with the same command:

```sh
curl -fsSL https://raw.githubusercontent.com/khanhtranrk/frabi/master/install.sh | sh
```

It verifies SHA-256 before atomically replacing the binary. Frabi has no
configuration or data files of its own; games and artwork are managed by
Drabi. Run the script without `sudo`; it asks for privilege only when writing
to `/usr/bin`.

### Uninstall

Remove the executable with:

```sh
curl -fsSL https://raw.githubusercontent.com/khanhtranrk/frabi/master/uninstall.sh | sh
```

The uninstaller requests `sudo` to remove `/usr/bin/frabi`. Run it as your
user, without `sudo`.

### Download a binary manually

Open [GitHub Releases](https://github.com/khanhtranrk/frabi/releases) and
download `SHA256SUMS` and the binary for your architecture to the same
directory.

| Linux architecture | Release asset |
| --- | --- |
| x86-64 | `frabi-x86_64-unknown-linux-gnu` |
| AArch64 | `frabi-aarch64-unknown-linux-gnu` |

From the download directory, verify the binary before installation. This
example uses x86-64.

```sh
asset=frabi-x86_64-unknown-linux-gnu
awk -v asset="$asset" '$2 == asset' SHA256SUMS | sha256sum --check &&
  sudo install -m 0755 "$asset" /usr/bin/frabi
```

## Quick start

Frabi runs on Linux and needs a graphical session, a working GPU driver,
Rust 1.89 or newer, pkg-config, and the libudev, libasound, Wayland and
xkbcommon development headers to build.
Use [Drabi v0.1.3](https://github.com/khanhtranrk/drabi/releases/tag/v0.1.3)
or a build that provides `drabi game library` and `drabi game session status`.

```sh
cargo build --locked
./target/debug/frabi --drabi /path/to/drabi
```

With a compatible Drabi on PATH, run `./target/debug/frabi`, or `frabi` when
installed. To install Frabi for the current user, run
`cargo install --path . --locked`.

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
DualSense controller is detected. With a mouse or pointer, hover tiles, rows,
form fields and picker entries to focus them and click to activate them.
Library tabs and hint actions such as Tools, Manage, Back and Play are
clickable; modal backdrops block clicks to the screen underneath.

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
