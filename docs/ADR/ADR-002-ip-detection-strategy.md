# ADR-002 — IP Detection Strategy

**Date:** 2026-03-04
**Status:** Accepted
**Deciders:** Architecture team

---

## Context

Detecting the "active" local IP address of a machine is non-trivial because:

1. A machine can have **multiple network interfaces** (Wi-Fi, Ethernet, VPN, virtual adapters)
2. Interfaces can appear and disappear at runtime (VPN connect/disconnect, USB tethering)
3. There is no universal OS API that returns a single "primary" IP
4. The definition of "primary" differs per user expectation

Detection approaches evaluated:

| Approach | Pros | Cons |
|----------|------|------|
| `getifaddrs` / `GetAdaptersAddresses` | Comprehensive, no network traffic | Returns all interfaces, must filter |
| UDP socket connect trick (`0.0.0.0:0` → `8.8.8.8:53`) | Returns routing-preferred address | Requires outbound socket; may be blocked by firewall |
| HTTP call to external service | Returns public IP | Network required; privacy concern |
| `local-ip-address` crate | Thin wrapper over OS APIs | Additional dependency |

---

## Decision

Use **`local_ip_address::list_afinet_netifas()`** to enumerate all interfaces, then apply a filtering and sorting pipeline inside `LocalNetworkRepository`.

---

## Filtering Pipeline

```
All interfaces
  │
  ├─ exclude: loopback (127.x / ::1)
  ├─ exclude: common virtual interfaces (docker*, br-*, veth*, virbr*, lo*)
  │
  └─ sort by:
       1. Private IPv4 first (10.x, 172.16-31.x, 192.168.x) — descending
       2. Interface name — ascending (stable order)
```

The first element after sorting is exposed as the "primary" IP.

---

## Rationale

- **`list_afinet_netifas()`** is preferred over a single `local_ip()` call because it gives us the full list to display in the menu (showing all active interfaces, not just the primary)
- The virtual interface exclusion list covers the most common development environments (Docker, Kubernetes, libvirt) without requiring user configuration
- Sorting private IPv4 first matches the vast majority of home/office network topologies where the primary interface is on a RFC-1918 subnet
- The strategy is O(n) where n = number of interfaces; imperceptible on any real hardware

---

## Consequences

- **Positive:** Works offline, no external requests, fast, deterministic
- **Negative:** Heuristic-based; a machine with unusual interface naming may show a VPN address before the LAN address
- **Future extension:** A user-configurable interface allowlist/blocklist can be added to `LocalNetworkRepository` without changing any other layer (open/closed principle)
