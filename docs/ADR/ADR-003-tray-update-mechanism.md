# ADR-003 — Mecanismo de Atualização do Tray

**Data:** 2026-03-04
**Status:** Aceito
**Decisores:** Time de Arquitetura

---

## Contexto

A interface do tray deve refletir o endereço IP atual. Três superfícies de
atualização existem:

1. **Tooltip** — exibido ao passar o mouse; disponível em todas as plataformas
2. **Título** — texto ao lado do ícone; somente macOS via `NSStatusItem.button.title`
3. **Itens do menu** — menu de contexto exibido ao clicar

O desafio é propagar mudanças de IP da task assíncrona em background para
essas três superfícies de forma segura e eficiente.

Alternativas avaliadas:

| Estratégia | Descrição | Trade-off |
|-----------|-----------|-----------|
| A — Armazenar handle de `MenuItem` em `Arc<Mutex<>>` | Manter referência a cada item; chamar `set_text()` na mudança | Requer lock entre limites assíncronos; complexo |
| B — Reconstruir menu completo a cada mudança | Recriar todos os objetos `MenuItem` e chamar `tray.set_menu()` | Levemente mais custoso, mas simples e seguro |
| C — Atualização via evento Tauri com `emit` | Emitir evento Tauri e ouvir em handler Rust | Adiciona indireção; eventos são projetados para frontend↔backend, não para apps somente tray |
| D — Armazenar handle do tray e atualizar só o tooltip | Apenas tooltip; sem linha de IP no menu expandido | UX inferior — IP não visível no menu expandido |

---

## Decisão

**Estratégia B — Reconstruir o menu completo a cada mudança de IP.**

---

## Justificativa

- Um menu com 6 itens (display IP, separador, Refresh, Copiar, separador, Sair)
  reconstrói em microssegundos; sem impacto mensurável de desempenho
- Evita manter handles de `MenuItem` entre limites de tasks assíncronas,
  eliminando a necessidade de primitivas de locking adicionais
- O código em `TrayManager::build_menu()` é uma função pura (sem estado mutável
  compartilhado) — fácil de testar e raciocinar
- A Estratégia A exigiria armazenar `Arc<Mutex<MenuItem>>` no estado da app,
  complicando o modelo de ownership e o lifetime dos handles do Tauri

### Estratégia de atualização por plataforma

| Plataforma | Tooltip | Título | Menu |
|------------|---------|--------|------|
| macOS | `tray.set_tooltip()` | `tray.set_title()` | `tray.set_menu()` |
| Windows | `tray.set_tooltip()` | N/A | `tray.set_menu()` |
| Linux | `tray.set_tooltip()` | N/A | `tray.set_menu()` |

O branch do título no macOS é protegido por `#[cfg(target_os = "macos")]`
para evitar chamar uma API não suportada em outras plataformas.

---

## Consequências

- **Positivo:** Simples, sem estado, correto em todas as plataformas, fácil de estender
- **Negativo:** Cria alocações de objetos de menu de vida curta a cada 30 segundos (negligível)
- **Risco:** Se o Tauri 2 mudar a assinatura da API `set_menu()`, o `TrayManager`
  é o único ponto de mudança
