# Nimbo 1.4.0 Beta 2

| Windows и Linux | Android |
|:---:|:---:|
| <a href="../../apps/desktop/tests/snapshots/desktop_shell_home_new_year.png"><img src="../../apps/desktop/tests/snapshots/desktop_shell_home_new_year.png" width="610" alt="Главная Nimbo с боковой панелью и выбором сервера"></a> | <a href="./1.4.0-beta.2/android.png"><img src="./1.4.0-beta.2/android.png" width="185" alt="Главная Android с глобусом и быстрым выбором сервера"></a> |

Снимки Android сделаны на эмуляторе. Версия для ПК отрисована в тестах интерфейса Rust и egui. Все названия серверов и данные подписок демонстрационные. Нажмите на изображение, чтобы открыть его в полном размере.

## Карта и свёрнутое меню

| Windows и Linux | Android |
|:---:|:---:|
| <a href="../../apps/desktop/tests/snapshots/desktop_shell_map_rail.png"><img src="../../apps/desktop/tests/snapshots/desktop_shell_map_rail.png" width="610" alt="Развёрнутая карта и свёрнутая панель"></a> | <a href="./1.4.0-beta.2/map.png"><img src="./1.4.0-beta.2/map.png" width="185" alt="Карта на Android"></a> |

## Быстрый выбор сервера и Zapret 2

| Поиск сервера на ПК | Zapret 2 в Windows |
|:---:|:---:|
| ![Поиск сервера](../../apps/desktop/tests/snapshots/desktop_server_picker.png) | ![Параметры Zapret 2](../../apps/desktop/tests/snapshots/desktop_shell_zapret_new_year.png) |

## Выбор стратегии и проверка сети

| Zapret 1 в узком окне | Доступность адресов |
|:---:|:---:|
| ![Поиск стратегий Zapret 1](../../apps/desktop/tests/snapshots/desktop_shell_zapret1.png) | ![Проверка сети](../../apps/desktop/tests/snapshots/desktop_settings_network_check.png) |

[Назад к проекту](../../README.md) · [Что изменилось](../releases/1.4.0-beta.2.md)

---

## Архив · 1.3.0 Beta 1

| Desktop · Windows / Linux | Android | iOS |
|---|---|---|
| <a href="./1.3.0-beta.1/desktop-home-device.png"><img src="./1.3.0-beta.1/desktop-home-device.png" width="300" alt="Desktop — Главная" /></a> | <a href="./1.3.0-beta.1/android-home-device.png"><img src="./1.3.0-beta.1/android-home-device.png" width="180" alt="Android — Главная" /></a> | <a href="./1.3.0-beta.1/ios-home-device.png"><img src="./1.3.0-beta.1/ios-home-device.png" width="180" alt="iOS — Главная" /></a> |
| <a href="./1.3.0-beta.1/desktop-mihomo-device.png"><img src="./1.3.0-beta.1/desktop-mihomo-device.png" width="300" alt="Desktop — Профили / настройки" /></a> | <a href="./1.3.0-beta.1/android-settings-device.png"><img src="./1.3.0-beta.1/android-settings-device.png" width="180" alt="Android — Профили / настройки" /></a> | <a href="./1.3.0-beta.1/ios-settings-device.png"><img src="./1.3.0-beta.1/ios-settings-device.png" width="180" alt="iOS — Профили / настройки" /></a> |

Нажмите на экран для просмотра в полном размере.

[Все устройства рядом — главная](./1.3.0-beta.1/devices-home.png) · [Профили и настройки](./1.3.0-beta.1/devices-settings.png)

Это превью дизайна. Значения и системное оформление в конкретной ОС могут отличаться; галерея не является проверкой подключения или задержки.

<details><summary>Технические данные и воспроизведение</summary>

Desktop отрисован текущими React-компонентами с изолированными данными. iOS-страницы получены из общей production Compose-разметки на JVM, не на iPhone/Simulator. Android-превью подготовлены из переданных пользователем экранов с помощью `image_gen`: личные подписки удалены, строка состояния в рамках устройств собрана отдельно. Нативная панель iOS в композиции воспроизведена по `NimboTabBar.swift`. Системная строка и пилюля Nimbo в макетах — оформление галереи, не запись Live Activity.

UI-источники desktop/shared соответствуют сборке `a1a16fa80fe4390274927cb80b6b7e4db8ffc12f`. Исходные экраны с личными данными не публикуются. Контрольные суммы и происхождение: [manifest.json](./1.3.0-beta.1/manifest.json).

```powershell
# Из apps/ui; нужны зависимости UI и Playwright из apps/installer:
$env:NIMBO_CHROMIUM_PATH='C:\Program Files\Google\Chrome\Application\chrome.exe'
$env:NIMBO_LAYOUT_ARTIFACT_DIR='C:\path\to\preview-output'
npm run test:polish -- --release-previews

# Из корня репозитория; для shared нужна Java 21:
.\gradlew.bat :shared:desktopTest --tests '*NimboReleasePreviewTest'
node tools/previews/capture-device-showcase.mjs
node tools/previews/capture-device-showcase.mjs --separate
python tools/previews/check_release_gallery.py
```

107 desktop browser-сценариев; один Compose capture-тест для двух страниц; две композиции устройств с проверками границ, загрузки локальных ресурсов и отсутствия внешних запросов. Снимки исходных экранов после повторного рендера копируются в `1.3.0-beta.1` перед пересборкой композиций; manifest обновляется только после визуальной проверки.

</details>
