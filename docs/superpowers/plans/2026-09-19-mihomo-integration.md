# Mihomo Integration Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Deliver an honest Xray / AWG / Mihomo choice for Nimbo 1.3.0-beta.1, preserving complete Mihomo profiles, groups, providers and categorized server display on Android, iOS and desktop.

**Architecture:** Persist the original configuration as the authority, alongside a declared graph for inspection and a separate runtime snapshot for display. Mihomo owns parsing and execution; a Nimbo strict inspection layer rejects unsupported or ignored semantics before activation. Native platform adapters share a versioned contract, while each platform owns its tunnel lifecycle.

**Tech Stack:** Existing Kotlin Multiplatform, kotlinx.serialization and kotlin.test for this bounded delivery; proposed pinned Mihomo Go module, combined mobile Go bridge, Swift NetworkExtension, Android VpnService and Rust/Tauri desktop adapters for subsequent work.

---

## Delivery boundary and status

Research date: 2026-09-19. Android/KMP root is `C:/Users/Danila/AndroidStudioProjects/Nimbo` (R). Desktop root is `C:/Users/Danila/Desktop/nimbo-app-main` (D). All paths below are relative to the explicitly named root. Both directories lack Git metadata: there are no commits or worktrees for this delivery.

This parallel task creates only this plan, `R/shared/src/commonMain/kotlin/com/danila/nimbo/shared/mihomo/` and its corresponding `commonTest` package. Existing UI, Gradle, Android, iOS and desktop source files are untouched. No dependencies were added; no Mihomo binary was downloaded, executed or built. Proposed native changes below belong to later tasks coordinated with the main worker. Ask the main worker before adding any dependency or changing the shared build graph.

The delivered code is a **projection model and preflight**, not a YAML parser, native bridge, core installer or runnable-profile validator. Its only successful decision is `REQUIRES_NATIVE_VALIDATION`. This milestone alone does not deliver full Mihomo support or justify enabling a core picker.

## Verified upstream identity and pin

The GitHub rendered repository page previously returned unrelated Python/Honkai content. That page is not evidence for this plan. Research used the official documentation, immutable raw source, Git remote refs, and the official Go proxy/checksum service. The unauthenticated GitHub releases API returned a rate-limit error; do not claim the release API was verified.

Candidate pin (verified, not yet vendored):

```text
module:       github.com/metacubex/mihomo
tag:          v1.19.31
commit:       ab405bad5beeeac8b003bb01f60f134f6df54471
module time:  2026-09-14T11:59:30Z
go directive: 1.20
module sum:   h1:gqtGzDf8DtNCj8gGE5XSgGeF2j40ZUBB0nlwiSyxg5g=
go.mod sum:   h1:LrKKxtHjjlgYjYiTrYyvI8bOWwHW0HUH0c1LXlf3Kcg=
```

The lowercase module name matters. `go 1.20` is the module directive, not proof that the combined app builds with Go 1.20. The existing iOS bridge pins Go **1.27.1** and LibXray **v26.9.9**, commit `50b95979f5db551bd273165cf469e5daaf791341`; keep that build toolchain until a tested combined lock replaces it.

Primary references:

| Evidence | Exact source |
| --- | --- |
| Module name, dependencies, replacement | [Pinned go.mod](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/go.mod) |
| Version/time/origin/commit | [Go proxy version metadata](https://proxy.golang.org/github.com/metacubex/mihomo/@v/v1.19.31.info) |
| Module and go.mod checksums | [Go checksum record](https://sum.golang.org/lookup/github.com/metacubex/mihomo@v1.19.31) |
| License and downstream naming statement | [Pinned README](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/README.md), [GPL text](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/LICENSE) |
| Shipped platform build matrix and build flags | [Pinned build workflow](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/.github/workflows/build.yml) |

Repeatable read-only checks, from either root:

```powershell
git ls-remote --tags https://github.com/MetaCubeX/mihomo.git refs/tags/v1.19.31
Invoke-RestMethod 'https://proxy.golang.org/github.com/metacubex/mihomo/@v/v1.19.31.info'
(Invoke-WebRequest 'https://sum.golang.org/lookup/github.com/metacubex/mihomo@v1.19.31').Content
```

Expected tag and origin hash are the commit above. These are module checksums, **not** SHA-256 hashes of a GitHub source tarball or release executable. A release builder must separately record and verify source archive and output artifact hashes. No unverified downloaded binary may be used as a test shortcut.

### License and vendoring release gate

The pinned README declares GPL-3.0 and the LICENSE contains GPL v3. Do not infer an “or later” grant merely from the example notice at the end of the generic GPL text. Retain upstream notices and full license text; inventory transitive dependency licenses; record modifications, source pins, toolchain, build tags and platform outputs. Distributing a covered binary requires the corresponding source and applicable build/install materials under the GPL's distribution conditions. Review the combined linked product's obligations before redistribution; a subprocess boundary does not by itself settle licensing. The source package must include Nimbo's applicable bridge changes, dependency locks and reproduction scripts. Review applicable installation-information requirements and distribution-channel terms. The README also states a restriction on downstream project names containing “mihomo”; keep the product named Nimbo and retain the upstream statement for release review. These are release obligations to resolve, not evidence that a particular app-store distribution has been cleared.

## Existing platform contracts and required separation

| Platform | Inspected files | Consequence |
| --- | --- | --- |
| Shared | `R/shared/src/commonMain/kotlin/com/danila/nimbo/shared/subscription/SubscriptionModels.kt`, `SubscriptionPayloadParser.kt`, `SubscriptionPayloadBridge.kt` | `NormalizedSubscription.servers` is flat. Parser handles share links/base64 and native Xray JSON; it cannot represent a complete Mihomo profile. Retain it for existing imports and introduce a separate profile kind. |
| Android | `R/app/src/main/java/com/danila/nimbo/model/Server.kt`, `network/LinkParser.kt`, `network/SubscriptionManager.kt`, `vpn/MyVpnService.kt`, `vpn/XrayManager.kt` | A selected `Server` and Xray runtime cannot stand in for a Mihomo policy graph. Add profile-level dispatch later; do not translate a Mihomo node into the current `Server` and discard the surrounding document. |
| iOS | `R/iosApp/Nimbo/NimboSubscriptionRepository.swift`, `NimboSubscriptionImporter.swift` | Import currently expects a nonempty server list; AWG INI has a separate native branch, otherwise it uses the KMP parser. Provider-only Mihomo profiles must bypass the flat-list/nonempty-server requirement and store their complete source. |
| iOS runtime | `R/iosApp/GoBridge/README.md`, `go.mod`, `R/iosApp/PacketTunnel/LibXrayBridge.swift`, `AmneziaWGBridge.swift`, `PacketTunnelProvider.swift`, `PacketTunnelNetwork.swift` | Xray and AWG already share a single Go c-archive. AWG currently uses an authenticated loopback SOCKS adapter while Xray owns the TUN. A Mihomo mode must have one TUN reader and explicit lifecycle ownership. |
| Desktop | `D/crates/subscription/src/model.rs`, `parser/aggregate.rs` | Rust models have `Subscription.servers: Vec<Server>` and a protocol enum. `ClashYaml` is detected by a `proxies:` marker and explicitly rejected. This misses provider-only documents and is not a usable Mihomo importer. |
| Desktop runtime/UI | `D/apps/service/src/`, `D/apps/ui/src-tauri/src/`, `D/apps/ui/src/pages/Subscriptions.tsx` | Rust/Tauri does not execute the KMP desktop target. Mirror a versioned wire contract and cross-language fixtures; passing KMP JVM tests does not wire desktop support. |

Store core preference separately from protocol. Full Xray JSON requires Xray; full AWG INI requires the AWG adapter; full Mihomo YAML requires Mihomo. A `vless` label does not establish equivalence of Xray and Mihomo options. Do not promise automatic conversion of XHTTP, Reality, AWG extensions, routing, TLS or DNS between cores. Future share-link conversion needs explicit per-feature tests and lossless outcomes.

## Configuration, graph and runtime semantics

Authoritative pinned sources: [config parser](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/config/config.go), [group parser](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/adapter/outboundgroup/parser.go), [provider parser](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/adapter/provider/parser.go), [provider implementation](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/adapter/provider/provider.go). Human-readable references: [group fields](https://wiki.metacubex.one/en/config/proxy-groups/), [provider fields](https://wiki.metacubex.one/en/config/proxy-providers/). When rolling documentation differs, test the pin.

- Preserve exact UTF-8 source, including comments, anchors, ordering, rules, rule providers, DNS, sniffing, listeners, TLS, provider overrides and unknown fields. Reject invalid encoding or retain original bytes outside this text model. The projection is never a serializer back to YAML.
- Names are exact and case-sensitive. Explicit proxies and groups share a namespace. Built-in policies `DIRECT`, `REJECT`, `REJECT-DROP`, `COMPATIBLE`, `PASS`, `PASS-RULE` may be referenced but cannot be redeclared. `GLOBAL` is different: upstream permits an explicitly configured group and otherwise synthesizes it after parsing declared groups. Do not treat an undeclared `GLOBAL` as an ordinary static group member.
- `proxies` references named proxies or groups. `use` references providers, whose contents are not top-level proxy declarations. A provider name is not a proxy name. Providers have `http`, `file`, or `inline` type; `default` is reserved. Upstream also creates internal compatible providers for static groups; those runtime implementation details are not declared providers in the shared model. Advanced references to synthetic providers need native inspection, not invented declarations.
- Group types in this pin are `select`, `url-test`, `fallback`, `load-balance`. `relay` is explicitly rejected even though a relay page remains in the docs navigation. Retain unsupported type strings and reject activation; do not replace relay with select.
- `include-all` enables both all-proxy and all-provider inclusion. `include-all-providers` replaces `use`; ignored `use` entries must still survive source preservation. Included proxies do not include other groups. Preserve `filter`, `exclude-filter`, `exclude-type`, provider filters/overrides, group order and member order. Do not evaluate regexp2 expressions with Kotlin/Rust regex engines or pre-expand membership into a fixed server list.
- `include-all-proxies` can use the empty fallback when filtering leaves no static proxies/providers. An empty group with only `include-all-providers` and no declared providers has no source. `empty-fallback` resolves to an outbound/built-in policy, not a group; omitted/empty means `COMPATIBLE` in the pin.
- Provider memberships refresh independently. Provider health checks, group health checks, interval, lazy, timeout, expected status, tolerance, default-selected and balancing strategy remain native concerns. Do not infer that group health checking and provider health checking are interchangeable from the UI's single “ping” action.
- Apply strict inspection to provider payloads on every refresh, not only the root profile. The pinned provider parser skips some malformed/missing names and duplicate names, as well as intentionally filtered nodes. Distinguish requested filtering from invalid data loss; reject an invalid refresh atomically and retain the last valid provider snapshot/source. A parsed root profile is not sufficient evidence that later provider contents are lossless.
- Imported unknown fields survive storage but cannot silently acquire a “supported” status. `config.UnmarshalRawConfig` uses ordinary YAML unmarshalling; native parse success alone does not prove every field was consumed. The strict bridge must inspect YAML nodes, reject unknown/ignored operational fields at their actual paths, and enumerate intentional app-owned overlays. Specifically test group `routing-mark`, `interface-name`, and `dialer-proxy`, which this pin logs as removed/not allowed rather than implementing them there.

### Delivered pure API

Files created:

1. `R/shared/src/commonMain/kotlin/com/danila/nimbo/shared/mihomo/MihomoModels.kt`: serializable original document and optional declared proxy/group/provider projection; raw type strings preserve unknown values.
2. `R/shared/src/commonMain/kotlin/com/danila/nimbo/shared/mihomo/MihomoGraphValidator.kt`: named-reference checks, built-in names, duplicate/collision checks, supported group/provider kinds, fallback checks and iterative cycle detection.
3. `R/shared/src/commonMain/kotlin/com/danila/nimbo/shared/mihomo/CoreCompatibility.kt`: native format/core mapping and whole-document preflight. Rejections return the unchanged document; the non-rejected state still requires native validation.
4. `R/shared/src/commonTest/kotlin/com/danila/nimbo/shared/mihomo/MihomoGraphValidatorTest.kt`.
5. `R/shared/src/commonTest/kotlin/com/danila/nimbo/shared/mihomo/CoreCompatibilityTest.kt`.

Usage of the implemented API:

```kotlin
fun preflightImportedMihomo(
    source: String,
    inspectedGraph: MihomoGraph?,
): MihomoPreflightResult = MihomoPreflight.inspect(
    MihomoDocument(originalText = source, graph = inspectedGraph),
    NimboCore.MIHOMO,
)
```

The host displays issues for `REJECTED` and requests native validation for `REQUIRES_NATIVE_VALIDATION`; neither decision directly permits connect. Serialize through the existing kotlinx.serialization dependency if storing these models. This Kotlin representation is not yet a frozen cross-platform ABI. Native inspection must bind metadata to the exact source digest; callers must not pair a new source with an old projection. Read-only Kotlin lists are not deep immutable snapshots: copy/deserialize at the platform boundary, and do not mutate supplied collections after validation.

Scope limits: the graph validator does not validate proxy protocol options, YAML syntax, dialer-proxy cycles, rule references, rule-provider bodies, regular expressions, provider payloads or dynamic expansions. It detects definite declared-graph problems, including a direct static group/provider name collision; conditional collisions after filter expansion remain native validation work. A `use` reference to a potentially synthesized static-group provider is deferred to native validation of parsing order and actual provider availability; no declaration is invented. Unknown proxy types intentionally remain unapproved rather than being guessed compatible. `unsupportedFeatures` is an input from the future inspector, not a claim this package discovers unsupported YAML fields.

## Native execution and control contract

### Embedded API and lifecycle

Pinned source exposes Go packages, not a ready-made stable Android AAR/iOS XCFramework API: [hub](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/hub/hub.go), [executor](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/hub/executor/executor.go), [controller server](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/hub/route/server.go).

`config.UnmarshalRawConfig([]byte)` decodes raw options; `config.Parse([]byte)` and `executor.ParseWithBytes` produce a runtime config. `hub.Parse(bytes, options...)` **also applies** it. `hub.ApplyConfig` configures the controller and executor; `executor.ApplyConfig` alone does not configure the controller. `executor.Shutdown` cleans listeners/TProxy and stores fake-IP state, but is not evidence that every controller, provider goroutine and global is reset for repeated embedding. Audit and test complete teardown. Do not use `hub.Parse` as an import-only parser, or assume `config.Parse` is free of global/filesystem/network side effects.

Proposed Nimbo-owned bridge contract (future exports, not upstream symbols):

```c
char *NimboMihomoInvoke(const char *request_json);
void CGoFree(char *response_json); /* existing combined LibXray ownership convention */
```

The invoke envelope has `api: 1`, `operation`, `requestId`, `profileId`, `sourceDigest`, `generation`, and `payload`. Successful responses echo identity/generation; errors contain a fixed code plus field paths, never whole configs/keys/provider URLs. Export version/core commit/capabilities separately from activation status. Free every returned string with the same combined bridge allocator. JVM adapters may expose equivalent gomobile/JNI methods; Rust desktop may use IPC to a pinned helper instead of C ABI.

| Operation | Required behavior |
| --- | --- |
| inspect | Decode and strictly inspect the complete YAML in a bounded context, return projection, field issues and source digest. No listeners/TUN, no automatic provider fetch, no modification of the active core. Unknown operational semantics block activation. |
| validate | Run full pinned native validation in an isolated/stopped runtime after strict inspection; report asset/provider prerequisites and platform constraints. Do not mutate an active core under the guise of validation. |
| start | Accept exact source plus explicit app-owned overlay and already-created tunnel handle. Under one lifecycle lock, verify digest/pin, stop previous owner, apply native config, verify controller/TUN readiness and return a fresh generation. Never report connected before readiness. |
| snapshot | Return actual proxies, groups and provider state tagged with generation. Keep config declarations and runtime members distinct. |
| select | Validate current group/member against the runtime and route to the controller; return/read back actual current selection. Reject stale generations. |
| refreshProvider / healthcheck | Target a specific provider or group. Preserve last valid provider data during failed refresh and expose a stale/error state. |
| stop | Idempotently terminate listeners, traffic, DNS, providers/timers and controller, close only owned descriptors, clear callbacks and invalidate generation. Prove restart and core switching. |

The app overlay is an explicit, reviewable runtime delta: TUN descriptor/interface/stack, app-owned routes and DNS coordination, controller endpoint/secret, safe data/cache paths and listener exposure policy. Store the original separately. Reject conflicting user requirements that the platform cannot honor instead of quietly replacing arbitrary config. On failure restore the previous profile/core or remain disconnected with an explicit error; never retain a false connected state.

### Controller REST semantics

Use [official API docs](https://wiki.metacubex.one/en/api/) with pinned [proxy routes](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/hub/route/proxies.go), [group routes](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/hub/route/groups.go), [provider routes](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/hub/route/provider.go), and [config routes](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/hub/route/configs.go).

| Endpoint | Contract for Nimbo |
| --- | --- |
| `GET /version` | Confirm running pin/capabilities after start; a saved preference is not this evidence. |
| `GET /proxies`, `GET /proxies/{name}` | Proxy/group state, histories, actual membership and current choice where provided. |
| `GET /group`, `GET /group/{name}` | Group-specific runtime data for category rows. Preserve actual type and auto/manual behavior. |
| `PUT /proxies/{group}` with `{"name":"member"}` | Select through upstream `SelectAble.Set`, not just a UI update. The pin checks the interface, not only a `select` type string. Read back state; expose force/auto actions only after testing each group implementation. |
| `DELETE /proxies/{group}` | Clears forced selection for applicable non-selector groups; do not expose as “delete group”. |
| `GET /proxies/{name}/delay` | Delay query with URL, timeout and expected status. Failed/unavailable is not zero milliseconds. |
| `GET /group/{name}/delay` | Group delay check; pinned handler may clear forced selection on non-selector groups. It is not a side-effect-free observation. |
| `GET /providers/proxies`, `GET /providers/proxies/{name}` | Provider state and resolved proxy list, separately keyed by provider. |
| `PUT /providers/proxies/{name}` | Refresh provider, followed by snapshot readback. |
| `GET /providers/proxies/{name}/healthcheck` | Provider health check; separate action from refresh. |
| `GET /providers/rules`, `PUT /providers/rules/{name}` | Rule-provider status/update; do not present rule sets as connectable servers. |
| `GET /configs`, `PUT /configs` | Runtime summary/reload, not lossless source export. All reloads must pass the Nimbo strict gate. |

Percent-encode each path segment, including names with spaces, Unicode, slash, `%`, `?`, or `#`. Local controller access needs an unpredictable per-session bearer secret or protected local IPC, explicit endpoint ownership and no imported LAN exposure. Mobile can dispatch approved operations within the native wrapper rather than opening TCP. The bridge does not expose arbitrary debug/upgrade/restart/file-path operations to UI callers. Do not log source text or credentials.

## Platform work and feasibility gates

### Shared Go runtime and module graph

Nimbo's design requirement is **one linked Go runtime per native binary**. The existing Apple bridge already follows this by compiling LibXray and AWG together; add Mihomo to that same Go main/archive rather than a second gomobile framework. Multiple independently linked Go runtimes are a known integration risk, not a supported architecture to assume works; see the Go project's [multiple c-shared runtime issue](https://github.com/golang/go/issues/65050) and [mobile binding guidance](https://go.dev/wiki/Mobile). Separate desktop processes may each own a runtime. Android can use a combined bridge, or explicit separate service processes if validated; merely loading a second AAR in the same process does not establish isolation.

Important dependency gate: Mihomo's pinned go.mod replaces `google.golang.org/protobuf` with `github.com/metacubex/protobuf-go v0.0.0-20260306035419-7ceee0674686`. The existing Apple main module requires upstream protobuf `v1.36.12`. Dependency-module replacements do not propagate to the main module ([Go module reference](https://go.dev/ref/mod#go-mod-file-replace)). A new `require` line alone does not reproduce Mihomo's tested graph. The owner must reconcile the replacement/version/API choice and run LibXray, AWG and Mihomo tests against the same final lock. Also inspect gVisor, QUIC, sing, crypto, and global initialization interactions. Do not use `go get ...@latest` or arbitrarily upgrade the existing native graph.

### Android

Future touch points: `R/app/src/main/java/com/danila/nimbo/vpn/MyVpnService.kt`, new `vpn/MihomoManager.kt`, existing native build/release scripts, later profile import/storage and UI adapters. `VpnService.Builder.establish()` supplies the TUN descriptor; define duplicate/close ownership across ParcelFileDescriptor/JNI/Go and do not allow Xray and Mihomo to read it simultaneously. The app owns routes, DNS, MTU, underlying-network changes and service cancellation. Install an outbound socket protection callback before network activity, including provider downloads, DNS and health checks, and propagate failure instead of routing encrypted sockets back into the VPN.

Primary APIs: [Android VpnService](https://developer.android.com/reference/android/net/VpnService), pinned Mihomo [socket hook](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/component/dialer/socket_hook.go), [dialer integration](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/component/dialer/dialer.go), [TUN options](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/listener/config/tun.go), [TUN listener](https://raw.githubusercontent.com/MetaCubeX/mihomo/ab405bad5beeeac8b003bb01f60f134f6df54471/listener/sing_tun/server.go). `dialer.DefaultSocketHook` receives a `syscall.RawConn`; safely bridge its descriptor to `VpnService.protect`. A hook existing upstream is not proof every bundled protocol/download path uses it: verify on device. Disable native auto-route/auto-redirect where the VPN service owns routing. Gate readiness on actual ABI build, start/stop, TCP/UDP/DNS and network-change tests.

### iOS

Future touch points: `R/iosApp/GoBridge/go.mod`, `go.sum`, new `mihomo.go` beside the existing cgo exports, `R/scripts/ci/prepare-libxray-apple.sh`, new `R/iosApp/PacketTunnel/MihomoBridge.swift`, `PacketTunnelProvider.swift`, `PacketTunnelNetwork.swift`, and importer/storage files identified above. These are all outside this parallel task's edit scope.

Use the existing single `go build -buildmode=c-archive ./cgo_bridge` per architecture and package its XCFramework slices. Preserve `CGoInvoke`/`CGoFree` and AWG exports while adding the versioned Mihomo contract. Match current app deployment target and actual device/simulator architectures; Go compilation alone does not prove Swift/C linkage or a functioning NetworkExtension.

`com.apple.developer.networking.networkextension` with `packet-tunnel-provider` is already in `R/iosApp/PacketTunnel/PacketTunnel.entitlements`; the signed extension/provisioning must actually grant it. Apple documents `NEPacketTunnelProvider`, `setTunnelNetworkSettings`, and packet flow, **not a public raw TUN descriptor property** ([provider](https://developer.apple.com/documentation/networkextension/nepackettunnelprovider), [packet flow](https://developer.apple.com/documentation/networkextension/nepackettunnelflow)). The existing `PacketTunnelNetwork.utunDescriptorInfo()` scans process descriptors with `getsockopt`. Reusing that mechanism needs device validation of identity/lifetime; do not describe it as an Apple-guaranteed API. A packetFlow adapter is an alternative requiring real packet I/O implementation, not a stub.

After network settings succeed, obtain/duplicate the appropriate descriptor under an explicit ownership contract, supply Mihomo's `file-descriptor` and actual utun interface name, and suppress conflicting native route management. Verify stack availability/build tags, utun framing, IPv4/IPv6, DNS and MTU. Only one engine owns the reader. Preserve outbound physical-network reachability when provider fetches or health checks run. Test extension memory pressure, provider reloads, sleep/wake, Wi-Fi/cellular transitions, cancellation and switch-back to Xray/AWG. An unsigned IPA or model test does not establish entitlement or device support.

### Desktop: Windows, Linux and macOS

Preferred initial architecture is a verified, bundled Mihomo helper process, supervised by the existing Rust service/Tauri backend with protected controller IPC. This keeps the Go runtime out of a Rust process already managing other cores. Future files: `D/apps/ui/src-tauri/src/mihomo_runtime.rs`, service platform adapters under `D/apps/service/src/`, `D/crates/subscription/src/model.rs`, `parser/aggregate.rs`, and later category UI under `D/apps/ui/src/`. Introduce a separate stored profile kind; do not add Mihomo as a single `Protocol` variant pretending to be a server.

Verify Windows TUN driver/package and service permissions, Linux TUN/routing privileges, and macOS signed helper/network privileges for the actual packaging targets. Prove route/DNS restoration after normal exit, forced helper death and failed core switches. Only one supervisor may own system routes at a time. Pin each executable's source/toolchain/hash/signature and reject unexpected artifacts. KMP `desktopTest` is only shared Kotlin verification; Rust schemas, controller client and installed desktop binaries need their own tests.

## Category display contract for all platforms

Categories describe policy groups and provider membership, not only geolocation labels. Keep four concepts distinct: profile, configured group, provider and concrete proxy. A server may appear in multiple groups without duplicated credentials or lost provider provenance.

Use stable keys based on profile identity plus entity kind/name, and provider name plus proxy name for provider members. The category projection combines original configured group order with runtime `all`/`now`/type/health data. User-configured groups, runtime `GLOBAL`, built-in actions and provider rows remain distinguishable. Respect group `hidden`/`icon` metadata in the future inspector/UI model; show configured groups with loading/empty/stale/error state even when providers are unresolved. A flat “all servers” view can be supplementary, not the stored profile model.

Clicking a profile chooses an engine/profile; clicking a member chooses within a particular runtime group. Auto URL-test, fallback and balancing behavior must be visible. `DIRECT`/`REJECT` are actions, not invented remote hosts. An expired/failed provider update keeps last valid data marked stale and does not rewrite the source to today's members. Selection changes, delays and refreshes update only the current runtime generation, with confirmed response/readback. Restart/export preserves the full profile and native selection state as appropriate, not a synthesized one-node YAML.

## Execution work packages

The dependency order is strict: source/license and build feasibility, native inspection, runtime lifecycle, platform import/storage, controller/category UI, then release claims. Each native package needs its own reviewed implementation diff; this feasibility plan deliberately does not invent untested native implementations. The workflow skills named in the header are not installed in this session; their absence does not block this authorized bounded delivery.

### Task 1: Pure shared model/preflight — delivered

- [x] Add only the five new Kotlin files listed above, using current serialization/test dependencies.
- [x] Test self/multi-group cycles, shared children and a 10,000-group chain; missing references; duplicate/reserved names; custom GLOBAL; http/file/inline providers; include-all/use precedence; dynamic filters; empty fallback; removed/unknown types.
- [x] Test the complete native core/format matrix and rejected-document preservation, including Unicode BOM, CRLF, YAML anchors, rule-provider/DNS/rules/unknown text and JSON round-trip.
- [x] Run from R: `./gradlew.bat :shared:desktopTest --tests 'com.danila.nimbo.shared.mihomo.*' --offline --console=plain`. Final result: **BUILD SUCCESSFUL**, 18 focused tests passed (13 graph tests, 5 compatibility/preservation tests), including synthetic-provider deferral. Existing Android-host-test-disabled and unrelated UI deprecation warnings remain.

### Task 2: Native dependency and license feasibility — required before any UI promise

Owner: main/native build worker. Future artifacts: `R/iosApp/GoBridge/go.mod`, `go.sum`, source/release manifests in the existing native release tooling, new native tests alongside bridge sources; corresponding desktop helper manifest in D.

- [ ] Verify the exact tag/commit/checksum above before fetching source; obtain source-only archives with separately recorded SHA-256, preserve notices and dependency license inventory.
- [ ] Present the combined module graph/replacement changes to main before adding dependencies. Pin the Go toolchain and gVisor build tags; resolve protobuf fork compatibility against all existing cores.
- [ ] Compile one combined host C library and each mobile ABI. Run version/allocator/start-stop regression tests for existing LibXray/AWG plus Mihomo; inspect resulting symbols/link maps for a single runtime per linked binary. On Apple use the existing `bash scripts/ci/prepare-libxray-apple.sh` after its reviewed extension.
- [ ] Produce a source/license/reproduction package and actual binary hash manifest. If the merged build fails, leave Mihomo unavailable and report the concrete module/link failure; do not relax the UI gate.

### Task 3: Strict inspector and versioned bridge — source stays authoritative

Owner: Go/native worker. Future files: `R/iosApp/GoBridge/mihomo.go`, `mihomo_test.go`, platform wrapper declarations and the versioned contract fixtures in their test packages.

- [ ] Freeze the invoke operation table above and error codes `UNSUPPORTED_FIELD`, `UNSUPPORTED_CORE`, `INVALID_GRAPH`, `NATIVE_VALIDATION_FAILED`, `CORE_UNAVAILABLE`, `STALE_GENERATION`, `TUN_SETUP_FAILED`, `PROVIDER_UPDATE_FAILED` with exact source paths and no raw credential output.
- [ ] Build a YAML-node inspector using the pinned Go dependency graph; retain original bytes and emit the declared graph, hidden/icon metadata, unsupported/ignored fields and source digest. Reject duplicate mapping keys, excessive document/alias nesting, unknown operational keys and ambiguous format detection without falling back to extracting links.
- [ ] Add the following native fixture verbatim, backed by an in-process HTTP test server returning `proxies: [{name: remote, type: direct}]`; substitute the test server's bound loopback URL in memory. Inspect without fetching, then start/fetch/update via the native test harness.

```yaml
proxies:
  - {name: local, type: direct}
proxy-providers:
  feed:
    type: http
    url: http://127.0.0.1:18080/proxies.yaml
    path: ./providers/feed.yaml
    interval: 3600
    health-check: {enable: false, url: http://127.0.0.1:18080/health}
proxy-groups:
  - name: Auto
    type: url-test
    use: [feed]
    url: http://127.0.0.1:18080/health
    interval: 300
    lazy: true
  - name: Main
    type: select
    proxies: [Auto, local, DIRECT, REJECT]
dns: {enable: false}
rules:
  - MATCH,Main
```

- [ ] Derive native rejection cases by changing Main's type to `relay`, adding `unknown-option: true`, adding removed group `routing-mark: 42`, making Main reference itself, deleting `feed`, and setting `empty-fallback: Auto`. Assert field errors and identical exported source after each failure.
- [ ] Run new Go tests against the final combined graph with `go test ./...` in the build staging module. Expected: passing inspection/lifecycle tests plus existing core regressions, without public provider traffic. Capture the native pin and source digest in every result.

### Task 4: Mobile tunnel ownership and desktop supervision

Owner: platform workers. Future files are the Android/iOS/desktop touch points above; do not concurrently edit them with the redesign worker.

- [ ] Implement the agreed bridge/lifecycle state machine in the existing service/provider, with a single TUN owner, serialized start/stop, generation cancellation and descriptor ownership. For desktop implement the helper supervisor and controller authentication.
- [ ] Execute start/start rejection, stop/stop success, start-after-stop, cancel-during-start, switch Xray→Mihomo→AWG→Xray, process failure and recovery tests. Assert that an old completion cannot stop or report connected for a newer generation.
- [ ] On Android verify protection for TCP, UDP, DNS, provider fetch and health checks using routed device traffic. On iOS compile/link Swift against the sole archive and test signed packet-tunnel entitlement/TUN on device. On each desktop OS verify route/DNS cleanup after killing the helper.
- [ ] Record platform readiness separately. Only verified platform builds advertise Mihomo as available; unavailable platforms retain an explicit reason. No success inferred from another platform's build.

### Task 5: Import/storage and categories without flattening

Owner: platform data/UI workers after runtime readiness. Future files: existing import/models in the platform inventory; new category adapters in `R/shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/` and `D/apps/ui/src/` in a separately coordinated task.

- [ ] Introduce a persisted full-document profile kind with source digest/revision and separate selected core. Dispatch it before the old share-link extractor, including provider-only YAML and JSON-shaped YAML documents. Keep legacy imports unchanged through migration tests.
- [ ] Feed the new graph preflight from the strict native inspection response. Preserve rejected documents for correction/export; report every unsupported semantic instead of a partial list of compatible servers. Persist selection per profile/group, never as a replacement source document.
- [ ] Wire the controller table to category rows and test nested groups, multiple memberships, provider refresh adding/removing nodes, Unicode/slash-containing names, hidden/icon metadata, auto groups, builtin actions and stale generations. Read back selection state after PUT.
- [ ] Prove shared Kotlin, Swift and Rust decoding using the same fixtures and explicit wire-version rejection. Test provider-only profiles with zero static servers. Compare exported UTF-8 source byte-for-byte before/after refresh, core changes and relaunch.

### Task 6: 1.3.0-beta.1 release acceptance

- [ ] Record the actual embedded/helper version and hash in diagnostics and packaged notices for each supported platform. Package corresponding source and reproducible build materials.
- [ ] Run full-profile fixtures with remote providers and rule providers; verify TCP, UDP, IPv4/IPv6, DNS, group selection, fallback/load-balance, refresh failure and recovery. Unsupported platform-specific features must be named and blocked rather than dropped.
- [ ] Prove installed Android, signed iOS device, Windows, Linux and macOS builds separately before saying “all platforms”. List any unsupported targets/features explicitly if shipping a narrower beta.
- [ ] Enable the user-visible Xray/AWG/Mihomo selector only when backed by runtime readiness and compatibility. A successful graph test, source build, REST mock or unsigned IPA is not full-support evidence.

## Verification record for this delivery

Read-only official-source research verified the pin, APIs and relevant semantics above. Focused KMP JVM tests pass. No iOS compilation, Android tunnel, Rust desktop integration, Mihomo native build/link, entitlement/device, upstream protocol interoperability or license-distribution clearance was performed. Those are explicit future acceptance gates, not unfinished work within this task's new-model-only scope.

## Task 2 follow-up: authorized isolated dependency experiment

The next bounded task is authorized to write only `R/artifacts/mihomo-native-feasibility/` and append this plan. It will detect the installed Go 1.27.1 toolchain, verify pinned Mihomo source through the official Go proxy/checksum database, mirror the existing Apple main module and local AWG source in scratch, resolve the protobuf replacement there, and compile/test config-only references to Mihomo, LibXray and AWG against one lock. No production dependency edits, core start, TUN, firewall or system-network changes are permitted. Native linking/device support and runtime lifecycle remain separate gates. Source/license manifests, exact commands, hashes and failures/successes will be retained in the artifact directory.

### Task 2 experiment result

Completed in `R/artifacts/mihomo-native-feasibility/`; see `REPORT.md`, `source-license-manifest.json`, `dependency-lock.diff`, and the named logs. Existing cached Go **1.27.1 windows/amd64** was used without installing anything; sources were checked through the official Go proxy/checksum database and the existing LibXray archive pin. Original bridge go.mod/go.sum and native source hashes remain unchanged.

The **pristine pin fails**: `github.com/metacubex/protobuf-go v0.0.0-20260306035419-7ceee0674686` declares Go 1.20 but `reflect/protodesc/proto.go:88` ranges over an integer, requiring language version 1.22. A scratch copy with **only** its go.mod directive changed to 1.22 passes the combined config probe under both default and `with_gvisor` tags. The final scratch main module replaces protobuf with that local source; this is a documented patched-source experiment, not a release-ready unmodified upstream lock.

Passing checks: actual Mihomo static config parse, dynamic provider raw decode without fetching, LibXray API 3 config build without start, Xray protobuf round-trip, AWG parse, four existing AWG parser/codec tests with invalid-input subcases, and the existing safe bridge stats test. External module-cache verification passed. No core start, TUN, firewall or system-network change was performed. The two combined probes each run five subtests against one selected dependency graph with the existing Xray/AWG/canonical gVisor pins preserved.

The manifest inventories selected module versions/replacements, local source/lock hashes and collected license notices; the source tree comparison proves the protobuf change is directive-only. Native C ABI/mobile linkage, platform runtime lifecycle, iOS entitlements/TUN/device validation and redistribution review remain open. Main must review an upstream fix or explicit vendoring of this patch before any production dependency edit. The main task's separately reported 85-pass shared suite is not evidence for these native runtime gates.
