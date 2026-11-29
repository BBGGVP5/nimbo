# Nimbo Kotlin Multiplatform architecture

Проверенный снимок до миграции находится в
`C:\Users\Danila\Backups\Nimbo-before-KMP_2026-08-27_17-41-06`.
Его контрольные суммы записаны в `SHA256SUMS.txt` внутри снимка.

## Границы платформ

- `shared/commonMain`: модели, парсинг подписок, политики обновления и
  восстановления, состояния экранов, безопасная диагностика и Compose UI.
- `shared/androidMain`: адаптеры существующего `VpnService`, Android Keystore,
  WorkManager и системных разрешений.
- `shared/iosMain`: мост общего UI и платформенные адаптеры Keychain/NetworkExtension.
- `iosApp/Nimbo`: SwiftUI-оболочка. На iOS 26+ именно нативный `TabView`
  владеет нижней панелью, поэтому Liquid Glass рисует сама система.
- `iosApp/PacketTunnel`: отдельный процесс `NEPacketTunnelProvider`.
- `desktopApp`: Compose Desktop оболочка, которая постепенно заменяет React UI.
  Существующий Rust backend остаётся владельцем TUN, служб и установщика до
  подтверждения функционального паритета.

## Почему iOS VPN не является Android-портом

`app/libs/libxray.aar` содержит Android/JVM ABI и не может быть загружен в IPA.
iOS использует Packet Tunnel extension и Apple-compatible `Libbox.xcframework`,
собираемый из закреплённого исходника sing-box. Приложение и extension обмениваются
конфигурацией только через App Group; секреты не передаются через URL scheme.

## Версионирование данных

- Общая schema: `NimboShared.schemaVersion`.
- Ревизия повторного разбора подписок:
  `SubscriptionParserMigration.currentRevision`.
- Каждая новая исправляющая миграция увеличивает ревизию. При запуске старая
  подписка тихо разбирается повторно, поэтому пользователю не нужно удалять её.
- Старые Android Gson-объекты пока читаются адаптером. Удалять их можно только
  после теста обновления с опубликованной Beta.

## Диагностика

События имеют этап, код, уровень и безопасные метаданные. Полные URL подписок,
UUID, пароли, ключи и токены маскируются до записи. На iOS события одновременно
попадают в Unified Logging и вращаемый JSONL-файл App Group.
