# fixtures/ports/run-all.sh: recorded run (2026-12-16, Linux, offline)

Command: `CARGO_TARGET_DIR=~/Projects/target-hook-catalog bash fixtures/ports/run-all.sh /tmp/ports-out` (exit 0).
Steps per fixture: intake (data-only only) → starter/build → `horizon-mod check --json` (ok:true) → `port-report`.
No JAR, script or Gradle was executed; the data-only jar is a synthetic archive read statically.
Digests change when the host revision or toolchain changes; re-run to refresh.

| fixture | artifact | api level | SHA-256 |
|---|---|---|---|
| data-only | data_only.hmod | none (data only) | 06eadbe69bb89812c11cc4455c82c495808f500341c26cec0b1b08ee38156b09 |
| client | client.hmod | 58 | 390c9c25d4848c39d67f9d40f653e8a8fd8898fdbff0bcf773b3f291dd79ea00 |
| shared-a | shared_a.hmod | 53 | 88c156dd5b0cb32903c8fed2a2a3ab61f5f57e9b7fc0afd28ce9683d22645a14 |
| shared-b | shared_b.hmod | 53 | c9edd4ece0c4ffa456292f42179e6dd7aa51f68b9cbbc6d92ef30178fb837a71 |

Desktop Pulley and iPhone runs of these artifacts: pending (not performed).
The client fixture now requests its allowlisted HTTPS host; `fixture_client.rs::http_response_export_receives_async_fixture_result` covers asynchronous `http-events.response` delivery, and `http_response_export_is_optional_for_older_components` covers an older component without the listener. Both use the offline fetcher seam.
