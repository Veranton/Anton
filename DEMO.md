# Anton ransomware demonstration

This guide covers the legacy anti-ransomware demo. It is independent of the read-only antivirus research scanner described in the [README](README.md#antivirus-research-engine). The demo exercises behavioral signals and recovery in a confined `TestRun` directory. It is not evidence of system-wide malware detection.

## Run the demonstration

Build the CLI and simulator, then start the demo:

```sh
cargo build --release --bin anton --bin demo_ransomware
target/release/anton demo
```

The demo backs up `TestRun`, starts its watcher, launches the simulator constrained to that directory, waits for detection or timeout, stops the child, and attempts verified restoration. Review the command output for detection and restore status. A failed restore retains its backup for recovery.

To restore manually:

```sh
target/release/anton revert
```

The simulator renames test files and writes a marker. It does not encrypt real file contents. Keep the simulator confined to the demo directory.

## Research scanner

The antivirus research service has a separate setup and data path. Follow the [README Quick Start](README.md#quick-start). Its bundled rules detect diagnostic fixtures only. No match is not a clean bill of health, and incomplete scans must be treated as limited coverage.
