# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Build & Development Commands

All Rust commands must be run from `src-tauri/`:

```bash
# Type-check without producing a binary (fast)
cargo check

# Run tests
cargo test

# Lint
cargo clippy --all-targets -- -D warnings

# Format check
cargo fmt --check

# Auto-format
cargo fmt

# Run in development (requires tauri-cli: cargo install tauri-cli --version "^2" --locked)
cargo tauri dev

# Build release bundles
cargo tauri build

# Generate tray/bundle icons from a source PNG (≥ 1024×1024)
./scripts/generate-icons.sh assets/icon.png
```

Set `RUST_LOG=debug` to enable verbose log output during development.

## Architecture

The project follows **Clean Architecture** with strict inward-only dependencies across four layers:

```
Presentation → Application → Domain ← Infrastructure
```

- **`domain/`** — pure Rust, zero external crate dependencies. Contains `IpAddressInfo` (value object) and `DomainError`.
- **`application/`** — declares the `IpRepository` trait (port) and `IpService` which owns a `RwLock`-protected address cache. The trait is the only coupling point between application and infrastructure.
- **`infrastructure/`** — `LocalNetworkRepository` implements `IpRepository` using `local_ip_address::list_afinet_netifas()`. Filtering/sorting of interfaces happens here (excludes loopback, docker*, veth*, etc.; sorts private IPv4 first).
- **`presentation/`** — `TrayManager` is the only Tauri-aware module. It builds the tray icon, handles menu events, and calls `update_display()` to rebuild the menu and set the tooltip on every IP change. On macOS it also calls `tray.set_title()` to show the IP inline in the menu bar.
- **`lib.rs`** — composition root: constructs the dependency graph (`LocalNetworkRepository → IpService → TrayManager`), registers `IpService` as Tauri managed state, and starts the 30-second async refresh loop via `tauri::async_runtime::spawn`.

## Key Design Constraints

- **Tray-only app**: `tauri.conf.json` has `"windows": []`. There is no webview; `dist/index.html` is a stub required by the Tauri build system.
- **Tray icon update pattern**: The full menu is rebuilt on every IP change (see ADR-003). Do not try to cache `MenuItem` handles across async tasks — that creates complex lifetime/locking issues.
- **Icon lifetime**: `tray_icon()` in `TrayManager` must return `Image<'static>`. Use `Image::new_owned(img.rgba().to_vec(), ...)` when cloning from `app.default_window_icon()` to detach the lifetime from `&AppHandle`.
- **Icon files**: `src-tauri/icons/*.png` must be **RGBA** (color type 6) PNGs. The `tauri::generate_context!()` macro validates this at compile time.
- **Linux**: Requires `libayatana-appindicator3-dev` at build time and `libayatana-appindicator3-1` at runtime.

## Documentation

Architecture decisions are recorded in `docs/ADR/`. Before changing the IP detection strategy, tray update mechanism, or technology choices, read the relevant ADR.
