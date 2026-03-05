# C4 Diagrams — IPTray

## Level 1: System Context

```
┌─────────────────────────────────────────────────────────┐
│                     System Context                      │
└─────────────────────────────────────────────────────────┘

         ┌──────────┐
         │   User   │
         └────┬─────┘
              │  Views IP in tray
              │  Clicks menu items
              ▼
    ┌─────────────────┐
    │    IPTray App   │   Rust + Tauri 2
    │  (System Tray)  │
    └────────┬────────┘
             │  Reads network interfaces
             ▼
    ┌─────────────────┐
    │  Host OS Network│   macOS / Windows / Linux
    │  Stack          │   (getifaddrs / GetAdaptersAddresses)
    └─────────────────┘
```

---

## Level 2: Container Diagram

```
┌──────────────────────────────────────────────────────────────┐
│                        IPTray Process                        │
│                                                              │
│  ┌─────────────┐    ┌─────────────┐    ┌──────────────────┐ │
│  │  Background │    │  App State  │    │  Tauri Event     │ │
│  │  Async Task │───▶│  (IpService)│◀───│  Loop            │ │
│  │  (tokio)    │    │  RwLock<>   │    │  (main thread)   │ │
│  └──────┬──────┘    └─────────────┘    └────────┬─────────┘ │
│         │                                        │           │
│         │ fetch_addresses()                      │ on_menu_  │
│         ▼                                        │ event()   │
│  ┌─────────────────────┐                         │           │
│  │ LocalNetworkRepo    │                         ▼           │
│  │ (infrastructure)    │              ┌──────────────────┐   │
│  └──────────┬──────────┘              │  TrayManager     │   │
│             │                         │  (presentation)  │   │
│             │ list_afinet_netifas()   └──────────────────┘   │
│             ▼                                                 │
│  ┌─────────────────────┐                                     │
│  │  OS Network APIs    │                                     │
│  └─────────────────────┘                                     │
└──────────────────────────────────────────────────────────────┘
```

---

## Level 3: Component Diagram (Rust modules)

```
lib.rs  (Composition Root)
  │
  ├── domain::IpAddressInfo         ← Value Object
  ├── domain::DomainError           ← Typed error
  │
  ├── application::IpRepository     ← Port (trait)
  ├── application::IpService        ← Use-case coordinator
  │       └── Arc<RwLock<State>>
  │
  ├── infrastructure::LocalNetworkRepository   ← Adapter
  │       └── local_ip_address::list_afinet_netifas()
  │
  └── presentation::TrayManager     ← Tray UI adapter
          ├── TrayIconBuilder (Tauri 2)
          ├── Menu / MenuItem
          └── arboard::Clipboard
```

---

## Level 4: Code (key data flows)

### IP refresh flow

```rust
// Background task (every 30 s)
IpService::refresh()
  -> IpRepository::fetch_addresses()          // sync OS call
  -> list_afinet_netifas()                    // FFI → OS
  <- Vec<(String, IpAddr)>
  -> filter + sort
  <- Vec<IpAddressInfo>
  -> RwLock::write() update cache
  <- Ok(Vec<IpAddressInfo>)

TrayManager::update_display(app, &addresses)
  -> tray.set_tooltip("IPTray\nIP: 192.168.1.100")
  -> tray.set_title("192.168.1.100")   // macOS only
  -> build_menu(app, "192.168.1.100 (en0)")
  -> tray.set_menu(new_menu)
```
