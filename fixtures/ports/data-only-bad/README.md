# Malformed content: expected rejection

`data/data_only_bad/horizon/item/broken.json` deliberately ends after the
`template` key's colon. `../data-only/make_archives.py` puts it and this manifest
into `target/data_only_bad.hmod` directly, bypassing build-time validation so
the actual artifact checker can reject it. Do not repair this JSON.

Reproduction commands and the Rust assertions live in
[`../data-only/README.md`](../data-only/README.md).
`expected-error.txt` records the complete expected JSON error field.
The checker exits 1, with stdout:

```json
{"error":"data/data_only_bad/horizon/item/broken.json: EOF while parsing a value at line 2 column 0","ok":false}
```

And stderr:

```text
error: data/data_only_bad/horizon/item/broken.json: EOF while parsing a value at line 2 column 0
```
