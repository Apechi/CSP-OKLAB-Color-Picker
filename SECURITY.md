# Security Policy

## Supported versions

| Version | Supported |
|---|---|
| 0.1.x | Yes |
| < 0.1.0 | No |

## Reporting a vulnerability

Please report security issues privately through GitHub's
[private vulnerability reporting](https://github.com/Apechi/CSP-OKLAB-Color-Picker/security/advisories/new)
instead of opening a public issue.

Include a description of the problem, the affected version, reproduction steps,
and any relevant environment details. This is a volunteer-maintained project,
so reports are handled on a best-effort basis. Please allow time for a fix
before publicly disclosing the issue.

## Scope and data handling

OKLab Picker is a local desktop application with no telemetry, accounts, or
auto-update service. The following behavior is relevant when assessing a
report:

- **Screen capture during CSP pairing:** while **Connect to CSP** is scanning,
  the app captures each monitor locally to look for the Companion Mode QR code.
  Captured pixels are decoded in memory and are not stored or transmitted.
- **Pairing session:** a successful pairing saves the CSP host, port, password,
  and protocol generation to `%APPDATA%\OKLab Picker\csp-session.json`. The file
  is not encrypted. Delete the file if you want to remove the saved pairing.
- **Network connections:** the app only opens a TCP connection to the address
  advertised by the CSP Companion Mode QR code (localhost first, then the
  advertised LAN address).
- **Clipboard:** copying writes the current hex value to the Windows clipboard.

The signed/unsigned status of release binaries is not a security vulnerability;
see the README for details about SmartScreen prompts.

Issues in Clip Studio Paint itself, or in the Companion Mode protocol's design,
are outside the scope of this project and should be reported to Celsys.
