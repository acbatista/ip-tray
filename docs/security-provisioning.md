# Guia de Provisionamento de Segurança

Instruções para o time de TI provisionar as credenciais da API nos
dispositivos gerenciados da cooperativa.

---

## Visão Geral

O ip-tray armazena `client_id` e `client_secret` no **cofre nativo do
sistema operacional** (OS Keychain), nunca em arquivos de texto ou variáveis
de ambiente de produção. Este guia cobre o processo de provisionamento
inicial e operações de manutenção.

```
Dispositivo                    OS Keychain
┌──────────────────┐          ┌─────────────────────────────────┐
│  ip-tray.app     │ ◀──lê── │  service:  ip-tray              │
│                  │          │  account:  client_id → <valor>  │
│                  │          │  account:  client_secret → ***  │
└──────────────────┘          │  account:  base_url → opcional  │
                              └─────────────────────────────────┘
```

---

## 1. Pré-requisitos por Plataforma

### macOS
- macOS 11+ (Big Sur ou superior)
- Ferramenta `security` (nativa, já disponível)
- O app deve estar instalado em `/Applications/ip-tray.app` antes do provisionamento

### Windows
- Windows 10/11
- PowerShell 5.1+ ou Windows Terminal
- Módulo `CredentialManager` (nativo via DPAPI)

### Linux
- GNOME Keyring ou KWallet instalado e desbloqueado
- Pacote `libsecret-tools`: `sudo apt install libsecret-tools`

---

## 2. Provisionamento Inicial

### macOS

```bash
# Gravar client_id
security add-generic-password \
  -s "ip-tray" \
  -a "client_id" \
  -w "<CLIENT_ID>" \
  -T "/Applications/ip-tray.app" \
  -U

# Gravar client_secret
security add-generic-password \
  -s "ip-tray" \
  -a "client_secret" \
  -w "<CLIENT_SECRET>" \
  -T "/Applications/ip-tray.app" \
  -U

# Gravar base_url (opcional — padrão: https://app.com)
security add-generic-password \
  -s "ip-tray" \
  -a "base_url" \
  -w "https://app.com" \
  -T "/Applications/ip-tray.app" \
  -U
```

**Flags importantes:**
- `-T "/Applications/ip-tray.app"` — restringe acesso ao app assinado
- `-U` — atualiza se já existir (idempotente, seguro para re-executar)

### Windows (PowerShell)

```powershell
# Instalar módulo se necessário
Install-Module -Name CredentialManager -Force -Scope CurrentUser

# Gravar client_id
New-StoredCredential `
  -Target "ip-tray/client_id" `
  -UserName "ip-tray" `
  -Password "<CLIENT_ID>" `
  -Type Generic `
  -Persist LocalMachine

# Gravar client_secret
New-StoredCredential `
  -Target "ip-tray/client_secret" `
  -UserName "ip-tray" `
  -Password "<CLIENT_SECRET>" `
  -Type Generic `
  -Persist LocalMachine
```

**Alternativa via `cmdkey` (sem módulo externo):**

```cmd
cmdkey /add:ip-tray/client_id /user:ip-tray /pass:<CLIENT_ID>
cmdkey /add:ip-tray/client_secret /user:ip-tray /pass:<CLIENT_SECRET>
```

### Linux (GNOME Keyring)

```bash
# Gravar client_id
secret-tool store \
  --label "ip-tray client_id" \
  service ip-tray \
  account client_id \
  <<< "<CLIENT_ID>"

# Gravar client_secret
secret-tool store \
  --label "ip-tray client_secret" \
  service ip-tray \
  account client_secret \
  <<< "<CLIENT_SECRET>"
```

---

## 3. Verificação

Confirme que as credenciais foram gravadas corretamente:

### macOS

```bash
# Deve exibir o valor (confirme e pressione Allow se solicitado)
security find-generic-password -s "ip-tray" -a "client_id" -w
security find-generic-password -s "ip-tray" -a "client_secret" -w
```

### Windows

```powershell
Get-StoredCredential -Target "ip-tray/client_id" | Select-Object -ExpandProperty Password
Get-StoredCredential -Target "ip-tray/client_secret" | Select-Object -ExpandProperty Password
```

### Linux

```bash
secret-tool lookup service ip-tray account client_id
secret-tool lookup service ip-tray account client_secret
```

---

## 4. Atualizar Credenciais

Se o `client_secret` for rotacionado na API:

### macOS

```bash
# A flag -U atualiza o valor existente sem criar duplicata
security add-generic-password \
  -s "ip-tray" \
  -a "client_secret" \
  -w "<NOVO_CLIENT_SECRET>" \
  -T "/Applications/ip-tray.app" \
  -U
```

### Windows

```powershell
# Sobrescreve a entrada existente
New-StoredCredential `
  -Target "ip-tray/client_secret" `
  -Password "<NOVO_CLIENT_SECRET>" `
  -Type Generic `
  -Persist LocalMachine
```

### Linux

```bash
# secret-tool store sobrescreve automaticamente
secret-tool store \
  --label "ip-tray client_secret" \
  service ip-tray \
  account client_secret \
  <<< "<NOVO_CLIENT_SECRET>"
```

Reinicie o ip-tray após atualizar — as credenciais são lidas no startup.

---

## 5. Remoção / Revogação

Para remover as credenciais de um dispositivo específico (ex: dispositivo
desativado, funcionário desligado):

### macOS

```bash
security delete-generic-password -s "ip-tray" -a "client_id"
security delete-generic-password -s "ip-tray" -a "client_secret"
```

### Windows

```cmd
cmdkey /delete:ip-tray/client_id
cmdkey /delete:ip-tray/client_secret
```

### Linux

```bash
secret-tool clear service ip-tray account client_id
secret-tool clear service ip-tray account client_secret
```

---

## 6. Script de Implantação em Massa (macOS MDM)

Para implantação via Jamf, Mosyle ou outro MDM, crie um script de shell
que recebe as credenciais via parâmetros protegidos do MDM:

```bash
#!/bin/bash
# deploy-credentials.sh — executar como root ou via MDM policy
# Parâmetros passados pelo MDM (nunca em texto claro no script):
CLIENT_ID="$1"
CLIENT_SECRET="$2"

/usr/bin/security add-generic-password \
  -s "ip-tray" -a "client_id" -w "$CLIENT_ID" \
  -T "/Applications/ip-tray.app" -U

/usr/bin/security add-generic-password \
  -s "ip-tray" -a "client_secret" -w "$CLIENT_SECRET" \
  -T "/Applications/ip-tray.app" -U

# Limpar variáveis da memória do script
CLIENT_ID=""
CLIENT_SECRET=""

echo "[ip-tray] Credenciais provisionadas com sucesso."
```

---

## 7. Fallback para Desenvolvimento Local

Em ambiente de desenvolvimento (sem Keychain configurado), o app aceita
variáveis de ambiente como fallback com aviso de log:

```bash
export CONSULTA_CLIENT_ID="dev-client-id"
export CONSULTA_CLIENT_SECRET="dev-client-secret"
export CONSULTA_BASE_URL="https://staging.app.com"  # opcional
cargo tauri dev
```

**Atenção:** o fallback para variáveis de ambiente emite `WARN` nos logs.
Nunca use variáveis de ambiente em dispositivos de produção.

---

## 8. Troubleshooting

| Sintoma | Causa provável | Solução |
|---|---|---|
| `keyring read 'client_id': No entry found` | Não provisionado | Executar §2 |
| `keyring read 'client_secret': The user name or password is incorrect` | Credencial expirada/incorreta | Executar §4 |
| App exibe "Consulta API service disabled" nos logs | Keychain e env vars ausentes | Verificar §3 e §2 |
| macOS pede permissão a cada inicialização | Flag `-T` ausente no `add` | Re-provisionar com `-T "/Applications/ip-tray.app"` |
| Linux: `secret-tool: Cannot autolaunch D-Bus` | GNOME Keyring não iniciado | `eval $(gnome-keyring-daemon --start)` |
| Windows: `Access is denied` no `cmdkey` | Sem privilégio de admin | Executar PowerShell como administrador |

---

## 9. Evolução Futura: Backend Proxy

Para eliminar completamente o `client_secret` dos dispositivos (inclusive
da memória RAM), a próxima evolução de segurança é o **Backend Proxy**:

- Cada device recebe um `device_key` único (UUID) no Keychain
- O `client_secret` fica exclusivamente no servidor backend
- Um device comprometido: revogação instantânea do `device_key`

Consulte `docs/ADR/ADR-004-security-hardening.md` §Rejected Options para
mais detalhes sobre o Backend Proxy como evolução futura.
