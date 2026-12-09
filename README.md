# local-cursor-server

**English** | [简体中文](./README-CN.md)

Connect Cursor Agent and TAB to model APIs you configure yourself. local-cursor-server is a local model gateway and desktop app built with Rust, Tauri 2, React, and TypeScript, based on [cursor-byok](https://github.com/leookun/cursor-byok).

**Desktop version:** `3.32.25` · **Cursor Agent protocol evidence:** `3.29.9` · **Tab gzip framing:** Grok Build `3.32.25`

[Downloads](https://github.com/NINEMINEsigma/local-cursor-server/releases) · [Quick start](#quick-start) · [Build from source](#build-from-source) · [Protocol notes](./protocols/cursor/README.md)

## Features

- **Bring your own models.** Connect OpenAI Chat Completions, OpenAI Responses, and Anthropic-compatible APIs. Configure endpoints, API keys, headers, context windows, output limits, reasoning effort, and extra request parameters.
- **Use Cursor Agent.** Multi-turn conversations, tool calls, Skills, MCP, interactive requests, and persisted checkpoints are handled by the local service.
- **Choose how TAB runs.** Use Cursor's official service, a custom TAB server, or a configured model for built-in completion, replacement, and cursor prediction within the current file.
- **Manage models in one place.** Add, duplicate, reorder, group, test, import, and export models, including providers supplied by plugins.
- **See usage and live activity.** Inspect calls, token usage, cache hit rates, model and provider breakdowns, and an activity dashboard with fullscreen and animation controls.
- **Control local storage.** Choose a data directory, clean up call records, reclaim SQLite disk space, and customize the conversation compaction prompt.
- **Use desktop conveniences.** System tray, launch at login, silent startup, and an external API for other local applications.

The app is independent of Cursor. Configuration and credentials are stored locally; model requests are sent to the provider you select and billed by that provider. Desktop and Cursor client versions are tracked separately; the verified client above is not a guarantee for other versions.

## What this fork changes

Compared with the upstream code baseline at [`31e9f5c`](https://github.com/leookun/cursor-byok/tree/31e9f5c):

| Area | Changes in this fork |
| --- | --- |
| Branding | Uses `local-cursor-server` and application identifier `com.local-cursor-server`. |
| Advertising and promotion | Removes advertising, ad fetching and tracking, private promotions, and promotional UI entries. Preserves source attribution. |
| Updates | Removes the original in-app updater and update channel. Install this fork's packages or build from source. |
| TAB | Defaults to the official service; adds built-in TAB through a configured model alongside custom TAB servers. |
| Storage and compaction | Adds a configurable data root, database space statistics and reclamation, and `prompts/compaction.md`. |
| Activity and usage | Adds the activity dashboard, provider details in call records, and model/provider grouping. |
| Cursor protocol | Accepts protobuf `data_binary` and hex `data` for Agent input, tool results, and Blob acknowledgements. |
| Windows builds | Adds the root-level `build.ps1` entry point. |

This comparison describes the pinned baseline, not upstream's latest branch. See [fork maintenance](./FORK-MAINTENANCE.md) for synchronization history and maintenance rules.

## Quick start

1. Install a package for your platform from this fork's [Releases](https://github.com/NINEMINEsigma/local-cursor-server/releases), if available, or [build from source](#build-from-source). Upstream packages do not include this fork's changes.
2. Launch the desktop app and open **Model configuration → Cursor**. Follow the prompts to initialize and trust the local CA used by the local HTTPS proxy.
3. Add a model: choose its API protocol, enter the endpoint, model identifier, and API key, then run the model test.
4. Enable Cursor takeover on the same page. Fully quit and restart Cursor, then select the configured model in a new conversation. Restart after initial setup or a Cursor upgrade.
5. Open **System settings → TAB settings** to choose the official service, a custom server, or a configured model. Save the selection; reload the Cursor window if it has not picked up the change.
6. Use **Call details** to inspect requests and **Activity dashboard** to follow running calls. To let other local apps use your models, enable **External API** in settings and use the displayed base URL. A configured API key is required on every external request; leaving it empty disables key authentication.

Closing the main window leaves the app running in the tray. Use the tray's exit action to stop the service completely.

### TAB modes

| Mode | Behavior |
| --- | --- |
| Official service (default) | Sends TAB requests directly to Cursor's service. |
| Custom TAB server | Sends TAB requests to the server address you provide. |
| Configured model | Runs built-in TAB using that model's API and authentication settings. |

### Usage and activity

The home page groups usage by model, provider, or token type. The activity dashboard groups by model or provider and shows concurrent calls, requests in the last minute, activity over the last 30 minutes, and recent calls. Models with the same name retain their configuration and provider identity rather than being merged by name alone.

The dashboard refreshes two seconds after each completed poll while visible, and stops polling when hidden or in the background. Pausing animation keeps data updates running. The halo visual indicates activity intensity; its embedded labels and mini-charts are decorative. Read actual statistics from the surrounding panels.

## Configuration and data

### Data directory

The data root is resolved once at startup, in this order:

1. The `CURSOR_DATA_DIR` environment variable.
2. The `data_dir` value in `~/.local-cursor-server/storage.json`.
3. The default directory, `~/.cursor-byok-v3/`.

Here, `~` is your user home directory. Choose an absolute directory under **System settings → Storage management**, then fully exit and restart the app. When `CURSOR_DATA_DIR` is set, change that environment variable instead of the UI setting. The startup file stores only the directory location:

```json
{"data_dir":"E:\\LocalCursorServerData"}
```

The data root holds the SQLite database, logs, certificates, rules, plugins, and web/code search caches. Windows and Linux WebView data also use this root. Invalid paths, malformed settings, or insufficient permissions produce an error. The active directory stays fixed until the process exits.

| Environment variable | Purpose |
| --- | --- |
| `CURSOR_DATA_DIR` | Override the application data root. |
| `CURSOR_DATABASE_URL` | Override the SQLite database location for both desktop and standalone service. |
| `SEMBLE_CACHE_LOCATION` | Override the code search cache directory. |
| `CURSOR_LISTEN_ADDR` | Standalone service address; defaults to `127.0.0.1:3000`. |
| `CURSOR_CONSOLE_DIR` | Frontend static asset directory for the standalone service. |

Database and search cache overrides are independent of the data root. Desktop service and proxy ports use persisted settings; a port value of `0` requests a dynamically assigned port.

### Move existing data

1. Note the current directory and save the new directory in Storage management.
2. Exit the app through the tray and stop any standalone `cursor-server` process.
3. Copy the entire old directory to the new location, including any database `-wal` / `-shm` files, certificates, and plugins.
4. Restart and verify the active path, models, history, and Cursor connection before removing any old data yourself.

Changing the setting does not move or delete files. Switching without copying opens a fresh database. Copy only after all app/service processes have exited, and copy the whole directory rather than just the `.db` file. The directory contains API credentials and certificate private keys; use a dedicated location.

### Clean records and reclaim space

**Clean records** deletes selected statistics. **Reclaim database space** runs SQLite `VACUUM` and handles WAL checkpointing to return reusable space to the filesystem. Deleting records alone usually does not shrink the database file.

Reclamation preserves models, settings, and sessions still in use. Stop model requests and allow additional temporary disk space before running it. Database contention or failed reclamation is reported as an error; no fixed final size is guaranteed.

The model page can preview and import model configuration from `~/.cursor-local-assistant-v2/config.yaml`. This imports models only, not old call history, certificates, or proxy settings.

### Custom compaction prompt

Create a UTF-8 file at `prompts/compaction.md` inside the active data root. The default location is `~/.cursor-byok-v3/prompts/compaction.md`.

```text
Summarize the conversation. Preserve the user's goal, constraints, key decisions,
changed files, validation results, and unfinished work.
Do not call tools. Output only a concise summary for continuing the work.
```

Both manual and automatic compaction read this file; ordinary Agent conversations do not. Changes apply to the next compaction request without a restart. Requests already in progress keep their original prompt. A missing or whitespace-only file uses the built-in prompt; unreadable files or invalid UTF-8 return an error. Delete the file to restore the default.

## Build from source

Run commands from the repository root. You need Rust stable, Node.js 22.12+ and npm, plus the native build dependencies for Tauri 2 on your platform. Windows also needs Visual Studio C++ desktop build tools, the Windows SDK, WebView2, and CMake/Ninja for native dependencies.

### Windows

```powershell
# Release NSIS installer
.\build.ps1

# Debug executable without an installer
.\build.ps1 -Debug -NoBundle

# Frontend checks, standalone server build, or full checks
.\build.ps1 -Target Frontend
.\build.ps1 -Target Server
.\build.ps1 -Target Check
```

The script installs locked frontend dependencies with `npm ci` when needed and stops on command failure. If `CARGO_HOME` is set and `CARGO_TARGET_DIR` is not, it writes build output to `$CARGO_HOME/target/local-cursor-server`. Set `CARGO_TARGET_DIR` to choose another location.

### npm and Cargo

```bash
npm --prefix apps/desktop ci

# Desktop development; starts the local service with the app
npm --prefix apps/desktop run tauri:dev

# Desktop build without an installer
npm --prefix apps/desktop run tauri:build -- --no-bundle

# Standalone service build
cargo build --locked --release --package cursor-server --bin cursor-server
```

For a browser-based development UI with the local service, run `npm --prefix apps/desktop run dev:web`. To serve built frontend assets from the standalone service, build them with `npm --prefix apps/desktop run build`, set `CURSOR_CONSOLE_DIR` to the absolute path of `apps/desktop/dist`, then run `cargo run --locked --package cursor-server --bin cursor-server`.

### Checks

Set `CURSOR_DATA_DIR` to a dedicated test directory before running workspace tests.

```bash
node --test scripts/fork-policy.test.mjs
npm --prefix apps/desktop audit --audit-level=high
npm --prefix apps/desktop run check
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --all-targets
```

The [Makefile](./Makefile) also provides `check`, `dev-web`, `dev-server`, `dev-desktop`, `build-web`, `build-server`, and `build-desktop` targets. `make check` and `build.ps1 -Target Check` include the high-severity npm dependency audit.

The current Dockerfile does not copy the required `crates/semble-core/` and `support/benchmarks/semble/` workspace members. Docker builds are not a working setup path yet.

## Repository structure

```text
apps/desktop/                  # Desktop application
├── src/features/              # Models, calls, activity, plugins, and settings pages
├── src/shell/                 # Window layout and navigation
├── src/shared/                # Shared UI, API client, and application state
├── src/i18n/                  # Translation catalogs and localization runtime
└── src-tauri/                 # Native app lifecycle, system integration, and tray
server/                        # Local backend
├── src/local_app/             # Local proxy and Cursor setup
├── src/api/                   # HTTP entry points for Cursor and external clients
├── src/cursor/                # Cursor protocol, conversations, tools, and TAB
├── src/run/                   # Model, tool-round, and compaction execution loops
├── src/provider/              # Model API protocol adapters
├── src/control/               # Desktop management API
├── src/store/                 # SQLite persistence and storage management
├── src/config/                # Data directory resolution and storage settings
├── src/plugin/                # Plugin runtime
├── src/search/                # Web and code search integration
└── plugins/                   # Bundled plugin implementations
crates/semble-core/            # Local code indexing and retrieval
protocols/cursor/              # Protocol definitions and client version evidence
scripts/                       # Protocol inspection and fork policy checks
support/                       # Protocol utilities and retrieval benchmarks
build.ps1                      # Windows build and validation entry point
Makefile                       # Development and validation commands
FORK-MAINTENANCE.md             # Fork policy and upstream synchronization history
```

```text
Cursor Agent input / tool results / Blob acknowledgements
  -> local_app/ proxy -> api/cursor/ -> ordered input and conversation compilation
  -> run/ model and tool loop
       -> provider/ -> configured model API -> model output
       -> cursor/tools/ -> Cursor executes tools -> results return to the same run
       -> next model/tool round until completion or cancellation
  -> checkpoints and call records -> store/ SQLite + Blob synchronization
  -> RunSSE -> text, tool status, and completion messages in Cursor

Desktop pages -> control/ -> store/ SQLite -> settings, usage, and activity panels
TAB requests -> official service / custom server / built-in TAB -> edits and cursor prediction
External apps -> api/byok/ -> configured model API -> API responses
```

Extend model protocols in `server/src/provider/`, Cursor tools in `server/src/cursor/tools/`, and plugins in `server/plugins/`. See the [Cursor protocol notes](./protocols/cursor/README.md) for wire formats and session lifecycles, and the [Semble benchmarks](./support/benchmarks/semble/README.md) for retrieval comparisons.

## License and credits

The main project uses the [MIT License](./LICENSE), preserving upstream and third-party copyright notices.

**The activity dashboard's HALOFLUX renderer is covered by a separate non-commercial license, not MIT.** It is adapted from [HALOFLUX by Ryder191](https://github.com/Ryder191/haloflux). See its [license and Required Notice](./apps/desktop/src/features/activity/halo/haloflux/LICENSE.txt) and [integration notes](./apps/desktop/src/features/activity/halo/haloflux/README.md) for scope and attribution requirements.

Project foundation: [cursor-byok](https://github.com/leookun/cursor-byok). Semble code search provenance and model information: [UPSTREAM.md](./UPSTREAM.md).
