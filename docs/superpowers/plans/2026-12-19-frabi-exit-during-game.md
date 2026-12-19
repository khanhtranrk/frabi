# Exit Frabi while a game runs Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Frabi exits after a successful game launch and Drabi relaunches it once the managed session ends.

**Architecture:** Drabi's detached launcher waiter gains an optional on-exit argv. It closes the session lease descriptors first, then spawns the on-exit command detached. Frabi passes its own relaunch argv on `session start` and exits when the command succeeds.

**Tech Stack:** Rust, clap, Bevy, Cargo integration tests.

**Spec:** `docs/superpowers/specs/2026-12-19-frabi-exit-during-game-design.md`

## Global Constraints

- On-exit argv is never passed through a shell.
- No fallback for Drabi without `--on-exit`.
- No polling while the game runs and no extra helper process.
- Repository-facing text, issues, PRs and commit messages are English.

## Review Focus

- `--on-exit-arg` values that start with `-` (for example `--drabi`) must reach the on-exit program unchanged.
- The on-exit command must observe `session status` as `idle`; running it before lease release would relaunch Frabi seeing `Game` and disable Play.
- A failed `session start` must not run the on-exit command or exit Frabi.
- An on-exit program that fails to spawn must not fail the completed game session.
- Relative/configured `--drabi` path and `--system` flag must survive relaunch.

---

### Task 1: Drabi on-exit command for managed sessions

Repo: `/home/dkta/Projects/drabi`, branch `feat/20-session-on-exit`.

**Files:**
- Modify: `src/lifecycle.rs` (`detach`, `wait_runner`)
- Modify: `src/game_session.rs` (`start`, `start_game`)
- Modify: `src/main.rs` (`WaitRunner`, `SessionAction::Start`, dispatch)
- Modify: `src/launch.rs:393` (`detach` call)
- Test: `tests/cli.rs`
- Modify: `docs/user-guide.md` (Frontend integration)

**Interfaces:**
- Produces: `lifecycle::OnExit { program: PathBuf, args: Vec<OsString> }`
- Produces: `game_session::start(paths: &Paths, id: &str, on_exit: Option<lifecycle::OnExit>) -> Result<i32>`
- Produces: CLI `drabi game session start --on-exit <PROGRAM> [--on-exit-arg <ARG>]... -- <id>`

- [ ] **Step 1: Write failing CLI tests**

In `tests/cli.rs` add `session_on_exit_runs_after_releasing_the_lock`: register a UMU fixture game whose `umu-run` waits for a `finish` file (copy setup from `game_session_is_available_to_independent_launchers`). Run `drabi game session start --on-exit <script> --on-exit-arg one --on-exit-arg --two -- demo` with `DRABI_BIN` set to `env!("CARGO_BIN_EXE_drabi")`. The script writes `"$@"` to a file and `"$DRABI_BIN" game session status` to another file. Assert start succeeds, status is `{"game":"demo"}`, then touch `finish`, wait for status `idle`, then wait for the status file and assert it trims to `"idle"`, and the args file is `one\n--two\n`.

Add `session_on_exit_does_not_run_when_start_fails`: with no registered game, run `session start --on-exit <marker script> -- missing`, assert failure and the marker file stays absent.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --locked session_on_exit`
Expected: FAIL because `--on-exit` is not a recognized argument.

- [ ] **Step 3: Implement**

`src/lifecycle.rs`:
- Define `pub struct OnExit { pub program: PathBuf, pub args: Vec<OsString> }`.
- Extend `detach(..., on_exit: Option<OnExit>)`; for `DetachedWaiter::Launcher` with `Some`, append `--on-exit <program>` and one `--on-exit-arg <arg>` per argument to the `__wait-runner` command before the final `--`.
- Extend `wait_runner(fds: &[i32], on_exit: Option<OnExit>, argv: &[OsString]) -> Result<i32>`: after the child status returns, close each lease descriptor (wrap each raw fd with `File::from_raw_fd` and drop), then call `run_on_exit`. `run_on_exit` spawns `OnExit.program` with its args, null stdio, and a `pre_exec` calling `setsid`; it does not wait and logs spawn failure with `eprintln!("warning: ...")`.

`src/game_session.rs`: thread `on_exit` through `start` and `start_game` into `detach`.

`src/launch.rs`: pass `None` at the existing `detach` call.

`src/main.rs`:
- `WaitRunner` adds `#[arg(long = "on-exit")] on_exit: Option<PathBuf>` and `#[arg(long = "on-exit-arg", allow_hyphen_values = true)] on_exit_args: Vec<OsString>`.
- `SessionAction::Start` adds `#[arg(long)] on_exit: Option<PathBuf>` and `#[arg(long = "on-exit-arg", allow_hyphen_values = true, requires = "on_exit")] on_exit_args: Vec<OsString>`.
- Dispatch builds `OnExit { program, args: on_exit_args }` when `on_exit` is present, and updates the unreachable pattern.

`docs/user-guide.md`: document `--on-exit`/`--on-exit-arg` in the Frontend integration section (runs after the session lock is released, not stored in game configuration).

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --locked session_on_exit`
Expected: PASS.

- [ ] **Step 5: Run full checks and commit**

Run: `cargo fmt --all -- --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked`
Commit: `feat: add on-exit command to game session start`.

---

### Task 2: Frabi exits during play and relaunches

Repo: `/home/dkta/Projects/frabi`, branch `feat/13-exit-during-game`.

**Files:**
- Modify: `src/drabi.rs` (`play`, add `play_args`)
- Modify: `src/main.rs` (`Controls`, `relaunch_args`, `play_and_signal`, `exit_after_launch`, Play handler, startup)
- Test: `src/drabi.rs` tests, `src/main.rs` tests
- Modify: `docs/user-guide.md`, `docs/architecture.md`, `AGENTS.md`

**Interfaces:**
- Consumes: Drabi CLI `session start --on-exit <PROGRAM> --on-exit-arg <ARG>... -- <id>`
- Produces: `drabi::play_args(id: &str, on_exit: &[OsString]) -> Vec<OsString>`
- Produces: `drabi::play(program: &Path, id: &str, on_exit: &[OsString]) -> Result<()>`

- [ ] **Step 1: Write failing tests**

`src/drabi.rs` tests:
- `play_args_include_on_exit_argv`: `play_args("game-1", &["/usr/bin/frabi", "--drabi", "/usr/bin/drabi"].map(OsString::from))` equals `["game","session","start","--on-exit","/usr/bin/frabi","--on-exit-arg","--drabi","--on-exit-arg","/usr/bin/drabi","--","game-1"]`.
- `play_args_without_on_exit_keep_plain_start`: returns `["game","session","start","--","game-1"]`.

`src/main.rs` tests:
- `relaunch_args_keep_drabi_path_and_system_flag`: `relaunch_args(Path::new("/usr/bin/frabi"), Path::new("/opt/drabi"), true)` equals `["/usr/bin/frabi","--drabi","/opt/drabi","--system"]`; with `false` it omits `--system`.
- `play_signals_only_after_success`: with a fresh `AtomicBool`, `play_and_signal(Path::new("false"), "id", &[], &flag)` is `Err` and flag stays false; then `Path::new("true")` returns `Ok` and sets it.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --locked play_args && cargo test --locked relaunch_args && cargo test --locked play_signals`
Expected: FAIL to compile because the new functions do not exist.

- [ ] **Step 3: Implement**

`src/drabi.rs`: add `play_args` as above; `play` builds the command from `play_args` and keeps the existing status check and error message.

`src/main.rs`:
- Add `relaunch: Vec<OsString>` and `launched: Arc<AtomicBool>` to `Controls`; add `relaunch_args(exe: &Path, drabi: &Path, system: bool) -> Vec<OsString>`.
- In `main`, build `relaunch_args(&std::env::current_exe()?, &options.drabi, options.system)` before `options.drabi` moves into `Controls`; initialize `Arc::new(AtomicBool::new(false))`.
- Add `play_and_signal(program, id, on_exit, launched) -> Result<()>` calling `drabi::play` then storing `true`.
- In the details Play handler, clone `controls.relaunch` and `Arc::clone(&controls.launched)` into the `launch` task using `play_and_signal`.
- Add system `exit_after_launch(controls: Res<Controls>, mut exit: MessageWriter<AppExit>)` that swaps the flag with `false` and writes `AppExit::Success`; add it to the `Update` tuple after `poll_job`.

Docs:
- `docs/user-guide.md`: replace the "Frabi remains open while starting a game" Urabi paragraph with the exit/relaunch behavior (Frabi exits after a successful launch and Drabi starts it again with the same options after the game session ends and its lock is released).
- `docs/architecture.md`: note `session start --on-exit` in the invocation table and the relaunch behavior.
- `AGENTS.md`: update the invariant "Frabi stays open while starting a game" to the exit/relaunch behavior, keeping the fact that a failed launch stays open.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --locked play_args && cargo test --locked relaunch_args && cargo test --locked play_signals`
Expected: PASS.

- [ ] **Step 5: Run full checks and commit**

Run: `cargo fmt --all -- --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked && cargo build --locked`
Commit: `feat: exit while a game runs and relaunch afterwards`.
