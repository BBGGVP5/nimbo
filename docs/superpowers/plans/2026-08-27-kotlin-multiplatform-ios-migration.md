# Nimbo Kotlin Multiplatform and iOS Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Перевести общую логику и интерфейс Nimbo на Kotlin Multiplatform, сохранить рабочие Android/Windows/Linux версии и добавить устанавливаемое iOS-приложение с нативным Liquid Glass, Packet Tunnel VPN и подробной безопасной диагностикой.

**Architecture:** Общая модель, парсинг подписок, правила обновлений/восстановления, состояние экранов и Compose UI живут в `shared`. Android сохраняет существующий `VpnService` и нативные ядра через `androidMain`; iOS использует SwiftUI-оболочку с системным Liquid Glass и `NEPacketTunnelProvider`, а общая Compose-навигация остаётся fallback для iOS 14–25. iOS Packet Tunnel статически линкует официальный `LibXray.xcframework` v26.7.28 только в target расширения, получает системный `utun` fd после `setTunnelNetworkSettings`, передаёт его ядру через `xray.tun.fd` и использует тот же формат Xray JSON, что Android. Desktop мигрирует постепенно: новая Compose Desktop оболочка использует общий код, а действующий Rust backend остаётся VPN/системным адаптером до подтверждения функционального паритета.

**Tech Stack:** Kotlin 2.2.20+, Compose Multiplatform, kotlinx.serialization, kotlinx.coroutines, Ktor, SQLDelight/Settings, SwiftUI, NetworkExtension, OSLog, Gradle, XcodeGen, GitHub Actions, существующие Android libxray/AmneziaWG и Desktop Rust/Tauri backend.

---

## Ограничения и критерии готовности

- iOS-сборка должна работать на реальном устройстве, а не только в симуляторе.
- Для iOS 26+ нижнюю навигацию и системные переходы владеет SwiftUI `TabView`/`NavigationStack`, чтобы система сама применяла Liquid Glass. На iOS 14–25 используется общий Compose fallback.
- VPN на iOS работает только через отдельный Packet Tunnel extension и подписанные entitlement/provisioning profile.
- Секреты подписок, UUID, токены и полные URL никогда не попадают в диагностические файлы.
- Android и текущий Desktop остаются собираемыми после каждого шага; удаление старого кода разрешено только после parity-тестов.
- Установка iOS пользователем должна сводиться к TestFlight/App Store либо подписанному IPA; ручная настройка VPN после установки не требуется.

## Task 1: Зафиксировать baseline и матрицу функций

**Files:**
- Create: `docs/kmp/feature-matrix.md`
- Create: `docs/kmp/architecture.md`
- Modify: `README.md`

- [ ] Запустить `./gradlew.bat :app:testDebugUnitTest :app:assembleDebug` и сохранить результат baseline.
- [ ] Записать все поддерживаемые протоколы: Xray/VLESS/VMess/Trojan/SS, Hysteria/TUIC, Naive, WireGuard/AmneziaWG.
- [ ] Для каждой функции отметить владельца: common, Android adapter, iOS adapter, Desktop Rust adapter.
- [ ] Зафиксировать текущий формат хранилища и версию миграции подписок.
- [ ] Добавить ссылку на проверенный backup `C:\Users\Danila\Backups\Nimbo-before-KMP_2026-08-27_17-41-06`.

## Task 2: Подготовить Gradle/KMP-каркас без поломки Android

**Files:**
- Modify: `settings.gradle.kts`
- Modify: `build.gradle.kts`
- Modify: `gradle/libs.versions.toml`
- Create: `shared/build.gradle.kts`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/NimboShared.kt`
- Create: `shared/src/commonTest/kotlin/com/danila/nimbo/shared/NimboSharedTest.kt`
- Modify: `app/build.gradle.kts`

- [ ] Написать падающий `NimboSharedTest`, проверяющий общую информацию о runtime.
- [ ] Добавить targets `androidTarget`, `iosArm64`, `iosSimulatorArm64`, `jvm("desktop")`.
- [ ] Подключить Compose Multiplatform, serialization, coroutines, datetime и Ktor.
- [ ] Экспортировать `shared` как iOS framework `NimboShared`.
- [ ] Подключить `:app` к `:shared`, не меняя Android entry point.
- [ ] Запустить `./gradlew.bat :shared:allTests :app:compileDebugKotlin`.

## Task 3: Перенести доменную модель и стабильные идентификаторы

**Files:**
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/model/Server.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/model/Subscription.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/model/UpdateInfo.kt`
- Create: `shared/src/commonTest/kotlin/com/danila/nimbo/shared/model/ServerIdentityTest.kt`
- Modify: `app/src/main/java/com/danila/nimbo/model/Server.kt`
- Modify: `app/src/main/java/com/danila/nimbo/model/UpdateInfo.kt`

- [ ] Сначала перенести текущие тесты selection/ping/Naive identity в `commonTest` и убедиться, что они падают.
- [ ] Заменить Gson/`Serializable` на `kotlinx.serialization` в общей модели.
- [ ] Сохранить совместимые JSON-имена полей и стабильные `selectionKey`/`pingMeasurementKey`.
- [ ] Добавить Android typealias/adapters на время миграции, чтобы не переписывать 77k строк одним коммитом.
- [ ] Прогнать common и существующие Android model tests.

## Task 4: Перенести парсинг ссылок и подписок

**Files:**
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/subscription/LinkParser.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/subscription/SubscriptionParser.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/subscription/SubscriptionParserMigration.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/platform/UrlCodec.kt`
- Create: `shared/src/androidMain/kotlin/com/danila/nimbo/shared/platform/UrlCodec.android.kt`
- Create: `shared/src/iosMain/kotlin/com/danila/nimbo/shared/platform/UrlCodec.ios.kt`
- Create: `shared/src/jvmMain/kotlin/com/danila/nimbo/shared/platform/UrlCodec.jvm.kt`
- Create: `shared/src/commonTest/kotlin/com/danila/nimbo/shared/subscription/LinkParserTest.kt`
- Modify: `app/src/main/java/com/danila/nimbo/network/LinkParser.kt`
- Modify: `app/src/main/java/com/danila/nimbo/network/SubscriptionManager.kt`

- [ ] Перенести fixtures VLESS/XHTTP/Reality/Hysteria/TUIC/Naive/WG/AWG в common tests.
- [ ] Убрать зависимости `android.net.Uri`/`android.util.Base64` через маленькие expect/actual adapters.
- [ ] Поднять `SubscriptionParserMigration.CURRENT_REVISION` при изменении результата парсинга.
- [ ] Реализовать тихую миграцию старых подписок после обновления приложения без повторного добавления.
- [ ] Сравнить результат Android старого и common нового parser на corpus fixtures.

## Task 5: Перенести политики обновлений, сети и восстановления

**Files:**
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/update/UpdatePolicy.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/network/ConnectivityProbePolicy.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/network/SubscriptionRefreshPolicy.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/vpn/VpnRecoveryPolicy.kt`
- Create: `shared/src/commonTest/kotlin/com/danila/nimbo/shared/update/UpdatePolicyTest.kt`
- Create: `shared/src/commonTest/kotlin/com/danila/nimbo/shared/vpn/VpnRecoveryPolicyTest.kt`

- [ ] Перенести существующие unit tests до реализации.
- [ ] Заменить `java.net.URI/IDN` на Ktor URL и общий нормализатор.
- [ ] Сохранить repair-update semantics для перезалитого файла той же версии.
- [ ] Описать state machine сети: online, captive, switching, lost, recovering, connected.
- [ ] Запретить refresh подписки и пользовательские уведомления во время активного VPN, если это нарушает текущий сеанс.

## Task 6: Общие хранилище, HTTP и безопасные секреты

**Files:**
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/storage/NimboRepository.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/storage/SecureStore.kt`
- Create: `shared/src/androidMain/kotlin/com/danila/nimbo/shared/storage/SecureStore.android.kt`
- Create: `shared/src/iosMain/kotlin/com/danila/nimbo/shared/storage/SecureStore.ios.kt`
- Create: `shared/src/jvmMain/kotlin/com/danila/nimbo/shared/storage/SecureStore.jvm.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/network/NimboHttpClient.kt`
- Create: `shared/src/commonTest/kotlin/com/danila/nimbo/shared/storage/RepositoryMigrationTest.kt`

- [ ] Определить версионированную schema данных и rollback-safe migration.
- [ ] Android: импортировать SharedPreferences/Gson data один раз.
- [ ] iOS: хранить секреты в Keychain, настройки в Application Support/UserDefaults.
- [ ] Desktop: использовать системное secure storage либо действующий Rust vault через IPC.
- [ ] Добавить redaction на границе HTTP/logging, а не только при экспорте логов.

## Task 7: Общая Compose-навигация и экраны

**Files:**
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboApp.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/NimboScreen.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/home/HomeScreen.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/profiles/ProfilesScreen.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/apps/AppsScreen.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/settings/SettingsScreen.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/ui/theme/NimboTheme.kt`
- Modify: `app/src/main/java/com/danila/nimbo/MainActivity.kt`

- [ ] Вынести view state/events из больших Android screens до переноса composables.
- [ ] Добавить screenshot/semantic tests основных экранов.
- [ ] Переносить экран за экраном, оставляя Android-only диалоги за интерфейсами.
- [ ] Включить общий UI на Android feature flag и сравнить с текущим.
- [ ] После parity включить общий UI по умолчанию.

## Task 8: Новый iOS Liquid Glass как стиль по умолчанию

**Files:**
- Create: `iosApp/project.yml`
- Create: `iosApp/Nimbo/NimboApp.swift`
- Create: `iosApp/Nimbo/RootView.swift`
- Create: `iosApp/Nimbo/ComposeScreen.swift`
- Create: `iosApp/Nimbo/LiquidGlassTabShell.swift`
- Create: `iosApp/Nimbo/LegacyComposeShell.swift`
- Create: `iosApp/Nimbo/Assets.xcassets/Contents.json`
- Create: `iosApp/Nimbo/Info.plist`

- [ ] На iOS 26+ использовать нативный `TabView`, `NavigationStack`, системные glass materials и системную morph-анимацию выбранной вкладки.
- [ ] Сделать нижнюю панель прозрачной, читаемой на светлом/тёмном фоне, с correct safe areas и reduce-transparency fallback.
- [ ] На iOS 14–25 показать Compose fallback с визуально близким стеклом.
- [ ] Уважать Reduce Motion, Reduce Transparency, Dynamic Type, VoiceOver и контраст.
- [ ] Добавить preview/test для компактного iPhone, Pro Max, landscape и iPad.

## Task 9: Абстракция VPN и Android adapter

**Files:**
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/vpn/VpnGateway.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/vpn/VpnState.kt`
- Create: `shared/src/androidMain/kotlin/com/danila/nimbo/shared/vpn/AndroidVpnGateway.kt`
- Modify: `app/src/main/java/com/danila/nimbo/vpn/MyVpnService.kt`
- Modify: `app/src/main/java/com/danila/nimbo/vpn/XrayManager.kt`
- Modify: `app/src/main/java/com/danila/nimbo/vpn/AmneziaWgManager.kt`

- [ ] Написать contract tests для connect/disconnect/recover/network-change.
- [ ] Обернуть существующие Android managers, не переписывая нативные ядра.
- [ ] Ускорить старт: туннель считается поднятым по готовности core/TUN, а HTTPS probe выполняется асинхронно и не блокирует UI.
- [ ] Отменять старые recovery jobs при новом сетевом событии и не запускать два core одновременно.
- [ ] Проверить смену Wi-Fi/mobile, сон/пробуждение, потерю сети и captive portal.

## Task 10: iOS Packet Tunnel и VPN core

**Files:**
- Create: `iosApp/PacketTunnel/PacketTunnelProvider.swift`
- Create: `iosApp/PacketTunnel/LibXrayBridge.swift`
- Create: `iosApp/PacketTunnel/XrayConfiguration.swift`
- Create: `iosApp/PacketTunnel/PacketTunnelNetwork.swift`
- Create: `iosApp/PacketTunnel/Info.plist`
- Create: `iosApp/PacketTunnel/PacketTunnel.entitlements`
- Create: `iosApp/Nimbo/Nimbo.entitlements`
- Create: `shared/src/iosMain/kotlin/com/danila/nimbo/shared/vpn/IosVpnGateway.kt`
- Create: `native/ios-core/README.md`
- Create: `scripts/build-ios-core.sh`
- Create: `iosApp/Nimbo/NimboConfigurationStore.swift`
- Create: `iosApp/Nimbo/ProfilesContainerView.swift`
- Modify: `iosApp/Nimbo/VpnController.swift`

- [x] Зафиксировать официальный XTLS/libXray v26.7.28 — ту же версию, что используется Android; Apple CGo XCFramework проверяется по SHA-256.
- [x] Реализовать и затем удалить первичный Packet Tunnel test double после подключения настоящего ядра.
- [x] Заменить test double на `LibXrayBridge`, подключить XCFramework только к расширению и проверять ответ `getXrayState` после запуска.
- [x] Применить IPv4/IPv6 routes, DNS и MTU через NetworkExtension, определить fd системного `utun` и передать `xray.tun.fd`/директорию geo-данных в корневом `env` Xray-конфига.
- [x] Нормализовать готовый Xray JSON и текстовые Xray share-links/подписки через libXray; никогда не писать исходный URL/UUID/ключи в лог.
- [x] Передавать конфигурацию в `providerConfiguration`, а статус ядра — через `NETunnelProviderSession.sendProviderMessage`; App Group не является обязательным entitlement для переподписываемой сборки.
- [x] Сериализовать start/stop, отменять устаревший запуск по generation id и не допускать два одновременно работающих core.
- [ ] Добавить и проверить reassert/recovery на физических сетевых переключениях без утечек fd.
- [ ] Проверить iPhone physical device: install, first VPN permission, connect, sleep, network switch, reconnect, uninstall/reinstall.

## Task 11: Подробная iOS-диагностика

**Files:**
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/diagnostics/DiagnosticEvent.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/diagnostics/DiagnosticLogger.kt`
- Create: `shared/src/commonMain/kotlin/com/danila/nimbo/shared/diagnostics/DiagnosticRedactor.kt`
- Create: `shared/src/iosMain/kotlin/com/danila/nimbo/shared/diagnostics/IosDiagnosticLogger.kt`
- Create: `iosApp/Nimbo/DiagnosticsView.swift`
- Create: `shared/src/commonTest/kotlin/com/danila/nimbo/shared/diagnostics/DiagnosticRedactorTest.kt`

- [x] Писать структурированные этапы: permission, config, core load, tunnel start, route, DNS, probe, recovery, stop.
- [x] Дублировать события в unified OSLog и локальный вращаемый JSONL-файл каждого процесса; получать события расширения через provider message без App Group.
- [x] Маскировать subscription URL/token/UUID/IP и не сохранять исходную конфигурацию в диагностике.
- [x] Добавить “Экспорт диагностики”: manifest, последние события приложения и Packet Tunnel, версии app/core/OS/device, без секретов.
- [x] Показывать пользователю короткий код ошибки и понятное действие; подробности оставлять в диагностическом bundle.

## Task 12: Compose Desktop и совместимость с Rust backend

**Files:**
- Create: `desktopApp/build.gradle.kts`
- Create: `desktopApp/src/jvmMain/kotlin/com/danila/nimbo/desktop/Main.kt`
- Create: `desktopApp/src/jvmMain/kotlin/com/danila/nimbo/desktop/RustBackendClient.kt`
- Create: `docs/kmp/desktop-transition.md`
- Modify: `C:/Users/Danila/Desktop/nimbo-app-main/apps/ui/src-tauri/src/main.rs`

- [ ] Определить versioned local IPC contract поверх текущего Rust backend.
- [ ] Написать contract tests на подписки, VPN state, логи, обновления и sync.
- [ ] Подключить общий Compose UI к Rust adapter.
- [ ] Держать Tauri UI как fallback до полного UX/function parity.
- [ ] После parity переключить custom installers на Compose Desktop frontend + Rust service.

## Task 13: GitHub Actions, unsigned build и подписанный IPA

**Files:**
- Create: `.github/workflows/ios.yml`
- Create: `.github/workflows/kmp-check.yml`
- Create: `scripts/ci/import-apple-signing.sh`
- Create: `scripts/ci/export-ipa.sh`
- Create: `iosApp/ExportOptions.plist.template`
- Create: `docs/ios/signing.md`

- [ ] На каждом PR собирать shared framework и iOS simulator app без секретов.
- [ ] На beta tag собирать archive на macOS/Xcode 26+.
- [x] Если signing secrets отсутствуют — собирать unsigned IPA только как временный закрытый Actions artifact и не выдавать его за устанавливаемый файл.
- [ ] Если secrets есть — импортировать certificate/profile во временный keychain, собрать IPA и удалить keychain.
- [x] Прикладывать SHA-256 и build manifest; секреты не печатать в Actions logs.
- [x] Проверить готовый device-arm64 IPA: main app + Packet Tunnel Mach-O, libXray bridge, GeoIP/GeoSite, bundle identifiers, версии и отсутствие встроенной подписи/provisioning profile.
- [x] После локального скачивания удалить временную Actions-ветку, workflow runs и закрытые артефакты; IPA не публиковать в GitHub Releases.
- [ ] Добавить symbol files к подписанной внутренней сборке.

## Task 14: Release-quality проверка и handoff

**Files:**
- Create: `docs/ios/device-test-checklist.md`
- Create: `docs/kmp/release-checklist.md`
- Modify: `CHANGELOG.md`

- [ ] Android: unit/instrumentation, upgrade from existing Beta, VPN permission, all protocol fixtures.
- [ ] iOS: simulator smoke + physical-device Packet Tunnel matrix.
- [ ] Desktop: Windows/Linux custom installer regression and migration of existing preferences.
- [ ] Проверить accessibility, локализацию RU/EN, compact/large layouts, background policies и battery use.
- [ ] Выпустить internal beta, собрать диагностические bundle при сбоях, затем TestFlight beta.
- [ ] Удалять старые Android/Tauri implementations только после подтверждённого parity и возможности rollback.

## Apple-данные, которые понадобятся для устанавливаемого IPA

- Активная подписка Apple Developer Program.
- Apple Team ID и уникальные bundle identifiers приложения и Packet Tunnel extension.
- Разрешённая capability Network Extensions / Packet Tunnel Provider.
- Distribution certificate и provisioning profiles **или** доступ к App Store Connect API для автоматической подписи.
- Для текущей переподписываемой сборки App Group не требуется: конфигурация хранится в системной VPN-конфигурации, а состояние и диагностика передаются сообщениями Packet Tunnel provider. App Group можно добавить позднее только для объёмной общей базы/файлов.

До получения этих данных можно полностью собирать shared framework, simulator app, unsigned archive, UI, диагностику и CI. Подписанный IPA для реального устройства и работающий Packet Tunnel без Apple entitlement технически невозможны.
