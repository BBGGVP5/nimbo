# Mihomo iOS integration handoff — proposal, not implementation

For Pascal/main. Native UI is frozen; GoBridge and adapter source remain reserved to their owners. This pass only inspected existing code and added this handoff/evidence. **No mobile support, picker, PacketTunnel/VPN policy, GoBridge, build or signing change was made.**

## Contract snapshot and concrete blockers

Read `C:/Users/Danila/AndroidStudioProjects/Nimbo/tools/native/mihomo-core/API.md`: API 1 is a process-global managed **TCP HTTP/SOCKS desktop proxy**, with platform FD owners explicitly returning `PLATFORM_UNAVAILABLE`. `inspect` preserves original YAML and declared mappings, while strict validation/start can reject unsupported content. Desktop listener/provider readiness is not iOS VPN readiness. Do not pass invented mobile fields to this strict API or disguise iOS as `desktop-proxy`.

Source snapshot, 2026-09-20: Pascal is actively landing source. The first inspection preceded root adapter Go files; by this handoff `inspect.go`, `policy.go`, `providers.go` and `runtime.go` are present. The runtime declares cancellation/status paths independent of its operation lock, but those newly landed paths have not been built or race-tested by this iOS pass. The API still explicitly excludes mobile FD owners. The requirements below are integration acceptance criteria, not a claim that desktop cancellation or source implementation is absent. Re-review the landed revision and API with Pascal before changing bridge signatures. No adapter execution or mobile verification is claimed here.

Blockers to mobile integration:
1. No implemented platform ownership/start hook in the current API contract.
2. FD ownership must be explicit; passing the original system FD to a closing runtime is unsafe.
3. API permits a 120-second start, but current iOS startup watchdog is 30 seconds. An in-flight request needs cancellation before successful-start generation exists.
4. One-Go merged graph must deliberately include the adapter's protobuf replacement and be tested with existing Xray/AWG/diagnostics.
5. Mobile DNS/MTU/routes, true TUN readiness, stop/rollback and sleep/path lifecycle need a concrete tested contract, not merely a listening proxy port.

## What iOS currently owns

- `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/PacketTunnel/PacketTunnelProvider.swift`: `lifecycleQueue`, start/stop generation, network settings, watchdog/path/sleep/wake, app messages. `runCore` currently always starts Xray after stopping old Xray/AWG. Current health/ping/restart paths also explicitly address Xray; adding only a start switch would be insufficient.
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/PacketTunnel/PacketTunnelNetwork.swift`: applies addresses/routes/DNS/MTU through NE settings, then locates a utun FD by scanning process descriptors. This is an existing implementation mechanism, **not a documented NE descriptor API**. It returns the first matching descriptor; identity/provenance must not be assumed when additional descriptors exist.
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/PacketTunnel/LibXrayBridge.swift`: Xray owns the TUN reader via environment FD and API 3; every returned C string is released with CGoFree.
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/PacketTunnel/AmneziaWGBridge.swift`: AWG is an authenticated loopback SOCKS outbound behind Xray. It does **not** read a second TUN. Its socket-only restart retains Xray's TUN reader.
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/Nimbo/VpnController.swift`: provider config transports configData; `includeAllNetworks=false` is retained; 30-second start watchdog. No change to this policy in this inspection.
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/scripts/ci/build-libxray-awg-apple.sh`: one c-archive build per architecture, upstream CGoInvoke/CGoFree plus AWG/diagnostic exports, generated C header and Swift link checks. The app and extension are separate processes; “one Go runtime” means one linked runtime **per process**, not a singleton shared across those processes.

Apple's documented packet interface is packetFlow; NE settings establish addresses/routes/DNS/MTU. Successful start completion means ready to handle packets, and stop completion means stopped. The existing FD technique still requires Apple-device validation. [NEPacketTunnelProvider](https://developer.apple.com/documentation/networkextension/nepackettunnelprovider), [start completion](https://developer.apple.com/documentation/networkextension/nepackettunnelprovider/starttunnel(options:completionhandler:)), [stop completion](https://developer.apple.com/documentation/networkextension/nepackettunnelprovider/stoptunnel(with:completionhandler:)).

## Minimal hooks to agree with Pascal

Names below are **proposals**, not existing symbols or accepted API fields.

| Hook / guarantee | Minimum iOS contract |
| --- | --- |
| In-process invoke bridge | `NimboMihomoInvoke(requestJSON)` returns API 1 envelope in a C-owned string, freed exactly once with existing CGoFree. Preserve CGoInvoke API 3 and all AWG/diagnostic signatures. No second archive, executable, Go runtime or embedded desktop daemon. |
| Native-only platform start | e.g. `NimboMihomoStartIOS(requestJSON, borrowedFD)`. Document a new supported owner such as `ios-packet-tunnel`, plus typed host network parameters. FD is an in-process capability, never a persisted YAML field or remotely supplied controller parameter. Keep unsupported builds deterministically unavailable. |
| FD lifetime and exclusivity | Runtime duplicates a validated positive, owned-utun descriptor; original remains system/provider-owned. Duplicate is closed exactly once on all failed-start and stop paths, with no double-close after downstream ownership transfer. Only Mihomo OR Xray may read this tunnel; stop/join the old owner first. A dup is a second reference, not permission for concurrent readers. |
| Cancellable start / bounded stop | Cancel by unique requestId while start/provider fetch is pending; cancellation must be reachable independently of the blocked start worker/lock. Use a separate native cancellation call if Invoke(stop) cannot provide this guarantee. A cancelled late success must roll back and never mark a newer attempt connected. Keep generation checks for running operations. Agree the mobile deadline with the 30-second caller watchdog; no silent timeout increase or automatic failed-start retry. |
| Managed network and true readiness | Swift owns NE network settings; adapter owns only its managed TUN stack. Supply matching MTU, interface/address families and DNS plan. Disable core OS auto-route/redirect/interface auto-detection for the host-owned path unless explicitly validated. Ready requires stack+packet transport+providers usable after NE settings completion; failure must close all partial resources. Desktop HTTP/controller listeners are not required for native IPC and must not be used as readiness proof. |
| Lifecycle / state / commands | Expose real status and generation-bound snapshot/select/refreshProvider/delay through provider IPC; keep requestId correlation. Provide a path-change/reset capability for resolver/outbound connections, or explicitly document tested native automatic behavior. Define sleep/wake/stop cleanup without inheriting Xray restart loops. Core running/status/ping/watchdog code must dispatch by active owner, not keep querying Xray. |

### Pinned Darwin FD evidence

Cached Mihomo v1.19.31 `listener/sing_tun/server.go` passes FileDescriptor into sing-tun and starts the stack. Its non-Windows bridge calls tun.New. Upstream sing-tun v0.4.24's Darwin backend wraps the supplied descriptor without duplicating it, enables nonblocking mode, closes it on shutdown, and uses four-byte address-family framing. Its close path also invokes a desktop DNS-cache command, which needs an iOS-safe treatment. These details justify the explicit duplicate/rollback contract and an audit of mobile-only side effects. A duplicated descriptor shares underlying file state, so nonblocking changes and exclusive reading still need review. This is source evidence, not an iOS FD test. [Pinned Darwin source](https://raw.githubusercontent.com/MetaCubeX/sing-tun/v0.4.24/tun_darwin.go).

If raw FD provenance cannot be guaranteed, the alternative is a documented packetFlow read/write transport adapter with a managed packet pump. That is extra integration work, not something the current desktop Invoke API already provides. Do not run packetFlow reads concurrently with an FD reader.

### Network/policy details not to silently override

The existing NE path uses IPv4+IPv6 defaults, optional LAN exclusions, host-selected DNS and MTU. Pinned Mihomo TUN code can intercept DNS at its virtual addresses; agree a single matching DNS plan, including bootstrap resolution for provider downloads. Native outbound sockets must use the underlying network without routing loops; do not transplant Android protect-FD semantics or use a through-tunnel dialer for the proxy's outer connection. Preserve the current includeAllNetworks behavior unless an explicit design change is approved. Verify physical-path behavior on iPhone rather than inferring it from a localhost listener.

The original YAML remains authoritative. Host-owned TUN/DNS/listeners/routes must be supplied as separate validated options or a documented managed projection. Preserve unsupported fields in inspect/storage and reject unsupported execution, rather than deleting fields and claiming full-config support. Establish this before wiring native full-config storage, group selection or a functional core picker.

## One-Go merge requirements

GoBridge's root go.mod currently locks Xray/AWG; the adapter root requires Mihomo and replaces google.golang.org/protobuf with its prepared patched tree. Dependency-module replace directives are not inherited by the main module. The merged GoBridge build must explicitly resolve/pin that replacement and every selected version, with the same patch/hash validation; temporary-build absolute paths must not point at a developer-specific cache. [Go module replacement rules](https://go.dev/ref/mod#go-mod-file-replace).

Do not replace the current lock wholesale with Mihomo's or build a second framework. Compile adapter source in the existing cgo_bridge package build; extend exported-symbol/generated-header/Swift link checks and manifest hashes. Test merged runtime initialization and existing Xray API 3/AWG/diagnostic calls, not just package compilation. MVS changes to shared dependencies and protobuf runtime behavior can affect the other engines even when Mihomo is not selected.

Use the existing host C-library contract stage to exercise new Invoke/free/cancel/error envelopes. Then build device and both simulator architectures, including actual Swift link probes. New instance startup must remain side-effect-free until selected; app-process inspect/validate must not accidentally start listeners/TUN. App-local singleton status is not PacketTunnel status.

## iOS wiring after the API is real (not implemented here)

1. Agree explicit selected-core/format fields in the staged provider configuration and lossless raw YAML storage; do not route Mihomo YAML through Xray conversion or the one-server projection. Fail unknown core/format, never fallback silently.
2. Store group selections separately against source identity. Use live snapshot/provider membership and select readback; declared inspect mappings are not runtime members. Preserve full config, comments/anchors/unknown mappings and dynamic provider behavior according to API guarantees.
3. In PacketTunnel, choose the owner before Xray-specific geo/environment/preparation; stage matching network settings, acquire trusted transport, start the selected owner off a cancellable worker, then mark ready once for the still-current attempt. Stop/join on cancellation and rollback.
4. Add bounded native IPC for runtime commands/results and UInt64 generation handling. Never log raw YAML/secrets. Keep app-process validation separate from live extension state and the existing diagnostics singleton.
5. Integrate picker/groups only when actual mobile capability exists and real state/actions are available. Until then retain PLATFORM_UNAVAILABLE; desktop-only readiness is insufficient.

## Callback, preferences and storage touchpoints

All paths in this section are relative to `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/`. These are **future implementation touchpoints**, not changes made by this documentation pass. Shared bridge changes belong to main; GoBridge/adapter changes belong to Pascal/main.

### Lossless import and persistent source

| Existing file / entry point | Current behavior and required integration |
| --- | --- |
| `Nimbo/NimboSubscriptionImporter.swift`: `importProfile`, `resolve` | URL, clipboard, QR and pasted input converge here or in the repository. Local text is currently trimmed before UTF-8 encoding. Detect format using a separate normalized view but retain the original YAML bytes/string for Mihomo; do not claim byte-exact import after trimming. Remote payload Data is already available before parsing. Keep existing QR payload contract and legacy URL handling. |
| `Nimbo/NimboSubscriptionRepository.swift`: `importPayload`, `importRemote`, `refresh` | Current models contain normalized servers/selected rawConfiguration, not authoritative full YAML, core identity or runtime groups/providers. Add a distinct full-config record/import branch before legacy normalization, with inspect results and capability/strict errors separate from stored source. Do not reject a valid full config solely because the legacy server list is empty. Parse/validate replacement before committing; retain last valid source on failed refresh. Current multi-key Keychain writes are not an atomic transaction: define rollback or a single versioned record. |
| Repository `loadProfile`, `migrateStoredProfileIfNeeded`, `select`, `stagingData`, `rawProfileJSON` | Existing migration may re-import the selected server's rawConfiguration; selection overwrites active configuration. Those paths must dispatch by record format instead of reducing full YAML to one server. Keep legacy server selection intact; group selection is a different operation. Preserve full source and metadata through migration, refresh, restart and removal. |
| `Nimbo/NimboConfigurationStore.swift` | Keychain service `com.nimbo.resignable.configuration`; accounts `active-configuration`, `active-source`, `normalized-profile-v2`; accessibility `AfterFirstUnlockThisDeviceOnly`. Introduce an explicitly versioned full-config record or agreed migration without destroying legacy records. Include core/format, exact source, source hash and schema; derived graph is not authoritative. Extend `removeAll` and recovery rules. Never move YAML, provider credentials or source URLs into plaintext defaults/logs. |

Native imports accept up to 15 MiB; API documents CLI inspect 4 MiB and JSON request 8 MiB caps. Agree the native Invoke/source limit explicitly, accounting for JSON escaping overhead and memory. Reject oversize payloads truthfully; do not truncate or assume CLI limits automatically apply to a native entry point.

### Preferences and selected state

- Existing defaults `nimbo.active.configuration.description` and `nimbo.active.server.id` are legacy display/server state, not core or group selection. Do not repurpose server ID as a group member key.
- Agree a separate versioned core-selection field and group-choice namespace keyed by source identity/hash and group name. Treat persisted choices as desired preferences only; render current selection from successful live snapshot/select readback. Refresh can remove members, so stale choices must be reconciled without claiming success or silently switching engines. Treat provider/group names as potentially sensitive when deciding storage.
- Existing routing preferences (`com.nimbo.routing.*`), modules and selected routing profile are transported separately today. Define which are supported for Mihomo versus managed host settings; unsupported overrides must be explicit, not silently merged over the source YAML. Preserve all existing appearance, ping, subscription and advanced settings.
- Capability is platform-specific: the existence of desktop source or an app-process parser does not enable a functional iOS core picker. Unsupported mobile start remains `PLATFORM_UNAVAILABLE`. No functional picker was added in this pass.

### Root / Compose callbacks and extension IPC

1. `Nimbo/RootView.swift`: `importSubscription` and `importFile` feed real import results into state; `selectServer` and `restageConfiguration` stage the selected-server projection today. The full-config branch must stage the entire source record instead. `Nimbo/NimboStagingPayload.swift` remains the legacy Xray/AWG/server-balancer path, not a Mihomo conversion pipeline.
2. Root `synchronizeComposeState` calls `NimboUpdateIosUiState` / `NimboUpdateIosProfileMeta`. Coordinate an explicit bridge DTO with main for core capability/selection, full-config identity, strict issues, declared versus live groups/providers, command busy/error and runtime generation. Existing normalized profile state has no provider logo URL; don't invent one or silently discard future metadata. Keep `NimboUpdateIosMetrics` / `NimboUpdateIosPings` real and independent.
3. Current 28 notification callbacks contain no core/group command contract. Agree names and payloads with main before extending `NimboUiActions`: select-core, request live snapshot, select group member, refresh provider, real delay. These are semantic requirements, **not existing callback names**. Validate payloads and stale source/generation, surface backend errors, and publish UI changes on MainActor. Do not equate legacy select-server with group selection.
4. `Nimbo/VpnController.swift`: `stageConfiguration(data:)` currently writes providerConfiguration schema 2/configData plus routing/module settings. `connect` stages the selected server again, so changing only Root would be overwritten. Version the staged envelope deliberately with selected core/format/full payload and host-owned network options; update clear/restage paths and exact-byte identity used by verified ping. No policy/startup change is authorized by this document itself.
5. Controller `sendProviderCommand` uses NETunnelProviderSession; `PacketTunnel/PacketTunnelProvider.swift` handles app messages. Extend both with bounded versioned request/reply envelopes and explicit size/time limits, requestId and source/session identity. Preserve UInt64 generations losslessly across Swift/Foundation/Kotlin (no Double narrowing); agree representation at each boundary. Existing diagnostic/status/ping messages and redaction remain valid.
6. Live runtime operations must run in the **extension's** singleton, not the app's Go singleton. App-local inspect/validate is separate. PacketTunnel startup, status, watchdog, path/sleep/wake, restart, ping and stop all require active-owner dispatch. CGoFree exactly once per C response; decode failures must not leak. Never block MainActor or the lifecycle/cancellation queue on a long start/provider operation. Drop stale UI completions but still clean up their resources; errors remain primary and real.

### Backup / synchronization boundaries

- `Nimbo/NimboBackup.swift`: version-1 payload exports source, normalized profile JSON, activeServerID and an allowlisted settings map. `restore` currently restores settings and returns source; Root imports that URL. It does **not** restore the exported local profile as authoritative full config. A new versioned export/restore path is required for local YAML, core identity and optional group preferences, with migration and rollback tests. Do not claim current backup is lossless for Mihomo. Backups already contain subscription secrets; retain explicit handling and redaction.
- `Nimbo/NimboSyncEngine.swift`: `NimboSyncBundleMapper.export` exports subscription URL metadata, appearance/connection settings and routing modules; `apply` imports the first remote subscription URL. It does not transfer local full YAML, core choice or group preferences. This is independent of NimboBackup. Coordinate any optional versioned cross-platform fields with the sync protocol owner; preserve old peers and QR pairing semantics. Don't fabricate a complete transfer of data omitted by the current schema.
- UI sync states/secondary phrases remain driven by actual transfer state. They are already redesigned, but that is not evidence of a new core/full-config transport. No protocol/backup/storage implementation changed here.

## Acceptance checks required before mobile support claim

- Invalid/zero/closed/unrelated FD rejected; borrowed original remains valid after failed start/stop; owned duplicate not leaked/double-closed; IPv4/IPv6 framing tested.
- Slow provider fetch cancelled during start, cancel-before-start, late success, stale generation, repeated stop and core-switch races; no old owner or orphan listener remains.
- Exactly one TUN reader; no direct fallback/outer-socket routing loop; real TCP, UDP/DNS, IPv6 traffic through selected core; truthful readiness/error mapping.
- Snapshot dynamics, select acknowledgement, failed refresh preserving membership, source-byte round trip and no metadata loss.
- Wi-Fi/cellular transition, sleep/wake and extension memory constraints on device.
- One combined Go archive/header/Swift link and Xray/AWG regression checks on Apple targets. Current Windows source review is none of these runtime/build results.

Coordination: concrete blocker messages were sent to the existing main Nimbo task for relay to Pascal; no direct Pascal subagent messaging tool is exposed in this session. Integration remains **blocked on the actual mobile transport/cancel/network contract and merged build**, not declared complete.

## Final native UI source handoff — 2026-09-20

Re-ran all four native checks after writing this contract: final routes **11/11**, scanner **11/11**, startup/secondary phrases **13/13**, general redesign **93/93**. The source parser reports **two inherited limitations**, no new syntax errors; the aggregate original-baseline production inventory remains 24 files. These are structural/source checks, not Swift typechecking, executed Swift unit tests, an iOS build or device verification.

The reachable-route inventory, exact four production improvements in the final visual slice, prior scanner ownership changes and outstanding device checks are recorded in [final native report](C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/docs/final-native-routes-2026-09-19.md). Native visuals remain frozen; dormant fallback Home is not presented as current shared Home parity. Cloud Control Center inclusion, connected-only imagery and the scoped VPN startup/error contracts remain source-checked, not device-verified.

**This documentation pass changed exactly two non-build files:**
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/docs/mihomo-ios-integration-handoff.md` — canonical detailed contract.
- `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/docs/mihomo-ios-hooks-2026-09-20.md` — redirect preserving the previously relayed document link.

No production, GoBridge, shared, PacketTunnel, version or signing file changed in this pass. Baseline hashes, original draft, individual test logs and `final-verification.json` are under `C:/Users/Danila/AndroidStudioProjects/Nimbo/iosApp/build/mihomo-ios-contract-2026-09-20/`. The before/after non-build comparison reported only the two documentation paths above.

Apple toolchain remains unavailable locally; no IPA was built. The existing Actions route and its source-transfer/artifact-upload/ad-hoc packaging requirements are documented in the final native report. Main is awaiting user authorization; **no dispatch, push, upload, remote build, signing or release publication was performed here**. Real mobile Mihomo integration, Apple compilation and device QA remain outstanding before final builds can be declared ready.
