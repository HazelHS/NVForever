# NVForever Code Mods 0.3 — Architecture & Pillar 1 (`coop-net`)

## 1. Overview & Versioning Policy

Code Mods `0.3` (`api = "0.3"`) extends NVForever's sandboxed WebAssembly Component Model platform (`0.1` + `0.2`) into multiplayer synchronization, custom rendering, worldbuilding, and developer tooling while keeping **100% binary and behavioral backward compatibility** with `0.1` and `0.2` mods.

- **Frozen Contracts:**
  - `schemas/codemod/wit/world.wit` (`nvforever:api@0.1.0`) is **frozen** (0 bytes changed).
  - `schemas/codemod/wit-v02/world.wit` (`nvforever:api@0.2.0`) is **frozen** (0 bytes changed).
  - `schemas/codemod/wit-v03/world.wit` (`nvforever:api@0.3.0`) includes `nvforever:api/code-mod-host-v02@0.2.0` / `code-mod-v02@0.2.0` and adds `0.3` interfaces cleanly. Its SDK mirror `crates/nvforever-codemod/wit-v03/world.wit` stays byte-identical.
- **Strict API Gating (Defense in Depth):**
  - Compiled `.wasm` components targeting `api = "0.1"` or `api = "0.2"` link against their dedicated frozen linkers (`linker` / `linker_v02`) and cannot import `0.3` interfaces.
  - Bundled script hosts (`luau_host.wasm` and `js_host.wasm`) target `code-mod-v03` and expose `0.2` modules only when `api >= "0.2"` and `0.3` modules (`coop_net` / `events_v03` in Luau, `nvforever.coopNet` / `nvforever.eventsV03` in QuickJS) strictly when `api == "0.3"`.
  - Every `0.3` host function re-checks `self.api >= ApiVersion::V03`, manifest capability approval, gameplay tier, and `!in_hook && !in_shutdown`.

## 2. Pillar 1 (`3A`): Co-op & Multiplayer Mod Sync (`coop-net` over `nvf-coop`)

### Capability & Manifest Digest
- **Permission token:** `net.sync` (requires `api = "0.3"`).
  - Approval label: `"Sync code-mod messages and state in co-op"`.
  - Unlocks `nvforever:api/coop-net@0.3.0`.
- **Events:** `nvforever:api/events-v03@0.3.0` is gated by the existing `events` capability (requires `api = "0.3"`).
- **Deterministic Package Digest:** `Package::package_digest()` computes a SHA-256 over `codemod.toml` and the sorted component/script payload bytes. Peers exchange `(mod_id, version, api, sha256)` in `ManifestHandshake` on lobby join and publish `ModSyncStatus` (`matching`, `missing`, `version-mismatch`) via `get-lobby-status()`.

### WIT `0.3.0` Surface (`coop-net` & `events-v03`)
- **Lobby & Channels:**
  - `get-lobby-status() -> lobby-status`
  - `send-to-peer(peer-id, channel, payload, reliable) -> result<_, error>`
  - `send-to-host(channel, payload, reliable) -> result<_, error>`
  - `broadcast(channel, payload, reliable) -> result<_, error>`
- **Host-Authoritative Replicated KV State:**
  - `set-replicated-state(table-key, entry-key, value) -> result<_, error>` *(host-authoritative; returns `denied` on non-host peers)*
  - `delete-replicated-state(table-key, entry-key) -> result<_, error>` *(host-authoritative)*
  - `get-replicated-state(table-key, entry-key) -> option<list<u8>>`
  - `list-replicated-keys(table-key) -> list<string>`
- **Host-Authoritative Replicated Entities:**
  - `register-replicated-entity(spec) -> result<owned-handle, error>` *(host-authoritative; tracked in `OwnedHandleRegistry` as `HandleKind::ReplicatedEntity`)*
  - `update-replicated-entity(handle, pos, rot, vel, meta) -> result<_, error>`
  - `remove-replicated-entity(handle) -> result<_, error>`
  - `get-replicated-entity(entity-key) -> option<replicated-entity-state>` *(authoritative on host, smoothly `lerp`/`slerp`-interpolated with bounded velocity extrapolation on clients)*
  - `list-replicated-entities() -> list<replicated-entity-state>`
- **Events (`events-v03`):**
  - `net-message`, `replicated-state-changed`, `replicated-entity-updated`, `peer-joined`, `peer-left`.
  - Mod-scoped events (`net-message`, `replicated-state-changed`, `replicated-entity-updated`) are strictly routed only to the matching `mod_id`.

### Security, DoS Budgets & Transport Integration (`nvf-coop`)
- **Wire framing (`engine/nvf-coop/src/codemod_net.rs`):**
  - Reliable items use reserved kind `CODEMOD_REL = 0x60` with bounded chunking/reassembly (`ChunkReassembler`, max 8 concurrent partial streams and 64 KiB buffered per peer) to carry messages up to `8192` bytes over `rel::ITEM_MAX` (1100 bytes).
  - Unreliable datagrams use `Msg::CodemodUnreliable` (wire tag `45`, max `1350` bytes) with dedicated `Guard` rate limiting (`Kind::CodemodUnreliable`).
  - **Zero vanilla disruption:** when no `net.sync` mods are loaded, zero `codemod_net` packets are ever sent.
- **Anti-spoofing & Host Authority:**
  - The host transport always stamps authoritative `sender_peer` from the authenticated peer ID, ignoring any guest-supplied sender field.
  - Guests cannot mutate replicated state or entities; both guest API calls (`denied`) and forged wire packets (`StateSet`/`StateDelete`/`EntityUpdate`/`EntityRemove`/`ModRetired` from non-host peers) are rejected.
- **Budgets & Cleanup:**
  - Reliable payload `<= 8192` B, unreliable `<= 1200` B, keys `<= 64` printable non-whitespace ASCII bytes, replicated state `<= 256` entries/mod (`<= 4096` B/value), replicated entities `<= 128`/mod (`meta <= 2048` B).
  - Per-mod token-bucket rate limiter (`<= 64` msgs/s, `<= 65_536` bytes/s) rejects floods cleanly without disconnecting vanilla co-op.
  - All mutations stage in `ScopeState` (rolling back on guest trap) and cleanly retire on `OwnerRetired` / reload / disconnect (broadcasting `ModRetired` so peers remove retired state and entities).
