# Anton

Anton is an early-stage defensive security project with two components: a Rust antivirus research engine and a legacy anti-ransomware demonstration. The research engine performs bounded, read-only scans and reports evidence. It starts in report-only mode, has no automatic quarantine, and does not claim production malware coverage. The ransomware demo is an isolated simulator for exercising the older behavioral detection and recovery path.

The project also contains a native Slint desktop app and a legacy React dashboard. The dashboard still targets a retired demo API and is not the interface for the current research scanner.

## Features

### Backend (Rust)
- **Real-time File System Monitoring**: Low-level file system event watching
- **Behavioral Analysis**: Frequency, extension, behavior, and entropy analysis
- **AI Classification Engine**: Rule-based threat detection with confidence scoring
- **Cryptographic Protection**:
  - AES-256-GCM encryption
  - ChaCha20-Poly1305 encryption
  - RSA key generation
  - Legacy XOR parity helpers (not a complete RaptorQ implementation)
- **File Recovery**: Shadow copies and automatic restoration
- **REST API**: Per-user Unix socket for on-demand inspection

### Desktop GUI (Slint)
- Native desktop app (`anton` with no arguments, or `anton_desktop`) with the same
  Dashboard / Scan / Settings surface as the web frontend, plus one-click "Run
  Ransomware Demo" / "Revert Demo" buttons for live demonstrations.

### Frontend (React + Vite + Tailwind)
- **Dashboard**: Real-time system overview with status and recent detections
- **Scan Activity**: View scan history and results
- **History**: Backend activity logs
- **Settings**: Configure AI detection and monitoring
- **Vault**: Protected files management (coming soon)

## Antivirus research engine

The engine reads each file once, computes SHA-256 while streaming, and evaluates exact-hash and byte-pattern rules. It bounds file size, pattern overlap, archive entries, expanded archive data, nesting, histories, and monitor queues. ZIP and Mach-O structural inspection runs in a separate worker on macOS when the worker is signed with the required App Sandbox entitlement. The broker passes an already-open file descriptor to the worker, which returns rule IDs, inspected byte counts, verdict, and coverage status.

The per-user broker communicates over a private Unix domain socket. It resolves scan paths under the enrolled root, rejects paths that escape that root, and asks the worker to inspect the opened object. One-file, full-root, and configured quick scans are available. Monitoring is disabled by default. On macOS, `ANTON_MONITOR=1` opts into post-write monitoring of the enrolled root. Monitoring reports degraded health after event loss or watcher errors until reconciliation succeeds.

The bundled definition pack is diagnostic-only. A `no_match` result means that no signature in the active pack matched the inspected bytes. It does not mean the file is clean. Always inspect `complete` and `reason` because a partial scan cannot claim full coverage. The three published hashes in `engine/candidates/` are research candidates and are not part of the default pack. See [engine design, build commands, and release scope](BACKEND-QUALIFICATION.md), [candidate provenance](engine/candidates/README.md), and [definition signing and rotation](scripts/definition-updates.md).

## Legacy ransomware demonstration

The existing behavioral detectors, canaries, backup and recovery code, and sandboxed ransomware simulator support a local demonstration. `anton demo` confines its simulator to `TestRun`, stops the child process, and attempts verified restoration. This path is separate from the research scanner. It does not provide system-wide antivirus protection. See the [demo guide](DEMO.md).

## Project interfaces

- Rust CLI and per-user scanning broker
- Native Slint desktop app
- Legacy React dashboard, not connected to the research broker
- Rust research scanning library and isolated macOS worker

## Quick Start

### Prerequisites
- Rust toolchain pinned in rust-toolchain.toml
- Node.js 18+ and npm
- Cargo

### Backend Setup

Build the CLI, broker, and worker together. Run the broker as an ordinary user. Choose an existing directory to enroll for read-only scans.

```sh
cargo build --locked --no-default-features --bin anton --bin anton_api --bin anton_worker
ANTON_SCAN_ROOT="$PWD" target/debug/anton_api
```

From a second terminal, run `target/debug/anton scan README.md`. The argument is relative to the enrolled directory. Use `target/debug/anton scan --full` for a directory scan, or set `ANTON_QUICK_ROOT` to a root-relative subdirectory at service startup and run `target/debug/anton scan --quick`. The broker uses a private Unix socket in `~/.anton-runtime`. Set the same absolute `ANTON_RUNTIME_DIR` for both processes to choose another private directory. With no enrolled root, status reports `unconfigured`.

The bundled pack detects inert diagnostic fixtures. For a positive test, write `Anton harmless diagnostic fixture v1` followed by one newline to a file inside the enrolled root and scan it. A match reports its rule ID. A negative result means the diagnostic pack found no match. Monitoring defaults to disabled. On macOS, set `ANTON_MONITOR=1` at startup to watch the enrolled root in report-only mode. Quarantine is unavailable.

### Frontend Setup

1. Install dependencies:
```bash
cd web
npm ci
```

2. Start the development server:
```bash
npm run dev
```

The frontend will be available at `http://localhost:5173`

### CLI Commands

```bash
# Launch the desktop GUI (default, no arguments)
cargo run --bin anton

# Start monitoring (CLI, no GUI)
cargo run --bin anton -- run

# Run the sandboxed ransomware demo, then automatically detect + restore
cargo run --bin anton -- demo

# Run ransomware simulators (for testing)
cargo run --bin anton -- simulate old      # Old-style ransomware
cargo run --bin anton -- simulate modern  # Modern ransomware
cargo run --bin anton -- simulate wiper   # Wiper malware

# Reset test files
cargo run --bin anton -- reset

# Restore TestRun from backup / remove locked files
cargo run --bin anton -- revert
```

## Build & Run on macOS

Anton was originally developed on Windows. It now also builds and runs natively on
macOS (verified on Apple Silicon).

### Prerequisites

- Rust (via [rustup](https://rustup.rs))
- Node.js 18+ and npm
- Xcode Command Line Tools (`xcode-select --install`) — needed to link the desktop
  GUI's Cocoa/AppKit backend
- Optional: [Podman](https://podman.io) or [OrbStack](https://orbstack.dev) if you want
  to build/run the backend and web frontend in containers (see below)

### Native build

```bash
cargo build --release
```

This produces the binaries in `target/release/`:

| Binary | What it is |
|---|---|
| `anton` | CLI + desktop GUI (GUI when run with no arguments; see CLI Commands above) |
| `anton_desktop` | Desktop GUI only, same UI as `anton`'s GUI mode |
| `anton_api` | Per-user research broker |
| `anton_worker` | Read-only inspection helper installed beside the broker |
| `demo_ransomware` | The sandboxed ransomware simulator, normally launched automatically by `anton demo` |

Run any of them directly, e.g. `./target/release/anton_api`, `./target/release/anton demo`.

### Web frontend

The legacy web dashboard expects the retired TCP demo API. Use the native CLI with the research backend.

### Containers (Podman / OrbStack)

The Rust container builds with `--no-default-features`: CLI/API binaries exclude Slint,
GUI compilation, and GUI system libraries. Desktop applications must be built for the
host desktop platform. The web container uses `npm ci`; its API URL is configurable
with `--build-arg VITE_API_BASE_URL=http://your-api:8080`.

```bash
# Backend (anton, anton_api, demo_ransomware)
docker build -t anton-rust -f containers/Containerfile.rust .
docker run --rm anton-rust api                      # private container-local socket
docker run --rm anton-rust cli reset                 # any `anton <subcommand>`
docker run --rm anton-rust demo /path/in/container    # demo_ransomware

# Web frontend (served via nginx)
docker build -t anton-web -f containers/Containerfile.web .
docker run --rm -p 4173:80 anton-web
```

(Substitute `podman` for `docker` if you have a Podman machine provisioned —
`podman machine init && podman machine start` — otherwise any OCI-compatible engine,
including OrbStack's `docker` CLI, works with the commands above unchanged.)

### macOS App Bundle & DMG

```bash
./build_and_install.sh        # builds Anton.app and adds a Desktop alias
# or, individually:
bash macos/build_app_bundle.sh   # just the .app
bash macos/build_dmg.sh          # .app + a distributable Anton-<version>.dmg
```

The app is ad-hoc code-signed (no Apple Developer ID), so on first launch macOS
Gatekeeper will block it — right-click `Anton.app` and choose **Open**, or run
`xattr -d com.apple.quarantine Anton.app`.

## Architecture

### Backend Modules
- `config.rs`: Configuration management
- `models.rs`: Data models (events, threats, detections)
- `detectors.rs`: Detection analyzers (frequency, extension, behavior, entropy)
- `behavior_engine.rs`: Owlyshield-style process-family behavioral analysis
- `canary.rs`: Honeytoken/canary bait files
- `ai.rs`: AI classification engine
- `watcher.rs`: File system watcher
- `crypto.rs`: Cryptographic utilities
- `recovery.rs`: File recovery and backup
- `simulators.rs` / `simulation.rs`: Test ransomware simulators and the internal sandboxed self-test
- `demo_log.rs`: Plain-text demo transcript logger
- `app_settings.rs`: Shared runtime toggles (UI ⟷ watcher)
- `demo.rs`: Shared cancellable demo controller, child ownership, and restore flow
- `scanner.rs`: Streaming directory scans and bounded progress publication
- `desktop.rs`: Slint desktop GUI (`anton`'s GUI mode and `anton_desktop`)
- `api_server.rs`: HTTP API server
- `demo_ransomware.rs`: The sandboxed ransomware simulator binary itself

### Frontend Structure
- `src/App.jsx`: Main application component
- `src/services/api.js`: API client
- Components: Dashboard, Settings, History, Scan Activity, Vault (stub)

## API Endpoints

| Operation | Result |
|---|---|
| `GET /api/detections` | Recent matches with root-relative paths, held in per-user memory only |
| `GET /api/status` | Enrollment and monitoring status |
| `POST /api/scan/file` | Inspect one regular file given a JSON object with a root-relative `path` |
| `GET /api/scans` | Per-user, path-free scan history |
| `DELETE /api/scans` | Clear retained history |
| `POST /api/scan/full` | Start a background scan of the enrolled root and return its job ID |
| `POST /api/scan/quick` | Scan the configured root-relative `ANTON_QUICK_ROOT` subdirectory. Returns HTTP 503 if unconfigured |
| `GET /api/scan/jobs/{id}`, `DELETE /api/scan/jobs/{id}` | Inspect progress or cancel the latest tree job. Per-file history survives a service restart |

## Settings and resource limits

- Monitoring off pauses analysis, canary protection, and automatic recovery. AI off
  skips heuristic analysis while keeping canary protection active. The desktop
  diagnostic pauses its main subscription and owns a watcher confined to the test
  sandbox; it subscribes after setup to avoid detecting its own initialization.
  Settings changes
  invalidate stale detector state and queued events from previous settings. Queued
  events retain their arrival timestamps so slow I/O does not distort rate windows.
- The watcher owns one worker and a 2,048-event queue. Native watcher errors or queue
  overflow mark monitoring as degraded; status includes `monitoring_health` and
  `dropped_events`. Degraded status stays set until the watcher is restarted.
- Each detector window retains at most 4,096 samples. Process-family state is bounded
  and unknown PID `0` avoids process-table collection. File inspection reads 4 KiB.
- The research broker keeps at most 1,000 scan summaries for seven days. It stores neither submitted paths nor file digests. Desktop scan progress publishes at most every 100 ms plus completion.
- Desktop scans traverse directories without following symbolic links. They report skipped entries and the first error. Desktop entropy checks may flag legitimate compressed files.
- Web requests time out after 10 seconds. Polling waits for completion, cancels on
  navigation, and pauses while the page is hidden. Scan history renders 50 rows at a time.
- Demo transcripts rotate to `demo_log.txt.1` at 5 MiB, retaining two files. Processes
  reopen on append; simultaneous parent/child writes may briefly exceed the rotation
  threshold by an in-flight write. Phase and remediation messages remain enabled.
- Backups are streamed and verified before removal. A pending `TestRun_backup`
  prevents another demo from replacing it. Shadow copies have integrity sidecars;
  legacy copies without sidecars are retained but cannot be automatically verified.
  Automatic encrypted-file cleanup restores only verified originals with unambiguous
  appended suffixes such as `report.txt.locked`; ambiguous replacement suffixes remain.

The `.app` contains `anton` and `demo_ransomware`; the duplicate desktop-only GUI binary
is no longer bundled. `anton_desktop` remains available as a separate build target.
Runtime directories and protected-folder settings keep their existing locations.

## Testing and measured performance

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --no-default-features --all-targets -- -D warnings
cargo test --locked --all-targets
cargo test --locked --no-default-features --all-targets
cargo test --locked --release --no-default-features --test regressions scan_ten_thousand_files -- --ignored --nocapture
cargo run --locked --release --no-default-features --example resource_probe
cd web
npm test
npm run build
```

macOS watcher and demo integration tests require native FSEvents access. A sandbox
that suppresses FSEvents can cause their detection deadlines to expire.

For optional browser checks, install Playwright in your development environment,
start Vite on port 18765, and run `npm run test:ui`. `ANTON_WEB_URL` changes the test
URL; `PLAYWRIGHT_PATH` can point to an existing Playwright installation, and
`ANTON_BROWSER_EXECUTABLE` can select an installed Chromium browser. Browser checks
cover mobile layout, severity styling, scan fields, failed settings, keyboard use,
and offline feedback. The native desktop still needs a visual review on each target OS.

Measured on this Apple Silicon development machine, release builds, three runs of
20,000 synthetic create events with the same timestamp and 100 directory names:

| Detector workload | Before (`e39358a`) | After |
|---|---:|---:|
| Median total time | 621 ms | 306 ms |
| Median peak process RSS | 12.31 MiB | 6.36 MiB |

The comparison compiled the original detector modules and current modules with the
same locked dependencies and workload in `examples/resource_probe.rs`. This is a
synthetic detector benchmark, not a measurement of whole-application RAM or end-to-end
filesystem latency. The bounded windows intentionally retain only the latest samples
under sustained bursts. A separate 10,000-file release scan completed in 184 ms with
2 progress publications on a warm local filesystem; results vary with storage and load.

Build artifacts can be regenerated with `cargo build --locked --release`. `cargo clean`
reclaims local Rust build caches; it does not remove runtime files or download caches.
Development debug information is reduced to level 1 and release debug information
is stripped. No dependency major-version upgrades are included in this cleanup.
After verification and a clean release rebuild, local Rust artifacts occupy about
2.0 GiB, compared with the original 7.5 GiB. Runtime files and backups were retained.

## Known limitations

- Vault remains an explicit placeholder with no backend routes.
- The research service supports on-demand diagnostic file and directory scans. Release signing, production threat definitions, and real-world detection qualification are pending.
- The legacy desktop’s saved folders are preferences only, and its demo watcher uses TestRun. No network
  event source feeds the DNS analyzer; its desktop control is disabled.
- `Config::for_test_run()` retains `CARGO_MANIFEST_DIR`-relative TestRun/ShadowCopies.
  Installed applications therefore still depend on their build-time checkout path.
- The app bundle is ad-hoc signed, not notarized. Platform permissions and Gatekeeper
  may require a manual first launch.
- Compatible dependency updates fixed the PostCSS selector-parser and source-map-js
  advisories. The 2026-11-20 npm audit still reports two build-tool vulnerabilities
  (one moderate, one high) through Vite/esbuild. Their suggested fix requires a major
  Vite upgrade; that migration is outside this cleanup.
- The legacy `RaptorQEncoder` API is a simple XOR parity demonstration. It does not
  implement general RaptorQ erasure recovery. Overwriting a file before deletion also
  cannot guarantee physical erasure on SSD or copy-on-write filesystems.

## License

All rights reserved

## Research backend verification

The native service accepts scans over a private per-user Unix socket. The worker receives a read-only descriptor and returns rule IDs and inspection completeness. On macOS, ZIP and Mach-O structural inspection requires the App Sandbox entitlement. Size-capped or unreadable input yields incomplete coverage. There is no containment endpoint. Opt-in monitoring scans changes after writes and reconciles the root after event loss. Status exposes degraded coverage until reconciliation succeeds.

Run the headless suite with `cargo test --locked --workspace --no-default-features --features sandboxed-archives`. On native macOS, build the worker with that feature and run `scripts/test-worker-entitlements.sh` for the file and network denial probes. The development sandbox can suppress native filesystem notifications. Run `scripts/watcher-gate.sh` on the native host and retain its evidence directory. The `watcher-gate` CI status is available for repository branch protection.

The broker keeps path-free history in a private SQLite database, retains at most 1,000 scans for seven days, and supports immediate deletion. See the [signed-definition workflow](scripts/definition-updates.md) and [security reporting instructions](SECURITY.md).

### Interpreting preview scan results

With the bundled diagnostic pack, `no_match` means no known test signature matched the inspected bytes. Malware outside that pack can produce the same result. Check `complete` and `reason` for coverage limits even when a signature matches. A ZIP header disagreement produces incomplete coverage and records `zip_header_mismatch` as context. The three published malware hashes in the [research candidate](engine/candidates/README.md) require separate activation. [Local qualification results](BACKEND-QUALIFICATION.md) describe the measured costs and remaining checks.
