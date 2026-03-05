# IPTray

A lightweight, cross-platform system tray application that displays the active local IP address of your machine.

Built with **Rust** and **Tauri 2**.

---

## Features

- Runs silently in the system tray (macOS, Windows, Linux)
- Shows the primary local IP in the tooltip on all platforms
- Shows the IP as tray bar text on macOS (next to the icon)
- Context menu: view all active IPs, refresh on demand, copy to clipboard
- Auto-refreshes every 30 seconds
- ~4 MB binary, ~8 MB RAM — no Electron, no Chromium

---

## Architecture

This project follows **Clean Architecture** with strict layer separation:

```
Presentation  →  Application  →  Domain  ←  Infrastructure
(TrayManager)    (IpService)    (entities)  (NetworkRepo)
```

Full documentation:

- [Architecture Document](docs/ARCHITECTURE.md)
- [ADR-001 Technology Selection](docs/ADR/ADR-001-technology-selection.md)
- [ADR-002 IP Detection Strategy](docs/ADR/ADR-002-ip-detection-strategy.md)
- [ADR-003 Tray Update Mechanism](docs/ADR/ADR-003-tray-update-mechanism.md)
- [C4 Diagrams](docs/diagrams/c4-context.md)

---

## Prerequisites

| Tool | Version | Install |
|------|---------|---------|
| Rust | 1.77+ | `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \| sh` |
| Tauri CLI | 2.x | `cargo install tauri-cli --version "^2" --locked` |
| Node.js | any | Only needed if using `npm run tauri` shortcuts |

### Linux only

```bash
sudo apt-get install -y \
  libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev \
  patchelf
```

---

## Getting Started

### 1. Clone

```bash
git clone https://github.com/your-org/ip-tray.git
cd ip-tray
```

### 2. Generate icons

Place a source PNG (≥ 1024×1024 px) at `assets/icon.png`, then run:

```bash
./scripts/generate-icons.sh assets/icon.png
```

This calls `cargo tauri icon` and populates `src-tauri/icons/`.

### 3. Run in development

```bash
cd src-tauri
cargo tauri dev
```

The app will appear in your system tray immediately.

### 4. Build release binary

```bash
cd src-tauri
cargo tauri build
```

Bundles are output to `src-tauri/target/release/bundle/`.

---

## Project Structure

```
ip-tray/
├── src-tauri/
│   ├── src/
│   │   ├── main.rs                  Entry point
│   │   ├── lib.rs                   Composition root
│   │   ├── domain/
│   │   │   ├── ip_address.rs        IpAddressInfo value object
│   │   │   └── error.rs             DomainError types
│   │   ├── application/
│   │   │   └── ip_service.rs        IpService + IpRepository trait
│   │   ├── infrastructure/
│   │   │   └── network_repository.rs LocalNetworkRepository
│   │   └── presentation/
│   │       └── tray_manager.rs      TrayManager (Tauri tray UI)
│   ├── icons/                       Generated icons (gitignored)
│   ├── Cargo.toml
│   ├── build.rs
│   └── tauri.conf.json
├── dist/                            Minimal frontend (tray-only app)
├── docs/
│   ├── ARCHITECTURE.md
│   ├── ADR/
│   └── diagrams/
├── scripts/
│   └── generate-icons.sh
├── .github/workflows/build.yml      CI/CD pipeline
├── CHANGELOG.md
└── README.md
```

---

## Development

### Run tests

```bash
cd src-tauri
cargo test
```

### Lint

```bash
cd src-tauri
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

### Logging

Set the `RUST_LOG` environment variable to control log verbosity:

```bash
RUST_LOG=debug cargo tauri dev
```

---

## CI/CD

GitHub Actions pipeline (`.github/workflows/build.yml`):

| Job | Trigger | Description |
|-----|---------|-------------|
| `test` | Every PR | `cargo fmt`, `clippy`, `cargo test` |
| `build` | Version tags (`v*`) | Cross-compile for macOS arm64/x86, Windows, Linux |
| `release` | Version tags | Create GitHub Release with all bundles |

To release a new version:

```bash
git tag v0.2.0
git push origin v0.2.0
```

---

## License

MIT — see [LICENSE](LICENSE).
