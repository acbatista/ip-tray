# ADR-003 — Tray Update Mechanism

**Date:** 2026-03-04
**Status:** Accepted
**Deciders:** Architecture team

---

## Context

The tray UI must reflect the current IP address. Three update surfaces exist:

1. **Tooltip** — shown on hover; available on all platforms
2. **Title** — text next to the icon; macOS-only via `NSStatusItem.button.title`
3. **Menu items** — context menu displayed on click

The challenge is propagating IP changes from the async background task to these three surfaces safely and efficiently.

Alternatives evaluated:

| Strategy | Description | Tradeoff |
|----------|-------------|----------|
| A — Store `MenuItem` handle in `Arc<Mutex<>>` | Keep a reference to each menu item; call `set_text()` on change | Requires locking across async boundaries; complex |
| B — Rebuild full menu on every change | Re-create all `MenuItem` objects and call `tray.set_menu()` | Slightly wasteful but simple and safe |
| C — Tauri event-driven update via `emit` | Emit a Tauri event and listen in a Rust handler | Adds indirection; events are designed for frontend↔backend, not for tray-only apps |
| D — Store tray handle and update tooltip only | Only tooltip; no menu row for IP | Poorer UX — no visible IP in expanded menu |

---

## Decision

**Strategy B — Rebuild the full menu on every IP change.**

---

## Rationale

- A menu with 6 items (IP display, separator, Refresh, Copy, separator, Quit) rebuilds in microseconds; there is no measurable performance impact
- Avoids holding `MenuItem` handles across async task boundaries, eliminating the need for additional locking primitives
- The code in `TrayManager::build_menu()` is a pure function (no shared mutable state) — easy to test and reason about
- Strategy A would require storing `Arc<Mutex<MenuItem>>` in the app state, complicating the ownership model and the lifetime of Tauri handles

### Platform-specific update strategy

| Platform | Tooltip | Title | Menu |
|----------|---------|-------|------|
| macOS | `tray.set_tooltip()` | `tray.set_title()` | `tray.set_menu()` |
| Windows | `tray.set_tooltip()` | N/A | `tray.set_menu()` |
| Linux | `tray.set_tooltip()` | N/A | `tray.set_menu()` |

The macOS title branch is gated with `#[cfg(target_os = "macos")]` to avoid calling an unsupported API on other platforms.

---

## Consequences

- **Positive:** Simple, stateless, correct across all platforms, easy to extend
- **Negative:** Creates short-lived menu object allocations every 30 seconds (negligible)
- **Risk:** If Tauri 2 changes the `set_menu()` API signature, `TrayManager` is the single point of change
