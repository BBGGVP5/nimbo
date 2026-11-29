# Nimbo iOS: неподписанный IPA и переподпись

## Что находится в файле

`Nimbo_v1.2.0-beta.1_ios_unsigned.ipa` — пакет для последующей подписи
сертификатом пользователя. Он собран без Team ID и provisioning profiles и сам
по себе не устанавливается на iPhone. Внутри находятся:

- `Nimbo.app` с интерфейсом SwiftUI и общей Kotlin Multiplatform-логикой;
- `Nimbo.app/PlugIns/NimboPacketTunnel.appex`;
- официальная статическая iOS-сборка `libXray` 26.7.28;
- `geoip.dat` и `geosite.dat` внутри Packet Tunnel;
- подробная диагностика приложения и VPN-расширения без сохранения URL и ключей
  подписок.

IPA не публикуется в GitHub Release. Временная macOS-сборка может храниться в
закрытом Actions artifact не более одного дня и должна быть удалена после
локального скачивания.

## Что должен подготовить тот, кто подписывает IPA

Для VPN нужны **два** явных App ID и два provisioning profile:

1. `your.bundle.id` — основное приложение;
2. `your.bundle.id.PacketTunnel` — расширение Packet Tunnel.

Оба профиля должны содержать entitlement
`com.apple.developer.networking.networkextension` со значением
`packet-tunnel-provider`. Текущая сборка не требует App Group: конфигурация
передаётся расширению через системную VPN-конфигурацию, а состояние и
диагностика — через сообщения Packet Tunnel.

Сервис подписи обязан уметь отдельно подписать вложенное `.appex`. Обычная
замена подписи только у `Nimbo.app` не даст работающий VPN.

## Автоматическая переподпись на macOS

```bash
export NIMBO_SIGNING_IDENTITY="Apple Development: Name (TEAMID)"
export NIMBO_APP_BUNDLE_ID="com.example.nimbo"
export NIMBO_APP_PROFILE="$PWD/Nimbo.mobileprovision"
export NIMBO_TUNNEL_PROFILE="$PWD/NimboPacketTunnel.mobileprovision"

bash scripts/ios/resign-ipa.sh \
  Nimbo_v1.2.0-beta.1_ios_unsigned.ipa
```

Можно отдельно задать `NIMBO_PACKET_TUNNEL_BUNDLE_ID`; по умолчанию используется
`${NIMBO_APP_BUNDLE_ID}.PacketTunnel`. Скрипт проверяет соответствие Bundle ID,
наличие Packet Tunnel entitlement в обоих профилях, подписывает вложенные
библиотеки, затем расширение и только после него основное приложение.

## Проверка перед установкой

```bash
unzip -q Nimbo_v1.2.0-beta.1_ios_resigned.ipa -d check
codesign --verify --deep --strict --verbose=2 check/Payload/Nimbo.app
codesign -d --entitlements :- check/Payload/Nimbo.app
codesign -d --entitlements :- \
  check/Payload/Nimbo.app/PlugIns/NimboPacketTunnel.appex
```

В обеих подписях должен присутствовать `packet-tunnel-provider`, а Bundle ID
расширения должен совпадать с идентификатором, записанным приложением в системную
конфигурацию VPN.

## Что уже реализовано и что ещё нужно проверить

Packet Tunnel получает системный `utun`, передаёт его файловый дескриптор в
`libXray`, применяет IPv4/IPv6-маршруты и DNS, запускает и останавливает ядро
последовательно и сообщает состояние в приложение. Импорт поддерживает готовый
Xray JSON и текстовые Xray-ссылки/подписки, которые умеет преобразовать
`libXray`.

Сборка и статические проверки не заменяют проверку на физическом iPhone. Перед
распространением нужно подтвердить: первое системное разрешение VPN, реальный
трафик, сон/пробуждение, переход Wi-Fi ↔ мобильная сеть, повторный запуск,
экспорт диагностики и установку новой версии поверх старой.
