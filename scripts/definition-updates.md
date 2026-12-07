# Publishing Anton definition updates

The unprovisioned build uses inert diagnostic rules. A publisher provisions a release build by setting `ANTON_DEFINITION_ROOT_PEM` to the **public** RSA root key in SubjectPublicKeyInfo PEM format at build time. The broker and worker must come from the same build. A pinned build requires a current signed rule pack for every inspection.

Keep the root private key offline. Generate a separate RSA release-signing key with at least 3072 bits. The offline root signs a UTF-8 policy payload with this shape.

```json
{"schema":1,"epoch":1,"expires":1900000000,"min_release":1,"release_keys":["<release public key in PEM format>"]}
```

The release signer signs a separate payload. Its `rules` string contains the complete JSON rule source. See [the diagnostic pack](../engine/diagnostics.json) for hash and byte-pattern examples. Pattern rules accept an absolute byte `offset` and an optional `file_type` of `zip`, `mach_o`, `elf`, or `mz`. A match on an MZ prefix alone does not establish a PE file.

```json
{"schema":1,"epoch":1,"sequence":1,"expires":1890000000,"rules":"<JSON rule source>"}
```

Use `python3 scripts/sign-definition.py KEY.pem PAYLOAD.json` on the appropriate signing machine. The command emits an envelope containing the exact payload and its RSA-PSS/SHA-256 signature. Combine the two envelopes in one update object with keys `policy` and `release`. Expires values are Unix timestamps in UTC seconds. Before signing a production rule, retain its source rights, reviewer, positive fixture, and benign near-miss evidence in the research record.

On the endpoint, an administrator runs the installed `anton_defs UPDATE.json`. It verifies both signatures, compiles the rule source, and replaces the active state in one serialized transaction. The broker picks up the new state on the next scan. Old open descriptors remain pinned to the version for their in-flight request. Scanner history includes the rule-source version; use a unique version for each published pack.

For planned rotation, publish a higher policy epoch listing both release public keys, then a higher epoch listing only the replacement. Sign a fresh release for each new epoch and increase the sequence. For compromise, publish a higher policy epoch excluding the compromised key with `release` set to `null`. Scans then return `definitions_unavailable`. Install a trusted pack signed for that epoch using a sequence higher than the last active release. Reissue a known-good rule source at a higher sequence when recovering from a bad update. Root compromise requires a separately authenticated application update pinned to a new root; its activation state is in a different root-specific directory.

The diagnostic hash pack recognizes the exact canonical 68-byte EICAR test file. Its SHA-256 is documented by [Broadcom](https://knowledge.broadcom.com/external/article/285988/create-a-malicious-test-file-eicar.html). [EICAR describes the fixture and its purpose](https://www.eicar.org/download-anti-malware-testfile/). The bundled rule does not cover the optional whitespace extensions.
