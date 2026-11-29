# Матрица переноса Nimbo

| Возможность | Общий код | Android | iOS | Desktop |
|---|---|---|---|---|
| Модели подписок/серверов | KMP | адаптер старого Gson | Kotlin framework | Kotlin + Rust IPC |
| VLESS/VMess/Trojan/SS | parser/policy | libxray | sing-box Libbox | текущий core |
| Hysteria2/TUIC/Naive | parser/policy | libxray/sidecar | sing-box Libbox | текущий core |
| WireGuard/AmneziaWG | parser/policy | libwg-go | sing-box Libbox | текущий core |
| Обновления и repair update | KMP policy | WorkManager | BackgroundTasks позже | текущий updater |
| VPN lifecycle/recovery | state machine | `VpnService` | Packet Tunnel | Rust service |
| Home/Profiles/Apps/Settings | Compose | поэкранный переход | Compose content | Compose transition |
| Нижняя навигация | модель | Compose | SwiftUI Liquid Glass | Compose |
| Защищённое хранилище | интерфейс | Keystore | Keychain | Rust vault |
| Диагностика | redaction/schema | log bundle | OSLog + App Group JSONL | Rust/Compose bundle |

## Текущий baseline

- Android unit tests до миграции: успешно.
- KMP `desktopTest` и `compileAndroidMain`: успешно.
- iOS framework и simulator app проверяются GitHub Actions на macOS, поскольку
  локальная машина Windows не содержит Xcode/Apple SDK.
