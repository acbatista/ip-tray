# ADR-001 — Technology Selection

**Date:** 2026-03-04
**Status:** Accepted
**Deciders:** Architecture team

---

## Context

We need a cross-platform system tray application that:
- Runs on macOS, Windows, and Linux with a single codebase
- Has a minimal footprint (memory, CPU, binary size)
- Has a sustainable maintenance profile

Candidates evaluated:

| Option | Language | Framework | Binary size | Memory |
|--------|----------|-----------|-------------|--------|
| A | TypeScript | Electron | ~120 MB | ~150 MB |
| B | Go | systray | ~8 MB | ~12 MB |
| C | Rust | Tauri 2 | ~4 MB | ~8 MB |
| D | C++ | Qt | ~30 MB | ~20 MB |

---

## Decision

**Option C — Rust + Tauri 2** was selected.

---

## Rationale

### Rust

- Memory safety guarantees without a garbage collector
- Zero-cost abstractions enable idiomatic high-level code at C-level performance
- Rich ecosystem: `local-ip-address`, `arboard`, `thiserror` all have pure-Rust cross-platform implementations
- Single statically-linked binary (no runtime to ship)
- `cargo` provides deterministic, reproducible builds

### Tauri 2

- Native system tray API that delegates to OS primitives:
  - macOS: `NSStatusItem`
  - Windows: `Shell_NotifyIcon`
  - Linux: `libayatana-appindicator` / `libappindicator`
- Designed as a "no webview / tray-only" use case from version 2 onward
- Active maintenance and a large community
- MIT / Apache-2.0 dual license — compatible with commercial use

### Rejected options

**Electron** was rejected due to the Chromium runtime making the binary >100 MB and consuming ~150 MB RAM for a trivial tray app.

**Go + systray** is a reasonable alternative but the Go runtime adds overhead and the ecosystem for native UI integration is thinner than Tauri's.

**Qt** requires either LGPL compliance or a commercial license, and C++ memory management increases long-term maintenance risk.

---

## Consequences

- **Positive:** Small binary, low memory, full type safety, great cross-platform tray APIs
- **Negative:** Rust has a steeper learning curve than TypeScript or Go
- **Risk:** Tauri 2 is relatively new; API surface may change. Mitigated by pinning to semver `"2"` in `Cargo.toml`
