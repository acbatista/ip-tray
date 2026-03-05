# Documento de Arquitetura — IPTray

**Versão:** 1.1
**Status:** Ativo
**Última atualização:** 2026-03-04
**Autor:** Arquitetura e Design de Solução

---

## 1. Visão Geral

O IPTray é uma aplicação de system tray leve e multiplataforma que monitora e
exibe continuamente o endereço IP local ativo da máquina host. Implementada em
Rust utilizando o framework Tauri 2.

### Objetivos

| Objetivo | Descrição |
|----------|-----------|
| G-01 | Executar de forma discreta como ícone de tray no macOS, Windows e Linux |
| G-02 | Exibir o endereço IP local primário de relance (tooltip + título macOS) |
| G-03 | Permitir que o usuário copie o IP para a área de transferência via menu do tray |
| G-04 | Atualizar o IP automaticamente a cada 30 segundos e sob demanda |
| G-05 | Distribuir um único binário sem dependências de runtime |

### Não-Objetivos

- Detecção de IP remoto ou público
- Consciência de túnel VPN
- Monitoramento de tráfego de rede
- Persistência de configurações / interface de configuração

---

## 2. Atributos de Qualidade (Drivers Arquiteturais)

| ID | Atributo | Cenário | Medida |
|----|----------|---------|--------|
| QA-01 | **Portabilidade** | Deve rodar em macOS 12+, Windows 10+ e Ubuntu 22.04+ | Único codebase; CI confirma os três targets |
| QA-02 | **Desempenho** | O refresh do IP não deve bloquear a thread de UI | Task assíncrona em background; atualização do tray na thread principal |
| QA-03 | **Confiabilidade** | O app não deve travar em mudanças de rede | Tratamento gracioso de erros; último IP conhecido preservado em falhas |
| QA-04 | **Manutenibilidade** | Novas fontes de IP ou targets de exibição podem ser adicionados sem alterar outras camadas | Inversão de Dependência via trait `IpRepository` |
| QA-05 | **Tamanho do binário** | Binário de release ≤ 5 MB | `opt-level = "z"`, LTO, `strip = true` |

---

## 3. Estilo Arquitetural

**Clean Architecture** (variante onion/hexagonal) com quatro camadas concêntricas:

```
┌─────────────────────────────────────────┐
│         Camada de Apresentação          │  ← Tray Tauri, menus, área de transferência
├─────────────────────────────────────────┤
│          Camada de Aplicação            │  ← Orquestração de casos de uso
├─────────────────────────────────────────┤
│           Camada de Domínio             │  ← Objetos de valor, erros de domínio
├─────────────────────────────────────────┤
│        Camada de Infraestrutura         │  ← APIs de rede do SO (local-ip-address)
└─────────────────────────────────────────┘
```

As setas de dependência apontam **somente para dentro**. A camada de domínio
não possui dependências de nenhuma outra camada ou crate externo.

---

## 4. Diagrama de Componentes

```
src-tauri/src/
│
├── main.rs                        Ponto de entrada (diretiva de subsistema do SO)
├── lib.rs                         Raiz de composição — conecta todas as camadas
│
├── domain/
│   ├── ip_address.rs              IpAddressInfo (objeto de valor)
│   ├── consulta.rs                ConsultaResult (objeto de valor da API)
│   └── error.rs                   DomainError (erros tipados)
│
├── application/
│   ├── ip_service.rs              IpService + trait IpRepository (port)
│   └── consulta_service.rs        ConsultaService + trait ConsultaRepository (port)
│
├── infrastructure/
│   ├── network_repository.rs      LocalNetworkRepository (adaptador)
│   ├── api_credentials.rs         ApiCredentials (OS Keychain + env vars)
│   ├── api_client.rs              ApiClient (OAuth 2.0 + cache de token)
│   ├── api_consulta_repository.rs ApiConsultaRepository (adaptador HTTP)
│   └── anti_debug.rs              Proteção anti-debug (Camada 1 de segurança)
│
└── presentation/
    └── tray_manager.rs            TrayManager (tray Tauri + menu)
```

---

## 5. Visão de Runtime

### 5.1 Sequência de Inicialização

```
main()
  └─▶ lib::run()
        ├─▶ Anti-debug watchdog (Camada 1)
        └─▶ tauri::Builder::setup()
              ├─▶ LocalNetworkRepository::new()         [infra]
              ├─▶ IpService::new(repository)            [app]
              ├─▶ app.manage(service)                   [estado]
              ├─▶ setup_consulta_service(app)           [opcional]
              ├─▶ TrayManager::build(app, service)      [apresentação]
              └─▶ start_refresh_task(app, service)      [loop assíncrono]
```

### 5.2 Loop de Refresh

```
A cada 30 s (+ imediatamente no início):
  tick tokio::interval
    └─▶ IpService::refresh()
          └─▶ IpRepository::fetch_addresses()    [syscall do SO]
                └─▶ list_afinet_netifas()
          └─▶ RwLock::write() → atualizar cache
    └─▶ TrayManager::update_display(enderecos)
          ├─▶ tray.set_tooltip(...)
          ├─▶ tray.set_title(...)   [somente macOS]
          └─▶ tray.set_menu(menu reconstruído)
```

### 5.3 Interação do Usuário: item "Refresh"

```
Usuário clica em "Refresh"
  └─▶ TrayManager::handle_menu_event("refresh")
        └─▶ task assíncrona: IpService::refresh()
              └─▶ TrayManager::update_display(...)
```

### 5.4 Interação do Usuário: item "Copiar IP"

```
Usuário clica em "Copy IP"
  └─▶ TrayManager::handle_menu_event("copy_ip")
        └─▶ task assíncrona: IpService::get_primary_address()
              └─▶ arboard::Clipboard::set_text(ip)
```

### 5.5 Interação do Usuário: item "Consultar API"

```
Usuário clica em "Consultar API"
  └─▶ TrayManager::handle_menu_event("consultar_api")
        └─▶ task assíncrona: ConsultaService::consultar()
              ├─▶ ApiClient::bearer_token()    [OAuth 2.0]
              └─▶ GET /api/v1/consulta
        └─▶ TrayManager::update_display(...) [exibe resultado]
```

---

## 6. Stack Tecnológico

| Responsabilidade | Tecnologia | Justificativa |
|-----------------|------------|---------------|
| Linguagem | Rust 1.77+ | Segurança de memória, abstrações de custo zero, binário único |
| Framework | Tauri 2 | Tray nativo multiplataforma, overhead mínimo vs Electron |
| Detecção de IP | `local-ip-address 0.6` | Wrapper fino sobre getifaddrs / GetAdaptersAddresses do SO |
| Runtime assíncrono | Tokio (via Tauri) | Refresh agendado sem bloquear o event loop |
| Área de transferência | `arboard 3` | Pure Rust, multiplataforma, sem deps C no Windows |
| Tratamento de erros | `thiserror 2` | Derive macros de custo zero para erros tipados |
| Logging | `log` + `env_logger` | Facade de logging padrão do Rust |
| Cliente HTTP | `reqwest 0.12` | Async, rustls (sem OpenSSL), suporte a JSON |
| Segurança de memória | `secrecy 0.8` + `zeroize 1` | Zeroize de secrets no drop, Debug redacted |
| OS Keychain | `keyring 3` | Abstração multiplataforma do cofre nativo do SO |

---

## 7. Visão de Implantação

### Matriz de Build

| SO | Arquitetura | Formato do pacote |
|----|-------------|-------------------|
| macOS | arm64 / x86_64 | `.app`, `.dmg` |
| Windows | x86_64 | `.msi`, `.exe` (NSIS) |
| Linux | x86_64 | `.deb`, `.rpm`, `.AppImage` |

### Dependência de Runtime no Linux

O suporte ao system tray no Linux requer `libayatana-appindicator3-1`
(ou o mais antigo `libappindicator3-1`). Esta dependência é declarada
automaticamente pelo Tauri nas dependências do pacote `.deb`.

---

## 8. Considerações de Segurança

| Ameaça | Mitigação |
|--------|-----------|
| Divulgação do endereço IP | Informação exibida apenas ao usuário local via tray do SO; sem transmissão de rede |
| Vazamento via área de transferência | Escrita na área de transferência é iniciada pelo usuário (ação explícita "Copy IP") |
| Supply chain | `Cargo.lock` commitado; CI usa versões de actions fixadas |
| Escalada de privilégios | Aplicação não solicita permissões elevadas; lê apenas a tabela de interfaces de rede |
| Inspeção de secrets em memória | Camada 1: anti-debug watchdog; Camada 2: OS Keychain + zeroize automático |
| Credentials em disco | Armazenadas no OS Keychain, nunca em arquivos de texto ou variáveis de ambiente |

---

## 9. Índice de ADRs

| ADR | Título | Status |
|-----|--------|--------|
| [ADR-001](ADR/ADR-001-technology-selection.md) | Seleção de Tecnologia | Aceito |
| [ADR-002](ADR/ADR-002-ip-detection-strategy.md) | Estratégia de Detecção de IP | Aceito |
| [ADR-003](ADR/ADR-003-tray-update-mechanism.md) | Mecanismo de Atualização do Tray | Aceito |
| [ADR-004](ADR/ADR-004-security-hardening.md) | Hardening de Segurança | Aceito |

---

## 10. Diagramas

- [Diagrama C4](diagrams/c4-context.md)
