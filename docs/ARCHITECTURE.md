# Architecture Document — IPTray

**Version:** 1.0
**Status:** Active
**Last updated:** 2026-03-04
**Author:** Architecture & Solution Design

---

## 1. Overview

IPTray is a lightweight, cross-platform system tray application that continuously monitors and displays the host machine's active local IP address. It is implemented in Rust using the Tauri 2 framework.

### Goals

| Goal | Description |
|------|-------------|
| G-01 | Run unobtrusively as a tray icon on macOS, Windows, and Linux |
| G-02 | Display the primary local IP address at a glance (tooltip + macOS title) |
| G-03 | Allow the user to copy the IP to the clipboard via the tray menu |
| G-04 | Refresh the IP automatically every 30 seconds and on demand |
| G-05 | Ship a single binary with no runtime dependencies |

### Non-Goals

- Remote or public IP detection
- VPN tunnel awareness
- Network traffic monitoring
- Settings persistence / configuration UI

---

## 2. Quality Attributes (Architecture Drivers)

| ID | Attribute | Scenario | Measure |
|----|-----------|----------|---------|
| QA-01 | **Portability** | Must run on macOS 12+, Windows 10+, and Ubuntu 22.04+ | Single codebase; CI confirms all three targets |
| QA-02 | **Performance** | IP refresh must not block the UI thread | Async background task; tray update on main thread |
| QA-03 | **Reliability** | App must not crash on network changes | Graceful error handling; last-known IP preserved on failure |
| QA-04 | **Maintainability** | New IP sources or display targets can be added with zero changes to other layers | Dependency Inversion via `IpRepository` trait |
| QA-05 | **Binary size** | Release binary ≤ 5 MB | `opt-level = "z"`, LTO, `strip = true` |

---

## 3. Architectural Style

**Clean Architecture** (onion/hexagonal variant) with four concentric layers:

```
┌─────────────────────────────────────────┐
│           Presentation Layer            │  ← Tauri tray, menus, clipboard
├─────────────────────────────────────────┤
│          Application Layer              │  ← Use-case orchestration
├─────────────────────────────────────────┤
│           Domain Layer                  │  ← Value objects, domain errors
├─────────────────────────────────────────┤
│         Infrastructure Layer            │  ← OS network APIs (local-ip-address)
└─────────────────────────────────────────┘
```

Dependency arrows point **inward only**. The domain layer has zero dependencies on any other layer or external crate.

---

## 4. Component Diagram

```
src-tauri/src/
│
├── main.rs                        Entry point (OS subsystem directive)
├── lib.rs                         Composition root — wires all layers
│
├── domain/
│   ├── ip_address.rs              IpAddressInfo (value object)
│   └── error.rs                   DomainError (typed errors)
│
├── application/
│   └── ip_service.rs              IpService + IpRepository trait (port)
│
├── infrastructure/
│   └── network_repository.rs      LocalNetworkRepository (adapter)
│
└── presentation/
    └── tray_manager.rs            TrayManager (Tauri tray + menu)
```

---

## 5. Runtime View

### 5.1 Startup Sequence

```
main()
  └─▶ lib::run()
        └─▶ tauri::Builder::setup()
              ├─▶ LocalNetworkRepository::new()     [infra]
              ├─▶ IpService::new(repository)        [app]
              ├─▶ app.manage(service)               [state]
              ├─▶ TrayManager::build(app, service)  [presentation]
              └─▶ start_refresh_task(app, service)  [async loop]
```

### 5.2 Refresh Loop

```
Every 30 s (+ immediate on start):
  tokio::interval tick
    └─▶ IpService::refresh()
          └─▶ IpRepository::fetch_addresses()    [OS syscall]
                └─▶ list_afinet_netifas()
          └─▶ RwLock::write() → update cache
    └─▶ TrayManager::update_display(addresses)
          ├─▶ tray.set_tooltip(...)
          ├─▶ tray.set_title(...)   [macOS only]
          └─▶ tray.set_menu(rebuilt menu)
```

### 5.3 User Interaction: "Refresh" menu item

```
User clicks "Refresh"
  └─▶ TrayManager::handle_menu_event("refresh")
        └─▶ async task: IpService::refresh()
              └─▶ TrayManager::update_display(...)
```

### 5.4 User Interaction: "Copy IP" menu item

```
User clicks "Copy IP"
  └─▶ TrayManager::handle_menu_event("copy_ip")
        └─▶ async task: IpService::get_primary_address()
              └─▶ arboard::Clipboard::set_text(ip)
```

---

## 6. Technology Stack

| Concern | Technology | Rationale |
|---------|------------|-----------|
| Language | Rust 1.77+ | Memory safety, zero-cost abstractions, single binary output |
| Framework | Tauri 2 | Cross-platform native tray, minimal overhead vs Electron |
| IP detection | `local-ip-address 0.6` | Thin wrapper over OS getifaddrs / GetAdaptersAddresses |
| Async runtime | Tokio (via Tauri) | Scheduled refresh without blocking the event loop |
| Clipboard | `arboard 3` | Pure Rust, cross-platform, no C deps on Windows |
| Error handling | `thiserror 2` | Zero-cost derive macros for typed errors |
| Logging | `log` + `env_logger` | Standard Rust logging facade |

---

## 7. Deployment View

### Build Matrix

| OS | Architecture | Bundle format |
|----|--------------|---------------|
| macOS | arm64 / x86_64 | `.app`, `.dmg` |
| Windows | x86_64 | `.msi`, `.exe` (NSIS) |
| Linux | x86_64 | `.deb`, `.rpm`, `.AppImage` |

### Linux Runtime Dependency

Linux system tray support requires `libayatana-appindicator3-1` (or the older `libappindicator3-1`). This is declared in the `.deb` package dependencies automatically by Tauri.

---

## 8. Security Considerations

| Threat | Mitigation |
|--------|-----------|
| IP address disclosure | Information displayed only to the local user via OS tray; no network transmission |
| Clipboard leakage | Clipboard write is user-initiated (explicit "Copy IP" action) |
| Supply chain | `Cargo.lock` is committed; CI uses pinned action versions |
| Privilege escalation | Application requests no elevated permissions; reads only the network interface table |

---

## 9. ADR Index

| ADR | Title | Status |
|-----|-------|--------|
| [ADR-001](ADR/ADR-001-technology-selection.md) | Technology Selection | Accepted |
| [ADR-002](ADR/ADR-002-ip-detection-strategy.md) | IP Detection Strategy | Accepted |
| [ADR-003](ADR/ADR-003-tray-update-mechanism.md) | Tray Update Mechanism | Accepted |

---

## 10. Diagrams

- [C4 Context Diagram](diagrams/c4-context.md)
