# Security

## Report a vulnerability

Report vulnerabilities **privately** with GitHub's **"Report a vulnerability"** button on the
**Security** tab (Security advisories). Please **do not** open a public issue for a vulnerability.

## What to look at

The full privilege model — which process runs as what, the Unix socket, and the root helper's
allow-list — is in **[docs/SECURITY_ARCHITECTURE.md](docs/SECURITY_ARCHITECTURE.md)**. In short:

- The **menu bar process runs unprivileged** as you. Monitoring, ping and icon hiding never need root.
- The tray and UI processes talk over a **Unix socket in your per-user temp folder (mode 0600)**;
  any process running as you can use it, but it cannot gain root through it.
- The optional **power helper** (root) is installed only after you enter your password for a feature
  that needs it: keeping the Mac awake with the lid closed, power bank mode, shutting down when the
  lid closes, or Low Power Mode. It runs only an allow-list of commands (no arbitrary shell). The optional hook script runs
  as **you**, never as root, with ownership and time checks.
- DNS changes and cache flushes go through **macOS's own administrator dialog**, with the service name
  and addresses validated first.
- **Icon hiding** uses a private macOS 27 API loaded through the Objective-C runtime, with every
  selector checked before use.
- Outbound traffic is limited to the probes and checks listed in the README's
  [Privacy section](README.md#privacy).

## Scope

Issues in Top Frame itself, its helper, its scripts and its release/update path are in scope. Problems
in third-party dependencies should also be reported to their maintainers.
