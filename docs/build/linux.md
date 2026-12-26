# Сборка Nimbo для Linux

Nimbo выпускает три формата для популярных Linux-дистрибутивов:

| Формат | Дистрибутивы |
|---|---|
| AppImage | Arch Linux, Fedora, openSUSE и большинство других дистрибутивов |
| DEB | Ubuntu, Debian, Linux Mint, Pop!_OS |
| RPM | Fedora, RHEL/AlmaLinux/Rocky Linux, openSUSE |

Собирайте пакеты в нативной Linux-среде. На Windows можно использовать Ubuntu в WSL2. Храните проект в домашней папке Linux для более быстрой компиляции.

## Подготовка Ubuntu

В GitHub Actions используются Ubuntu 22.04, Rust stable (не ниже 1.95), Go 1.27.5, Python 3.11 и Node.js 22. Установите эти инструменты и системные зависимости.

```bash
sudo apt update
sudo apt install -y \
  build-essential curl file patchelf pkg-config rpm xdg-utils squashfs-tools policykit-1 libarchive-tools \
  libwebkit2gtk-4.1-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev \
  libx11-dev libxcursor-dev libxrandr-dev libxi-dev libxinerama-dev \
  libxkbcommon-dev libwayland-dev libgl1-mesa-dev libegl1-mesa-dev
```

Установите [appimagetool](https://github.com/AppImage/appimagetool/releases) для своей архитектуры в PATH или задайте переменную `APPIMAGETOOL` с полным путём к исполняемому файлу. Без FUSE используйте `export APPIMAGE_EXTRACT_AND_RUN=1`.

## Сборка пакетов

Собирайте x64 на x64, а ARM64 на ARM64. [GitHub Actions](../../.github/workflows/release.yml) использует отдельный runner для каждой архитектуры.

```bash
git clone https://github.com/BBGGVP5/nimbo.git
cd nimbo
export NIMBO_AWG_CORE_DIR="$PWD/tools/native/awg-core"
export CARGO_BUILD_TARGET="$(rustc -vV | sed -n 's/^host: //p')"
node apps/ui/scripts/build-linux.mjs --target "$CARGO_BUILD_TARGET"
python3 tools/release/check_linux_payload.py --target "$CARGO_BUILD_TARGET" --report target/helper-verification.json
```

Скрипт собирает Mihomo, системную службу и интерфейс Rust. Готовые пакеты находятся в `target/release/bundle/` в подпапках `appimage`, `deb` и `rpm`.

Для отдельного установщика x64 выполните из корня проекта следующую команду. Результат появится в `target/release/bundle/custom/linux/`.

```bash
bash apps/installer/build-custom-linux-installer.sh --target x86_64-unknown-linux-gnu
```

## Проверка пакетов

```bash
# Ubuntu/Debian
sudo apt install ./target/release/bundle/deb/*.deb

# Fedora/openSUSE
sudo dnf install ./target/release/bundle/rpm/*.rpm

# AppImage
chmod +x target/release/bundle/appimage/*.AppImage
./target/release/bundle/appimage/*.AppImage
```

Некоторые дистрибутивы для запуска AppImage требуют установленный FUSE (`libfuse2` или аналог пакета вашего дистрибутива).
