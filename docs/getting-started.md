# Быстрый старт и локальная разработка

## Зависимости

- [Rust](https://www.rust-lang.org/tools/install) (edition 2024; рекомендуется актуальный stable toolchain)
- Системные шрифты с поддержкой кириллицы/латиницы (например `DejaVu Sans`, `Inter` или `Noto Sans` — загружаются автоматически через `fontdb`)
- Хост-приложение для физической деки (опционально — для разработки и тестов достаточно режима `--studio`):
  - **Linux / macOS / Windows:** [OpenDeck](https://github.com/nekename/OpenDeck) (в т.ч. для Fifine AmpliGame D6, Elgato, Mirabox, Ajazz, StreamDock)
  - **Windows / macOS:** Elgato Stream Deck 6+

Python и Node.js **не требуются** ни для сборки, ни для работы плагина.

## Установка и запуск

### 1. Клонирование и проверка сборки

```bash
git clone git@github.com:twirapp/streamdeck.git twir-streamdeck
cd twir-streamdeck
cargo test --workspace
```

### 2. Установка в OpenDeck

Скрипт `scripts/install-opendeck.sh` собирает бинарник `twir-streamdeck-plugin`, генерирует PNG-иконки для `plugin/icons/` через `twir-render-icons` и раскладывает готовый пакет `app.twir.streamdeck.sdPlugin` в каталог плагинов OpenDeck:

```bash
./scripts/install-opendeck.sh
```

По умолчанию плагин ставится в `~/.config/opendeck/plugins/app.twir.streamdeck.sdPlugin` (можно переопределить через `OPENDECK_PLUGINS_DIR` и `BUILD_PROFILE=debug`).

После установки:
1. Перезапустите OpenDeck (или обновите список плагинов).
2. В правой панели появится категория **Twir** с 13 экшенами.
3. Перетащите любую кнопку на слот деки, нажмите **Open Twir Configurator** в Property Inspector и войдите в Twir через OAuth.

### 3. Подготовка Fifine AmpliGame D6 на Linux

Fifine AmpliGame D6 (в т.ч. Rev. 2, USB ID `3142:0060`) работает в OpenDeck через плагин устройства `opendeck-ampgd6`.

1. Убедитесь, что устройство видно системе:
   ```bash
   lsusb | grep -i 3142:0060
   ```
2. Проверьте наличие udev-правила для доступа к HID без `root` (например `/etc/udev/rules.d/40-opendeck-ampgd6.rules`):
   ```udev
   SUBSYSTEM=="hidraw", ATTRS{idVendor}=="3142", ATTRS{idProduct}=="0060", MODE="0660", TAG+="uaccess"
   SUBSYSTEM=="usb", ATTRS{idVendor}=="3142", ATTRS{idProduct}=="0060", MODE="0660", TAG+="uaccess"
   ```
   После создания правила примените его и переподключите деку:
   ```bash
   sudo udevadm control --reload-rules && sudo udevadm trigger
   ```
3. В OpenDeck установите аппаратный драйвер для D6 (`st.lynx.plugins.opendeck-ampgd6.sdPlugin`), затем установите `app.twir.streamdeck.sdPlugin` командой `./scripts/install-opendeck.sh`.

### 4. Автономный режим (`--studio`) без физической деки

Для настройки кнопок, проверки превью, OAuth-логина и тестирования через **Virtual Web Deck** OpenDeck не нужен:

```bash
cargo run -p twir-deck-openaction --bin twir-streamdeck-plugin -- --studio
```

В терминале появится адрес встроенной студии (по умолчанию `http://127.0.0.1:38417`). Откройте его в браузере: там доступны вход в Twir, выбор канала, редактор слотов с живым PNG-превью и кликабельная виртуальная дека.

## Доступные команды

| Команда                                                                     | Назначение                                                                   |
| --------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| `cargo test --workspace`                                                    | Полный прогон всех юнит- и HTTP-тестов по всем 4 крейтам                     |
| `cargo clippy --workspace --all-targets -- -D warnings`                     | Строгий линт всех целей (включая тесты и бинарники)                          |
| `cargo fmt --all` / `cargo fmt --all --check`                               | Форматирование и проверка стиля `rustfmt`                                    |
| `./scripts/install-opendeck.sh`                                             | Release-сборка, рендер иконок и установка `.sdPlugin` в OpenDeck             |
| `BUILD_PROFILE=debug ./scripts/install-opendeck.sh`                         | Быстрая debug-сборка и переустановка в OpenDeck при локальной итерации       |
| `cargo run -p twir-deck-openaction --bin twir-render-icons -- plugin/icons` | Перегенерация статических PNG-иконок в `plugin/icons/`                       |
| `cargo run -p twir-deck-openaction --bin twir-streamdeck-plugin -- --studio`| Запуск встроенного Web Configurator и Virtual Web Deck без OpenDeck          |

## Тестирование

| Набор                            | Команда                          | Что проверяет                                                                            |
| -------------------------------- | -------------------------------- | ---------------------------------------------------------------------------------------- |
| Ядро (`twir-deck-core`)          | `cargo test -p twir-deck-core`   | Нормализация URL, single-flight OAuth refresh, GraphQL WS (`realtime`), `TwirClient`, `ActionEngine`, `SlotFrameCache`, `PressDetector` |
| Рендерер (`twir-deck-render`)    | `cargo test -p twir-deck-render` | Все SVG-шаблоны → валидный PNG, 180° JPEG, кэш кадров, `{{var}}`-интерполяция и XML-экранирование |
| Сервер (`twir-deck-server`)      | `cargo test -p twir-deck-server` | Подъём Axum на эфемерном порту, `/api/status`, `/api/preview`, CRUD `/api/slots/{id}`    |
| Адаптер (`twir-deck-openaction`) | `cargo test -p twir-deck-openaction` | Сборка и пресеты OpenAction-экшенов                                                  |

Все тесты полностью герметичны: они поднимают локальные mock-серверы на `127.0.0.1:0` и используют `MemoryTokenStorage` / `tempfile::tempdir()`, не требуя реального доступа к `twir.app` или OpenDeck.

## Troubleshooting

| Проблема                                           | Решение                                                                                                                       |
| -------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| Плагин не появился в OpenDeck после установки      | Перезапустите OpenDeck целиком; проверьте наличие `~/.config/opendeck/plugins/app.twir.streamdeck.sdPlugin/bin/twir-streamdeck-plugin` и флаг `+x`. |
| На кнопках пустые квадратики вместо текста         | Установите системный шрифт (`DejaVu Sans` / `Noto Sans`) или задайте `visual.font_family` в редакторе слота.                  |
| Кнопка показывает `OFFLINE` / `SIGN IN`            | Откройте студию (`http://127.0.0.1:38417`), нажмите **Sign in with Twir** и завершите OAuth-согласие в браузере.              |
| Кнопки MR `!577` (`TTS`, `Donation Goal`, `End Credits`, `Alert Box`, `Stream Info`) в `OFFLINE` | Эти эндпоинты и GraphQL OAuth WS требуют Twir с MR `!577`. На более старых серверах плагин автоматически работает через REST-поллинг для доступных маршрутов. |
| Порт `38417` занят                                 | Плагин автоматически переходит на свободный эфемерный порт; посмотрите актуальный URL в `stderr`-логах или нажмите кнопку в Property Inspector. |
| Ошибка `invalid_grant` после переноса `tokens.json`| Refresh-токены Twir одноразовые. Удалите `tokens.json` (или нажмите **Log out** в студии) и выполните вход заново.            |
| Не хватает подробностей при отладке                | Запустите с `RUST_LOG=debug` (логи пишутся в `stderr`).                                                                       |
