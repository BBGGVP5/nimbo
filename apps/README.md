# Приложения Nimbo

| Каталог | Назначение |
|---|---|
| [desktop](./desktop/) | Основной клиент Windows и Linux на Rust и egui. Интерфейс, навигация, трей и [снимки экранов для тестов](./desktop/tests/snapshots/). |
| [service](./service/) | Системная служба и сетевые операции с повышенными правами. |
| [installer](./installer/) | Установщики для Windows и Linux и скрипты упаковки. |
| [ui](./ui/) | Прежний интерфейс React и Tauri. Скрипты сборки и нативные ресурсы по-прежнему используются при упаковке. |
| [app](../app/) | Android-клиент на Kotlin и Compose. |
| [iosApp](../iosApp/) | Приложение для iOS и расширение Packet Tunnel. |
| [shared](../shared/) | Общие мобильные модели, правила и компоненты Compose Multiplatform. |
| [crates](../crates/) | Логика клиента ПК, подписки, IPC и интеграция ядер. |

Для запуска клиента ПК используйте `cargo run --locked -p nimbo-desktop` из корня проекта. Для сборки Android нужна библиотека `app/libs/libxray.aar` из технического выпуска `android-deps`.

[Сборка из исходников](../README.md#сборка-из-исходников) · [Сборка Linux](../docs/build/linux.md) · [Упаковка для ПК](../.github/workflows/release.yml)
