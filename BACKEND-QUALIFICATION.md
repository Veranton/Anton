# Anton local backend qualification

Measurements were taken on the development Apple Silicon Mac using inert diagnostic rules. The backend operates in report-only mode. The release worker used for sandbox verification was ad-hoc signed with App Sandbox entitlements.

| Check | Observed result |
|---|---|
| Baseline native headless suite with archive support | 28 passed, zero failures. The ignored 10,000-file traversal workload was exercised separately. |
| Three original watcher regression scenarios | Two self-run native qualification runs completed 100 consecutive rounds each, including one after runtime dependency updates. A 100-round run with zero failures gives an upper one-sided 95% bound of 2.95% only if rounds are independent and representative. |
| Filesystem path to persisted detection | 3,000 distinct inert files written to an enrolled root at five per second over ten minutes. All 3,000 detected, p95 11.2 ms, zero reported drops. |
| Real service throughput | 10,000 distinct 4 KiB files, one request and persisted result per file. First pass 1.88 s, warm 1.56 s, sampled combined peak RSS 15.6 MiB. File creation warmed the OS cache. Physical cold-disk throughput remains unverified. |
| Idle broker and resident worker | 602 s, 14.4 MiB peak combined RSS, 0.00% CPU at the measurement resolution. Monitoring was disabled for this measurement. |
| Existing tiny-file traversal benchmark | Seven interleaved release-build runs. Baseline median 277 ms, candidate median 280 ms, ratio 1.011 against the 1.20 ceiling. This workload exercises the legacy traversal path. |
| Benign corpus | 640 signature-verified macOS executables in /usr/bin, zero matches, 637 completed and three incomplete. One additional candidate could not be read for verification. Corpus manifest digest dce6775d45c7f57d80f706e3f214185b7038ec647256531a26a1ede2ff640445. |
| Worker security | Ad-hoc-signed worker denied unrelated file reads, writes, and outbound connections. The same helper inspected ZIP and Mach-O input and received multiple files over the inherited broker socket. |
| Definition lifecycle | Verified signatures, expiry, rotation, revocation, and rollback rejection. A separately built worker pinned to an ephemeral test root accepted a signed pack and rejected tampering. |
| Defensive checks | Five native instrumented fuzz targets completed their short qualification runs. Workspace Clippy with warnings denied, cargo-audit and configured cargo-deny checks passed. |

The bundled pack covers inert diagnostics including the canonical EICAR hash. These results establish operation, throughput, and selected security boundaries on this host. Production malware recall requires separately sourced and independently labeled evaluation data. The native Linux and Windows service and sandbox qualification, independent review, release signing, notarization, and a clean-machine install and upgrade remain outstanding. The available release packaging script produces an SBOM and embeds build provenance; its Developer ID and notarization paths require release credentials.

Reproduction commands and service configuration are in the [README](README.md). The [benchmark and qualification scripts](scripts/) contain the workload definitions. The [definition publishing guide](scripts/definition-updates.md) describes the trust model and update format.

## Engine follow-up on the development Mac

The service measurements above freeze the diagnostic-pack baseline. On the same host and workload, a 1.20× ceiling gives 2.256 s first pass, 1.872 s warm and 18.72 MiB sampled peak combined RSS. Rerun the service, idle and monitoring workloads with the signed candidate before activating it. The 640-file run demonstrates coverage reporting. Three binaries exceeded the 8 MiB structural inspection limit: parl and parl5.34 (19,678,352 bytes each), and vim (8,469,280 bytes). The worker now identifies that limit as `macho_size_limit`. This corpus and the tiny pack cannot establish an operational false-positive rate.

The [candidate pack](engine/candidates/README.md) adds three published exact SHA-256 indicators. Seven alternating-order release-build pairs each inspected 10,000 distinct 4 KiB buffers on this Mac. Median engine time was 285.05 ms with the diagnostic pack and 283.88 ms with both packs (0.996×). Peak process RSS across runs was 2.375 MiB for each configuration. Pack compilation precedes timing. RSS includes compilation. This workload isolates in-memory matching and excludes the broker, filesystem, archives and history.

Reproduce the engine workload with `cargo build --locked --release -p anton-engine --example pack_benchmark`. Run `target/release/examples/pack_benchmark engine/diagnostics.json` and append `engine/candidates/mar-10443863.json` for the combined pack. The executable prints elapsed nanoseconds.

A deterministic full-channel test exercises the native monitor callback's enqueue function and checks that loss increments the counter and leaves monitoring degraded. Kernel-level FSEvents overflow remains unverified. The benign ZIP timestamp disagreement fixture exercises incomplete coverage and contextual mismatch evidence in the scanner and archive fuzz target. A fresh Guardian scan with confirmed coverage of both lockfiles is pending. Cargo audit and deny results are separate checks.

The updated headless suite passed 31 tests, including the real CLI-to-worker scan, ZIP mismatch and forced queue overflow. One resource workload was ignored in that invocation. The native system-file rerun confirmed all three incomplete reasons through the broker. All measurements here are self-run. The project owner is the sole reviewer. Developer ID signing, notarization and independent reproduction are pending.
