# ADR-004 — Security Hardening: Anti-debug e OS Keychain

- **Date:** 2026-03-04
- **Status:** Accepted

---

## Context

O ip-tray consome uma API externa (`app.com/api/v1/consulta`) com
autenticação OAuth 2.0 Client Credentials. Essa autenticação requer um
`client_id` e um `client_secret` que, na implementação inicial, eram
carregados via variáveis de ambiente — texto simples acessível a qualquer
processo com acesso ao ambiente do processo pai.

O aplicativo será implantado em **80+ dispositivos gerenciados** de uma
cooperativa. Dois vetores de ataque foram identificados como prioritários:

1. **Credencial em repouso** — `client_secret` legível em disco (`.env`,
   variável de ambiente visível em `ps aux` ou `/proc/<pid>/environ`) antes
   do processo iniciar ou após um crash dump.

2. **Inspeção de memória em runtime** — debugger attached ao processo em
   execução (`lldb`, `gdb`, `x64dbg`) consegue inspecionar a RAM e extrair
   o `client_secret` ou o `access_token` OAuth ativo.

---

## Options Considered

| Abordagem | Credential em disco | Credential em memória | Complexidade |
|---|---|---|---|
| `.env` / variável de ambiente | Exposto (texto claro) | Exposto | Baixa |
| SQLite sem criptografia | Exposto (arquivo binário) | Exposto | Média |
| SQLite com criptografia | Protegido (mas problema recursivo da chave) | Exposto | Alta |
| **OS Keychain + Zeroize** | **Protegido** | **Minimizado** | **Média** |
| Backend Proxy | Eliminado (não existe no device) | Eliminado | Alta |

O Backend Proxy oferece a proteção máxima, mas requer infraestrutura de
servidor adicional que está fora do escopo desta iteração. Foi registrado
como evolução futura.

---

## Decision

Implementar duas camadas de proteção complementares:

### Camada 1 — Anti-debug (`infrastructure/anti_debug.rs`)

Detecta a presença de um debugger attached ao processo e encerra
imediatamente, impedindo inspeção de memória em runtime.

**Mecanismos por plataforma:**

| Plataforma | Mecanismo | API |
|---|---|---|
| macOS | Flag `P_TRACED` na struct `kinfo_proc` | `sysctl(KERN_PROC_PID)` |
| Windows | Debugger local e remoto | `IsDebuggerPresent()` + `CheckRemoteDebuggerPresent()` |
| Linux | Campo `TracerPid` no status do processo | `/proc/self/status` |

**Watchdog background:** thread separado verifica a cada 500–1500 ms
(intervalo não-determinístico para dificultar timing attacks). Encerramento
via `SIGKILL`/`TerminateProcess` — sem core dump, sem possibilidade de
interceptação pelo processo.

**Build check:** `require_release_build()` aborta em `debug_assertions`,
impedindo execução via `cargo tauri dev`.

### Camada 2 — OS Keychain + Zeroize

**OS Keychain** (`keyring` crate, cross-platform):
- macOS: Keychain Services — acesso controlado por bundle ID assinado
- Windows: DPAPI / Credential Manager — chave derivada do perfil do usuário
- Linux: libsecret / GNOME Keyring — daemon com controle de permissão por processo

**Zeroize** (`secrecy` crate):
- `client_secret` armazenado como `Secret<String>` — imprime `[REDACTED]`
  em qualquer output de `Debug`/`Display`, prevenindo vazamento em logs.
- `access_token` OAuth em cache armazenado como `Secret<String>` — ao
  expirar ou ser substituído, o valor é automaticamente sobrescrito com
  zeros na heap antes de ser liberado.

---

## Rationale

**Por que Camada 1 (anti-debug) é necessária mesmo com Keychain?**

O Keychain protege a credencial em repouso (disco). Mas uma vez que o app
lê o `client_secret` do Keychain para autenticar na API, o valor existe
em memória RAM. Sem anti-debug, um atacante com acesso ao usuário que roda
o processo pode fazer attach via debugger e ler a RAM diretamente.

As duas camadas são complementares:
- Keychain elimina exposição em disco
- Anti-debug + zeroize reduz a janela de exposição em memória

**Por que `secrecy::Secret<String>` em vez de `zeroize::Zeroize` direto?**

`Secret<String>` combina três propriedades em um tipo:
1. Zeroize automático no drop (sem esquecer de chamar manualmente)
2. `Debug` que imprime `[REDACTED]` (impossível vazar em log acidental)
3. Acesso explícito via `.expose_secret()` — o código de chamada deixa
   claro onde o valor sensível é acessado, facilitando code review

**Por que `keyring` em vez de `tauri-plugin-stronghold`?**

`tauri-plugin-stronghold` oferece criptografia forte mas requer que o
usuário forneça uma senha mestre para derivar a chave de criptografia.
Isso é inadequado para um app de sistema (tray) que roda sem interação do
usuário. O `keyring` usa o mecanismo nativo do SO que é desbloqueado
automaticamente no login — sem atrito para o usuário final.

---

## Rejected Options

**SQLite criptografado (SQLCipher):** a chave de criptografia precisa ser
armazenada em algum lugar, recriando o mesmo problema. O OS Keychain resolve
isso sem recursão porque a chave é derivada das credenciais de login do SO.

**Backend Proxy:** protege completamente (o secret nunca chega ao device),
mas requer infraestrutura de servidor, autenticação de dispositivos,
gestão de `device_key` e operações de deploy adicionais. Registrado como
evolução futura (ver `docs/security-provisioning.md` §6).

---

## Consequences

**Positivo:**
- `client_secret` nunca aparece em logs, crash dumps ou variáveis de ambiente
- Credenciais protegidas em disco pelo mecanismo nativo de cada SO
- Janela de exposição em memória RAM significativamente reduzida
- Revogar credenciais de um device: atualizar o Keychain sem tocar o código
- Zero atrito para o usuário final — desbloqueio automático no login

**Negativo / Trade-offs:**
- `cargo tauri dev` não funciona mais sem configurar o Keychain local ou
  variáveis de ambiente (fallback explícito via `from_keychain_or_env()`)
- Provisionar 80 devices requer script de TI (documentado em
  `docs/security-provisioning.md`)
- Anti-debug com SIP desabilitado no macOS pode ser contornado

**Risco residual:**
- Atacante com acesso físico + login ativo do usuário + admin → ainda pode
  extrair com esforço técnico alto
- Solução definitiva para esse cenário: Backend Proxy (ADR futuro)
