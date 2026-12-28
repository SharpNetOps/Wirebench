# Security Policy

## Supported versions

| Version | Supported |
| --- | --- |
| 0.1.x | Yes |

## Reporting a vulnerability

Please **do not** open a public issue for security vulnerabilities.

Instead, report vulnerabilities privately through **GitHub Security Advisories** on this repository (`Security` → `Report a vulnerability`). Include:

- A clear description of the issue and potential impact
- Steps to reproduce or a minimal proof of concept
- Your operating system, Wirebench version, and board (if relevant)

Remove tokens, serial numbers, and private paths from any attached logs.

## Security scope

Areas of particular interest:

- **Linux port access elevation** (`src/access.rs`): `/usr/bin/pkexec` + `/usr/bin/setfacl` validation and TOCTOU behavior
- **Flashing safety** (`src/tools.rs`, `src/app.rs`): ELF validation and SHA-256 flash-review integrity checks
- **Terminal & log sanitization** (`src/job.rs`): stripping C0/C1 control and Unicode bidi characters from serial/build output
- **Windows process handling & portable packaging** (`src/job.rs`, `src/tools.rs`, `scripts/package_windows.py`)

Note that Wirebench intentionally invokes Cargo on the project directory you select. Only build Rust projects you trust, as Cargo can execute arbitrary `build.rs` scripts.
