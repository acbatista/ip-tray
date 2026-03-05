# Diagramas C4 — IPTray

## Nível 1: Contexto do Sistema

```
┌─────────────────────────────────────────────────────────┐
│                   Contexto do Sistema                   │
└─────────────────────────────────────────────────────────┘

         ┌──────────┐
         │ Usuário  │
         └────┬─────┘
              │  Visualiza IP no tray
              │  Clica nos itens do menu
              ▼
    ┌─────────────────┐
    │  Aplicação      │   Rust + Tauri 2
    │  IPTray (Tray)  │
    └────────┬────────┘
             │  Lê interfaces de rede
             │  Consulta API externa (opcional)
             ▼
    ┌─────────────────┐        ┌─────────────────────┐
    │  Rede do SO     │        │  API Externa        │
    │  (Host OS)      │        │  app.com/api/v1/    │
    │  macOS/Win/Linux│        │  consulta           │
    └─────────────────┘        └─────────────────────┘
```

---

## Nível 2: Diagrama de Containers

```
┌──────────────────────────────────────────────────────────────┐
│                      Processo IPTray                         │
│                                                              │
│  ┌─────────────┐    ┌─────────────┐    ┌──────────────────┐ │
│  │  Task Back- │    │  Estado App │    │  Event Loop      │ │
│  │  ground     │───▶│  (IpService)│◀───│  Tauri           │ │
│  │  (tokio)    │    │  RwLock<>   │    │  (thread principal)│ │
│  └──────┬──────┘    └─────────────┘    └────────┬─────────┘ │
│         │                                        │           │
│         │ fetch_addresses()                      │ on_menu_  │
│         ▼                                        │ event()   │
│  ┌─────────────────────┐                         │           │
│  │ LocalNetworkRepo    │                         ▼           │
│  │ (infraestrutura)    │              ┌──────────────────┐   │
│  └──────────┬──────────┘              │  TrayManager     │   │
│             │                         │  (apresentação)  │   │
│             │ list_afinet_netifas()   └──────────────────┘   │
│             ▼                                                 │
│  ┌─────────────────────┐    ┌──────────────────────────────┐ │
│  │  APIs de Rede do SO │    │  ApiClient (OAuth 2.0)       │ │
│  └─────────────────────┘    │  ConsultaService             │ │
│                              │  OS Keychain                 │ │
│                              └──────────────────────────────┘ │
└──────────────────────────────────────────────────────────────┘
```

---

## Nível 3: Diagrama de Componentes (módulos Rust)

```
lib.rs  (Raiz de Composição)
  │
  ├── domain::IpAddressInfo         ← Objeto de Valor
  ├── domain::ConsultaResult        ← Objeto de Valor (resposta da API)
  ├── domain::DomainError           ← Erro tipado
  │
  ├── application::IpRepository     ← Port (trait)
  ├── application::IpService        ← Coordenador de caso de uso
  │       └── Arc<RwLock<Estado>>
  │
  ├── application::ConsultaRepository ← Port (trait)
  ├── application::ConsultaService    ← Coordenador de caso de uso
  │       └── Arc<RwLock<Estado>> + Mutex<label>
  │
  ├── infrastructure::LocalNetworkRepository  ← Adaptador
  │       └── local_ip_address::list_afinet_netifas()
  │
  ├── infrastructure::ApiClient              ← Cliente HTTP autenticado
  │       └── OAuth 2.0 Client Credentials + cache de token
  │
  ├── infrastructure::ApiConsultaRepository  ← Adaptador HTTP
  │       └── GET /api/v1/consulta
  │
  ├── infrastructure::ApiCredentials         ← Configuração segura
  │       └── OS Keychain + Secret<String>
  │
  ├── infrastructure::anti_debug             ← Segurança Camada 1
  │       └── sysctl / IsDebuggerPresent / /proc/self/status
  │
  └── presentation::TrayManager     ← Adaptador de UI do tray
          ├── TrayIconBuilder (Tauri 2)
          ├── Menu / MenuItem
          └── arboard::Clipboard
```

---

## Nível 4: Código (fluxos de dados principais)

### Fluxo de refresh do IP

```rust
// Task em background (a cada 30 s)
IpService::refresh()
  -> IpRepository::fetch_addresses()          // chamada síncrona ao SO
  -> list_afinet_netifas()                    // FFI → SO
  <- Vec<(String, IpAddr)>
  -> filtrar + ordenar
  <- Vec<IpAddressInfo>
  -> RwLock::write() atualiza cache
  <- Ok(Vec<IpAddressInfo>)

TrayManager::update_display(app, &enderecos)
  -> tray.set_tooltip("IPTray\nIP: 192.168.1.100")
  -> tray.set_title("192.168.1.100")    // somente macOS
  -> build_menu(app, "192.168.1.100 (en0)")
  -> tray.set_menu(novo_menu)
```

### Fluxo de consulta à API

```rust
// Usuário clica em "Consultar API"
ConsultaService::consultar()
  -> ApiClient::bearer_token()
       -> keyring::Entry::get_password()      // lê secret do OS Keychain
       -> POST /oauth/token                   // obtém access_token
       <- Secret<String> (zeroize no drop)
  -> GET /api/v1/consulta
       -> Authorization: Bearer <token>
  <- ConsultaResult { success, data, message }
  -> Secret<String>::zeroize()               // token zerado na memória
```
