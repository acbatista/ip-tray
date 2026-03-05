# ADR-001 — Seleção de Tecnologia

**Data:** 2026-03-04
**Status:** Aceito
**Decisores:** Time de Arquitetura

---

## Contexto

Precisamos de uma aplicação de system tray multiplataforma que:
- Rode em macOS, Windows e Linux com um único codebase
- Tenha footprint mínimo (memória, CPU, tamanho do binário)
- Tenha um perfil de manutenção sustentável

Candidatos avaliados:

| Opção | Linguagem | Framework | Tamanho do binário | Memória |
|-------|-----------|-----------|-------------------|---------|
| A | TypeScript | Electron | ~120 MB | ~150 MB |
| B | Go | systray | ~8 MB | ~12 MB |
| C | Rust | Tauri 2 | ~4 MB | ~8 MB |
| D | C++ | Qt | ~30 MB | ~20 MB |

---

## Decisão

**Opção C — Rust + Tauri 2** foi selecionada.

---

## Justificativa

### Rust

- Garantias de segurança de memória sem coletor de lixo
- Abstrações de custo zero permitem código de alto nível idiomático com desempenho de nível C
- Ecossistema rico: `local-ip-address`, `arboard`, `thiserror` possuem implementações pure Rust multiplataforma
- Binário único com link estático (sem runtime para distribuir)
- `cargo` oferece builds determinísticos e reproduzíveis

### Tauri 2

- API de system tray nativa que delega para primitivos do SO:
  - macOS: `NSStatusItem`
  - Windows: `Shell_NotifyIcon`
  - Linux: `libayatana-appindicator` / `libappindicator`
- Projetado para o caso de uso "sem webview / somente tray" a partir da versão 2
- Manutenção ativa e comunidade grande
- Licença dupla MIT / Apache-2.0 — compatível com uso comercial

### Opções rejeitadas

**Electron** foi rejeitado porque o runtime do Chromium torna o binário >100 MB
e consome ~150 MB de RAM para um tray trivial.

**Go + systray** é uma alternativa razoável, mas o runtime do Go adiciona
overhead e o ecossistema para integração de UI nativa é mais limitado que o do Tauri.

**Qt** requer conformidade com LGPL ou licença comercial, e o gerenciamento de
memória em C++ aumenta o risco de manutenção a longo prazo.

---

## Consequências

- **Positivo:** Binário pequeno, baixo uso de memória, type safety completa, ótimas APIs de tray multiplataforma
- **Negativo:** Rust tem curva de aprendizado mais íngreme do que TypeScript ou Go
- **Risco:** Tauri 2 é relativamente novo; a superfície da API pode mudar. Mitigado fixando em semver `"2"` no `Cargo.toml`
