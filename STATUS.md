# SigmaOS-system76-power — Status, Connections & AI Agent Rules

> **Last Inspected:** 2026-12-25 · **License:** `GPL-3.0-or-later` · **Maturity:** `Beta`

## 1. Current Working Status

- **Description:** Hybrid GPU and power-profile manager — battery/balanced/performance profiles, integrated/hybrid/NVIDIA GPU mode
- **Category / Domain:** `system` (System, Power & Platform)
- **Primary Language:** `Rust` · **Rust Safety Guard (`#![forbid(unsafe_code)]`):** Yes
- **CLI:** `sigmaos-power get|set|gpu|auto|daemon` with `--json`,
  `--dry-run`, `--sysroot` (fixture sysfs for tests/containers).

## 2. Connections

- **Provides:** power-profiles, gpu-mode-switching, platform-profile
- **Depends On:** SigmaOS-kernel

## 3. AI Agent Rules & Competitor Parity

- Read `.agents/skills/sigmaos-system76-power-maintenance/SKILL.md` before making changes.
- **Comparable Open-Source OS Benchmarks:** system76-power daemon,
  TLP, powertop auto-tune, NVIDIA PRIME render offload, Pop!_OS COSMIC power panel.
- Follow SigmaOS engineering standards: no stubs, SigmaOS identity only, single `main` branch, zero hardcoded secrets, AAA + FIRST tests.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Beta`
- **Next milestone:** acpi_call/platform_profile fallback for non-ACPI platforms, PRIME render-offload env management, systemd daemon unit + udev rules
- **Test evidence:** 21 AAA tests (detect/set/dry-run/gpu-mode/auto/json fixture-sysfs); fmt/clippy clean; CLI smoke-tested on fixture sysroot
- Declared next milestone: acpi_call/platform_profile fallback for non-ACPI platforms, PRIME render-offload env management, systemd daemon unit + udev rules
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
