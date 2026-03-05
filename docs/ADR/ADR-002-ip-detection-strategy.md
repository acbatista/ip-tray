# ADR-002 — Estratégia de Detecção de IP

**Data:** 2026-03-04
**Status:** Aceito
**Decisores:** Time de Arquitetura

---

## Contexto

Detectar o endereço IP local "ativo" de uma máquina não é trivial porque:

1. Uma máquina pode ter **múltiplas interfaces de rede** (Wi-Fi, Ethernet, VPN, adaptadores virtuais)
2. Interfaces podem aparecer e desaparecer em runtime (conectar/desconectar VPN, tethering USB)
3. Não existe uma API universal do SO que retorne um único IP "primário"
4. A definição de "primário" varia conforme a expectativa do usuário

Abordagens de detecção avaliadas:

| Abordagem | Prós | Contras |
|-----------|------|---------|
| `getifaddrs` / `GetAdaptersAddresses` | Abrangente, sem tráfego de rede | Retorna todas as interfaces; deve filtrar |
| Trick de socket UDP (`0.0.0.0:0` → `8.8.8.8:53`) | Retorna endereço preferido pelo roteamento | Requer socket de saída; pode ser bloqueado por firewall |
| Chamada HTTP a serviço externo | Retorna IP público | Requer rede; preocupação com privacidade |
| Crate `local-ip-address` | Wrapper fino sobre APIs do SO | Dependência adicional |

---

## Decisão

Usar **`local_ip_address::list_afinet_netifas()`** para enumerar todas as
interfaces, depois aplicar um pipeline de filtragem e ordenação dentro do
`LocalNetworkRepository`.

---

## Pipeline de Filtragem

```
Todas as interfaces
  │
  ├─ excluir: loopback (127.x / ::1)
  ├─ excluir: interfaces virtuais comuns (docker*, br-*, veth*, virbr*, lo*)
  │
  └─ ordenar por:
       1. IPv4 privado primeiro (10.x, 172.16-31.x, 192.168.x) — decrescente
       2. Nome da interface — crescente (ordem estável)
```

O primeiro elemento após a ordenação é exposto como o IP "primário".

---

## Justificativa

- **`list_afinet_netifas()`** é preferível a uma única chamada `local_ip()` pois
  fornece a lista completa para exibir no menu (mostrando todas as interfaces ativas,
  não apenas a primária)
- A lista de exclusão de interfaces virtuais cobre os ambientes de desenvolvimento
  mais comuns (Docker, Kubernetes, libvirt) sem exigir configuração do usuário
- Ordenar IPv4 privado primeiro corresponde à grande maioria das topologias de
  rede doméstica/escritório onde a interface primária está numa subnet RFC-1918
- A estratégia é O(n) onde n = número de interfaces; imperceptível em qualquer
  hardware real

---

## Consequências

- **Positivo:** Funciona offline, sem requisições externas, rápido, determinístico
- **Negativo:** Baseado em heurística; uma máquina com nomenclatura incomum de
  interfaces pode exibir endereço VPN antes do endereço LAN
- **Extensão futura:** Uma allowlist/blocklist de interfaces configurável pelo usuário
  pode ser adicionada ao `LocalNetworkRepository` sem alterar nenhuma outra camada
  (princípio aberto/fechado)
