# Exit Frabi while a game runs

## Intent

Frabi stays resident while a game runs, holding memory the game does not need.
It should exit after starting a game and come back when the game and Drabi's
cleanup finish. Frabi is now a standalone Drabi frontend; Urabi integration is
not part of this change.

## Goals

- Frabi exits once `drabi game session start` succeeds.
- Frabi relaunches itself with the same options after the managed session ends
  and the session lock is released.
- No polling and no extra helper process while the game runs.

## Non-goals

- Trimming Frabi memory without exiting.
- Rewriting the outdated Urabi documentation.
- Compatibility with older Drabi versions without `--on-exit`.
- Single-instance protection for a manually opened Frabi during a game.

## Design

### Drabi

Add `--on-exit <PROGRAM>` and repeatable `--on-exit-arg <ARG>` to
`drabi game session start`. Arguments are passed as argv directly, without a
shell. The `--on-exit` command is optional; `--on-exit-arg` requires it.

The detached launcher waiter (`__wait-runner`) receives the command when it is
present. After the `__session-run` child finishes (game, wineserver cleanup and
lifecycle hooks), the waiter closes the inherited lease descriptors so the
session lock is released and `session status` reports `idle`, then spawns the
on-exit command detached (`setsid`, null stdin, stdout and stderr on the launch
log) without waiting for it, and exits. Spawn failures are printed as a warning to the launch log. The command
does not run when `session start` fails before the waiter starts.

### Frabi

Frabi builds its relaunch argv from the executable path, `--drabi` with the
configured path and `--system` when enabled. On Play it passes that argv to
`drabi game session start` and records success in a shared flag after the
command exits well. A Bevy system exits Frabi when the flag is set. Launch
failure leaves Frabi open with the existing stderr error behavior.

## Accepted limitation

If the user opens Frabi manually while a game is running, the relaunch after
the game exits creates a second Frabi window.
