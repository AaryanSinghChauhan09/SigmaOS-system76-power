# SigmaOS-system76-power

Hybrid GPU and power-profile manager — battery/balanced/performance profiles, integrated/hybrid/NVIDIA GPU mode planning (system76-power-inspired)

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `power-profiles`, `gpu-mode-switching`, `platform-profile`
- **Depends on:** `SigmaOS-kernel`
- **Test evidence:** `21 AAA tests (detect/set/dry-run/gpu-mode/auto/json fixture-sysfs); fmt/clippy clean; CLI smoke-tested on fixture sysroot`
- **Next milestone:** acpi_call/platform_profile fallback for non-ACPI platforms, PRIME render-offload env management, systemd daemon unit + udev rules

## Modules

- `power`

## Overview

Hybrid GPU and power-profile manager for SigmaOS — platform-profile
(`battery`/`balanced`/`performance`) and GPU-mode
(`integrated`/`hybrid`/`nvidia`) control over sysfs.

## What it does

`sigmaos-power` reads the platform's sysfs power surface, detects
available profiles and GPU topology, applies profiles by writing the
exact `platform_profile_choices` token, and switches GPU modes via
dGPU runtime-PM `power/control`. An `auto` policy follows AC state
(AC → balanced, battery → battery) and a `daemon` mode polls for
changes.

```sh
sigmaos-power get                 # profiles, current, AC state, GPU
sigmaos-power get --json          # machine-readable status
sigmaos-power set performance     # apply profile
sigmaos-power set battery --dry-run
sigmaos-power gpu hybrid          # runtime-PM the dGPU
sigmaos-power auto                # apply AC-state policy once
sigmaos-power daemon              # poll and auto-apply
sigmaos-power --sysroot DIR get   # fixture sysfs (tests/containers)
```

## Design notes

- **Choice-token fidelity:** profile writes use the verbatim token
  from `platform_profile_choices` (e.g. `low-power`), never a
  canonicalized name the kernel wouldn't recognise.
- **Honest capability detection:** unsupported platforms report
  `(unsupported)`; unoffered profiles and impossible GPU modes are
  rejected with structured errors, not silently ignored.
- **Testable:** all sysfs access goes through `SysFs` rooted at a
  base path — the full surface is exercised offline against fixture
  trees; no test touches the host.

## Safety

`--dry-run` is supported on every mutating command. sysfs writes are
the only side effects; nothing else on the system is modified.

## Development

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
cargo test
```

## See Also

- `AGENTS.md` — agent rules and verification gates
- `COMPONENT.toml` — fleet contract
- `STATUS.md` / `AI-AGENT-STATUS.md` — generated status snapshots

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-system76-power)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
