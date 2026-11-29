# Beta 5: текущая сборка платформ

Исходники: `29367719e8fc7fc0faee9f2317867a49fcdc5301`, ветка `codex/ios-unsigned-build` репозитория BBGGVP5/nimbo. Основная ветка и теги не изменялись.

- iOS workflow: https://github.com/BBGGVP5/nimbo/actions/runs/33987815935
- Windows/Linux workflow: https://github.com/BBGGVP5/nimbo/actions/runs/33987832737
- Desktop запущен вручную с `tag=v1.2.0-beta.5`, `publish=false`.
- IPA собирается без Apple-сертификата для переподписи; Packet Tunnel и Control Widget включены.
- Windows: x64, x86, ARM64, фирменные установщики.
- Linux: x64, ARM64; AppImage, DEB, RPM, фирменные установщики.

## Полученные файлы

- iOS: сборка успешна. `artifacts/ios/run-33987815935/Nimbo_v1.2.0-beta.5_ios_resignable.ipa` (34 180 373 байта).
  SHA256: `6cbe4d998d072d012f14de260ed0878f63b3fd2db1f6ecfb44666b4ed516f369` — совпадает с контрольной суммой macOS runner.
  Проверены целостность ZIP, версия 1.2.0 / Beta 5, build 158, исполняемые файлы приложения, Packet Tunnel и Control Widget, geoip/geosite и отчёты entitlements. Apple provisioning profile не встроен; требуется подходящая переподпись. Работа туннеля на физическом устройстве этой проверкой не подтверждается.
  После проверки удалён только временный Actions artifact `9975898729`; локальная копия сохранена. IPA не опубликован в Releases.
- Linux: обе сборки успешны. Скачаны все четыре формата для каждой архитектуры в `artifacts/desktop/run-33987832737/linux-x64` и `linux-arm64`. Проверены сигнатуры ELF/DEB/RPM и ELF-архитектуры x86-64/AArch64. Установка и запуск на физической Linux-системе не проверялись.
- Windows: все три установщика собраны и скачаны в `artifacts/desktop/run-33987832737/windows`. Проверены PE-сигнатуры и архитектуры x64/x86/ARM64, встроенная ProductVersion — `1.2.0-beta.5`, FileDescription — `Nimbo Setup`. Установка на пользовательскую систему не выполнялась.

Итог: оба GitHub Actions workflow завершились успешно. Задание прикрепления файлов к GitHub Release — `skipped`; релиз не опубликован. Все 12 файлов (IPA + 11 desktop-пакетов) доступны локально.

Контрольные суммы всех 11 desktop-файлов: `artifacts/desktop/run-33987832737/SHA256SUMS.txt`.
