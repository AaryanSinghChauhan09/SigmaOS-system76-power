---
name: sigmaos-system76-power-maintenance
description: Maintenance rules, current status, competitor gap analysis, and verification gates for SigmaOS-system76-power.
---

# SigmaOS-system76-power — Component Maintenance Skill

Use this skill whenever modifying `SigmaOS-system76-power` code, tests, manifests, or documentation.

## 1. Component Identity

| Field | Value |
|-------|-------|
| **Name** | `SigmaOS-system76-power` |
| **Kebab** | `system76-power` |
| **Description** | Hybrid GPU and power-profile manager — battery/balanced/performance profiles, integrated/hybrid/NVIDIA GPU mode |
| **Version** | 0.1.0 |
| **Kind** | component |
| **Category** | System |
| **Language** | rust |
| **License** | GPL-3.0-or-later |
| **Tier** | Tier 2 |
| **Provides** | power-profiles, gpu-mode-switching, platform-profile |
| **Depends on** | SigmaOS-kernel |

## 2. Current Status

- **Working State:** Implemented — `src/power.rs` sysfs model
  (`SysFs` root abstraction, `detect`, `set_profile`, `set_gpu_mode`,
  `auto_profile`, `status_json`) + `src/main.rs` CLI (`get`, `set`,
  `gpu`, `auto`, `daemon`).
- **Maturity:** Beta
- **Test Evidence:** 11 AAA tests in `power.rs` + 10 scaffold tests;
  fmt/clippy clean; CLI smoke-tested against a fixture sysroot.
- **Next Milestone:** `acpi_call`/`platform_profile` fallback for
  non-ACPI platforms, PRIME render-offload env management, systemd
  daemon unit + udev rules.
- **CI Workflows:** see `.github/workflows/component-ci.yml`
- **Git State:** `main`, committed locally (GitHub publication pending
  repo-create rate limit).

## 3. Rules & Guidelines

### 3.1 Non-Negotiable Directives (all SigmaOS repos)

- **SigmaOS Identity Only:** No upstream distro names, trademarks, or project references in shipped code, CLI output, comments, or UI strings. Internal skills and gap matrices may name competitors for benchmarking only.
- **No Demo, No Stub:** Every scaffold, `todo!()`, `unimplemented!()`, or dummy output must be real, tested, production-ready code before the work is considered done.
- **No Unsafe Code:** Rust crates enforce `#![forbid(unsafe_code)]` at the crate root.
- **GPL-3.0-or-later:** All SigmaOS components carry `GPL-3.0-or-later`.
- **Zero Hardcoded Secrets:** No credentials in source or logs.

### 3.2 Component-Specific Rules

- **Sysfs fidelity:** profile writes must use the verbatim token from
  `platform_profile_choices` (e.g. `low-power`), never a canonical
  name. `detect` must tolerate missing sysfs nodes (laptops without
  dGPU, desktops without platform_profile).
- **Test isolation:** all sysfs access goes through `SysFs`; tests
  must build fixture trees under `temp_dir` and never read or write
  the host `/sys`. New sysfs surfaces need a `--sysroot`-reachable
  path.
- **GPU-mode honesty:** `set_gpu_mode` validates topology before
  writing `power/control`; impossible modes return
  `GpuUnavailable`, never partial writes.
- **Daemon safety:** the `daemon` loop must only write when the
  computed profile differs from `current_profile` (no sysfs churn).

### 3.3 Build & Test Commands

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
cargo test
```

### 3.4 Competitor Gap Analysis (Pop!_OS power row)

| Capability | system76-power-class | SigmaOS-system76-power |
|---|---|---|
| platform_profile get/set | ACPI platform_profile | implemented (choice-token writes) |
| AC-state auto policy | battery/balanced/perf switch | implemented (`auto`, `daemon`) |
| Hybrid GPU mode | integrated/hybrid/nvidia | implemented via runtime-PM |
| PRIME render offload | env + driver config | missing (next) |
| Non-ACPI platforms | vendor daemons | missing (next) |
| systemd integration | systemd service | missing (next) |

### 3.5 Security & Documentation Notes

- Mutating commands support `--dry-run`; `--json` for scripting.
- sysfs writes are the only side effects — least privilege: run as
  root or via a dedicated systemd unit with sysfs group access.

## 4. Verification Checklist Before Commit

- [ ] `cargo fmt --all -- --check` clean
- [ ] `cargo clippy --all-targets --all-features -- -D warnings` clean
- [ ] `cargo test` green (AAA tests for every new sysfs path)
- [ ] `COMPONENT.toml` maturity/test_evidence updated
- [ ] `STATUS.md` / `AI-AGENT-STATUS.md` regenerated
- [ ] Commit on `main`, push `origin main` (once GitHub repo exists)
