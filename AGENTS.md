# Working on Frabi

## Mandatory contribution workflow

Follow [CONTRIBUTING.md](CONTRIBUTING.md) before making changes. Reuse or create an issue, work on a dedicated branch, validate changes, and open or update a linked PR targeting the default branch. Never commit or push directly to the default branch, merge a PR, or bypass the workflow. Use English for repository-facing contributions. Report blockers and actual validation results. Leave merging to the maintainer.


Read [README.md](README.md), the [user guide](docs/user-guide.md), and the
[architecture guide](docs/architecture.md) before changing launch, session,
or navigation behavior.

## Code map

| Path | Responsibility |
| --- | --- |
| `src/main.rs` | CLI arguments, Bevy setup, input, library state, jobs and session refresh |
| `src/drabi.rs` | Drabi CLI commands and JSON response types |
| `src/system.rs` | Optional system actions through logind |
| `src/ui/screens.rs` | Library, recently played and game details views |
| `src/ui/modal.rs` | Modal state, menus, confirmations, background jobs and result output |
| `src/ui/forms.rs` | Add game and install game forms and validation |
| `src/ui/picker.rs` | In-app file and directory picker |
| `src/ui/textures.rs` | Local image decoding, texture lifetime and artwork transitions |
| `src/ui/system_menu.rs` | Power menu and confirmation flow |

## Invariants

- Read the game catalog and session status through Drabi's CLI. Drabi owns
  game registration, artwork management, Proton, UMU and playtime.
- Frabi exits after a successful game launch and Drabi starts it again after
  the game session ends; a failed launch stays open.
- Keep subprocess waits and image decoding off Bevy's update thread.
- Preserve cover entities when keyboard or controller focus changes within
  a library page, and the selected game ID when reloading the library.
- Confirm destructive game actions and restart or shutdown. File pickers stay
  in-app and text fields need a keyboard; controller navigation covers every
  action.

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

## graphify

This project has a knowledge graph at graphify-out/ with god nodes, community structure, and cross-file relationships.

When the user types `/graphify`, use the installed graphify skill or instructions before doing anything else.

Rules:
- When graphify-out/graph.json exists, use the graph before your first grep, search or source-file read for a codebase question, and put this rule in every subagent prompt that explores code. For a precise structural lookup, run a terse `file:line` command — `graphify def NAME`, `graphify callers NAME` / `graphify callees NAME` (add `--depth 3` for callers of callers), `graphify chain FROM TO`, `graphify importers FILE`, `graphify tests NAME`, or `graphify outline FILE`; `callers` already cross-checks with rg, so do not grep again to confirm. Use `graphify query "<question>"` for a broad question about how a feature spans files. Read raw files only for the lines these commands point to. Use `graphify path "<A>" "<B>"` for relationships and `graphify explain "<concept>"` for focused concepts. When the answer is under a Markdown heading, `graphify section "<heading>"` prints that section's text, so the .md need not be opened. These return a scoped subgraph, usually much smaller than GRAPH_REPORT.md or raw grep output.
- Dirty graphify-out/ files are expected after hooks or incremental updates; dirty graph files are not a reason to skip graphify. Only skip graphify if the task is about stale or incorrect graph output, or the user explicitly says not to use it.
- If graphify-out/wiki/index.md exists, use it for broad navigation instead of raw source browsing.
- Read graphify-out/GRAPH_REPORT.md only for broad architecture review or when query/path/explain do not surface enough context.
- After modifying code, run `graphify update .` to keep the graph current (AST-only, no API cost).
- A committed graphify-out/graph.json is rewritten whole on every build, so a large diff to it in a pull request is expected. Do not flag it as churn or suggest skipping the graph rebuild or its hooks.

# graphify
- **graphify** (`.claude/skills/graphify/SKILL.md`) - any input to knowledge graph. Trigger: `/graphify`
When the user types `/graphify`, use the installed graphify skill or instructions before doing anything else.
