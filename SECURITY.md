# Security Policy

## Security & Privacy Guarantees

`harness-doctor` is engineered to run safely on untrusted or sensitive repositories:

- **Strictly read-only**: Never writes files, creates caches, or mutates the target directory.
- **Zero execution**: Never spawns subprocesses (no `git`, shells, package managers, or Claude hook scripts).
- **Zero network**: Never makes outbound HTTP/DNS requests, LLM API calls, or telemetry beacons.
- **No secret file reads**: Files matching `.env`, `.env.*`, `*.pem`, `*.key`, and `*.local.*` are never opened even when referenced.
- **Symlink & traversal bounds**: Only the root argument is canonicalized; symlinks below the root are never followed. Bounded by 1 MiB/file, 32 MiB total, 2,000 candidates, and depth 12.
- **Zero content leakage**: Output contains only repo-relative paths, line numbers, and structured field names — never file contents, commands, credentials, absolute paths, or raw parser errors. Control and bidirectional text override (bidi) characters in paths are escaped.

Any violation of these guarantees is treated as a security bug.

## Supported Versions

| Version | Supported |
|---|---|
| `0.1.x` | Yes |

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities (such as path traversal, symlink escape, secret/content leakage, or denial-of-service on crafted inputs).

Instead, report vulnerabilities privately via **GitHub Security Advisories** ("Report a vulnerability" under the repository's **Security** tab):

https://github.com/karamage/harness-doctor/security/advisories/new

Please include:
- A minimal reproduction fixture or input description
- The `harness --version` and OS/architecture used
- Which guarantee was violated (e.g., symlink traversal, content leakage, panic/OOM)

We aim to acknowledge reports promptly and coordinate a fix before public disclosure.
