<p align="center">
  <img src="./apps/ui/src-tauri/icons/icon.png" width="88" height="88" alt="Nimbo">
</p>

<h1 align="center">Nimbo</h1>
<p align="center">VPN-клиент для Android, Windows, Linux и iOS</p>
<p align="center">
  <a href="https://nimboapp.pw/">Сайт</a> ·
  <a href="https://github.com/BBGGVP5/nimbo/releases/latest"><strong>Скачать стабильную версию</strong></a> ·
  <a href="https://github.com/BBGGVP5/nimbo/releases">Все выпуски</a> ·
  <a href="./docs/previews/README.md">Галерея</a> ·
  <a href="https://github.com/BBGGVP5/nimbo/actions">Сборки</a>
</p>

Nimbo объединяет подписки и отдельные серверы в одном списке. Добавьте свою ссылку или профиль, проверьте задержку и выберите узел. Для подключения понадобятся данные от вашего провайдера.

## Что изменилось в 1.4.0 Beta 2

| Windows и Linux | Android |
|:---:|:---:|
| <a href="./apps/desktop/tests/snapshots/desktop_shell_home_new_year.png"><img src="./apps/desktop/tests/snapshots/desktop_shell_home_new_year.png" width="610" alt="Главная Nimbo с боковой панелью и выбором сервера"></a> | <a href="./docs/previews/1.4.0-beta.2/android.png"><img src="./docs/previews/1.4.0-beta.2/android.png" width="185" alt="Главная Android с глобусом и быстрым выбором сервера"></a> |

На скриншотах показана тестовая версия в новогодней теме. Стабильный выпуск может выглядеть иначе. [Все изменения беты](./docs/releases/1.4.0-beta.2.md)

- **Android.** Статус VPN и выбранный сервер видны на главной. Нажмите на глобус, чтобы открыть карту, или на звезду рядом с кнопкой подключения, чтобы добавить сервер в избранное. Сменить сервер можно и из уведомления.
- **Windows и Linux.** Нажмите на глобус или кнопку «Карта», чтобы открыть интерактивную карту в той же карточке. Кнопка «Скрыть карту» вернёт глобус. В боковой панели разделы разбиты на группы. Панель можно свернуть, а название кнопки посмотреть при наведении. Стрелки в верхней панели позволяют вернуться к предыдущему разделу или перейти вперёд. Нажмите <kbd>Ctrl</kbd> + <kbd>K</kbd> в любом разделе для поиска сервера.
- **Запросы.** Откройте соединение или DNS-запрос, чтобы изучить подробности. Панель справа можно расширить. В проверке сети каждый сегмент кольца показывает результат для одного адреса.
- **Windows.** На x64 в разделе Zapret можно переключаться между Zapret 1, Zapret 2 и Xray. Приложение запоминает последнюю стратегию каждого движка. В Zapret 2 доступны автоподбор и локальный SOCKS5 для Telegram. В экономичном режиме после 30 секунд в трее клиент освобождает ресурсы интерфейса и сохраняет туннель.

## Какую сборку выбрать

| Система | Файл |
|---|---|
| Android 10 и новее | Для большинства телефонов подойдёт APK `arm64_v8a`. Если архитектура неизвестна, выберите `universal`. Есть также `armeabi_v7a` и `x86_64`. |
| Windows | Установщик `.exe` под x64, x86 или ARM64. Для TUN требуется системная служба. |
| Linux | Пакеты `.deb`, `.rpm` и AppImage под x64 и ARM64. Для x64 есть отдельный установщик. |
| iOS и iPadOS | IPA для самостоятельной подписи с правами Network Extension. |

В [релизах](https://github.com/BBGGVP5/nimbo/releases) выбирайте выпуск приложения под свою систему. Технический выпуск `android-deps` содержит библиотеки для сборки. Перед переходом на бету сохраните резервную копию профилей.

## Подключение

1. Нажмите **+** и добавьте подписку, ссылку на сервер или совместимый профиль. Nimbo поддерживает в том числе VLESS, VMess, Trojan, Shadowsocks, Hysteria 2, AmneziaWG и YAML-профили Mihomo.
2. Откройте **Серверы**, проверьте задержку и отметьте любимые узлы звёздочкой. Они будут под рукой в быстром выборе.
3. На главной нажмите **Подключить**. При первом запуске разрешите создание VPN-соединения, если система об этом попросит.

Если соединение не устанавливается, укажите в [обращении](https://github.com/BBGGVP5/nimbo/issues) версию приложения, ОС, выбранное ядро и код ошибки. Удалите из логов ссылки на подписки, токены и ключи.

## Сборка из исходников

Основной интерфейс ПК написан на Rust и egui. Android использует Kotlin и Compose, iOS — Swift и общий мобильный код. [Структура проекта](./apps/README.md)

В этой ветке закреплены [Xray 26.12.22](./apps/ui/src-tauri/xray-release.json), [Mihomo 1.19.36](./tools/native/mihomo-core/pins.json) и [AmneziaWG 3.1.20261221](./tools/native/awg-core/go.mod). Скрипты сборки проверяют версии и контрольные суммы нативных компонентов.

### Android

Нужны JDK 21, Android SDK 37 с Build Tools 37.0.0, Python 3 и GitHub CLI. Выполните в PowerShell из корня репозитория в свежей копии проекта.

```powershell
New-Item -ItemType Directory -Force app/libs | Out-Null
$version = (Get-Content app/src/main/assets/third_party/libxray.json -Raw | ConvertFrom-Json).version
gh release download android-deps --pattern "libxray-$version.aar" --output app/libs/libxray.aar
python tools/release/check-libxray.py
.\gradlew.bat :app:testDebugUnitTest :app:assembleDebug
```

APK появятся в `app/build/outputs/apk/debug/`. Процесс сборки и проверки подписи описан в [android-apk.yml](./.github/workflows/android-apk.yml).

### Windows и Linux

Для разработки нужны Rust 1.95 или новее, Go 1.27.5, Python 3 и Node.js 22. На Windows установите Visual Studio Build Tools с компонентами C++ и Windows SDK. Для Linux см. [системные зависимости и упаковку](./docs/build/linux.md).

```sh
cargo test --locked -p nimbo-desktop -p nimbo-desktop-core -p nimbo-mihomo
cargo run --locked -p nimbo-desktop
```

Полный порядок сборки ядер, службы и установщиков приведён в [release.yml](./.github/workflows/release.yml). При ручном запуске с `publish=false` готовые файлы доступны в артефактах GitHub Actions.

### iOS

[Сборка IPA](./.github/workflows/build-ios-unsigned.yml) выполняется на macOS. Для проверки туннеля на устройстве нужна подпись приложения и расширения Packet Tunnel.

## Лицензия

Проект распространяется как проприетарный. Все права защищены, если отдельный файл лицензии не говорит иное.
