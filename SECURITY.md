# Security Policy

## Supported versions

Only the latest release receives security fixes.

## Reporting a vulnerability

Report privately through GitHub's private vulnerability reporting for this
repository (Security tab, "Report a vulnerability"). Do not open a public
issue for a suspected vulnerability.

## Scope

In scope:

- Store integrity and verification bugs: corrupted, truncated or tampered data
  accepted as valid.
- Path traversal in tree extract and release.
- Symlink handling that lets an operation read or write outside its target.
- Decompression bombs: inputs that cause unbounded memory or disk use.

## What to include

For a lossless or fail-closed bug, include:

- the exact command or API call, and the version or commit;
- a minimal synthetic input (do not send proprietary weights) or a script that
  generates it;
- the expected result (bit-exact round trip, or a verification error) and the
  actual result, including whether the original bytes differed from the
  restored bytes and whether an error was reported.
