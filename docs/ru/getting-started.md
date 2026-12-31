[English](../getting-started.md) | **Русский**

# Быстрый старт и установка

Это руководство шаг за шагом проведёт вас через установку **Twir Stream Deck**, вход в аккаунт Twir и настройку первых кнопок — без терминала и навыков программирования.

> Плагин уже установлен и хочется сразу готовых кнопок? Переходите в **[Книгу примеров и рецептов](./examples.md)**.

---

## Вариант A: Установка из GitHub Releases (рекомендуется)

Откройте страницу **[последнего релиза](https://github.com/twirapp/streamdeck/releases/latest)** и скачайте файл под ваше приложение Stream Deck:

- **Elgato Stream Deck (Windows / macOS):** скачайте `app.twir.streamdeck-vX.Y.Z.streamDeckPlugin`
- **OpenDeck (Linux / Windows / macOS):** скачайте `app.twir.streamdeck-vX.Y.Z.sdPlugin.zip`

Оба архива **универсальны** — внутри уже собраны нативные исполняемые файлы для Windows, macOS (Apple Silicon и Intel) и Linux (`x86_64`). Вам **не** нужны Rust, Python или Node.js.

### Установка в Elgato Stream Deck (Windows и macOS)

1. Убедитесь, что установлен и запущен **Elgato Stream Deck версии 6.0 или новее**.
2. Откройте скачанный файл `app.twir.streamdeck-vX.Y.Z.streamDeckPlugin` двойным кликом.
3. Нажмите **Install** в окне подтверждения Elgato Stream Deck.
4. Найдите в списке действий справа категорию **Twir** — все 13 экшенов готовы к перетаскиванию на кнопки.

> **Ручная установка (если нужно):** если двойной клик не открывает Stream Deck, распакуйте архив `.sdPlugin.zip` и перенесите папку `app.twir.streamdeck.sdPlugin` в каталог плагинов:
> - **Windows:** `%APPDATA%\Elgato\StreamDeck\Plugins\`
> - **macOS:** `~/Library/Application Support/com.elgato.StreamDeck/Plugins/`
>
> После этого полностью закройте и заново откройте Elgato Stream Deck.

### Установка в OpenDeck (Linux, Windows и macOS)

[OpenDeck](https://github.com/nekename/OpenDeck) позволяет использовать Elgato Stream Deck, **Fifine AmpliGame D6**, Loupedeck, Ajazz, Mirabox и StreamDock на Linux, Windows и macOS.

1. Откройте **OpenDeck**, перейдите в **Plugins** → **Install from File** и выберите `app.twir.streamdeck-vX.Y.Z.sdPlugin.zip`.
   - *Ручной способ:* распакуйте `app.twir.streamdeck-vX.Y.Z.sdPlugin.zip` и скопируйте папку `app.twir.streamdeck.sdPlugin` в каталог плагинов OpenDeck:
     - **Linux:** `~/.config/opendeck/plugins/`
     - **macOS:** `~/Library/Application Support/opendeck/plugins/`
     - **Windows:** `%APPDATA%\opendeck\plugins\`
2. Перезапустите OpenDeck (или нажмите **Reload Plugins**).
3. Раскройте категорию **Twir** в правой панели и перетащите любой экшен на слот деки.

---

## Настройка устройства: Fifine AmpliGame D6 на Linux

Контроллер **Fifine AmpliGame D6** (включая Rev. 2, USB ID `3142:0060`) отлично работает в OpenDeck через аппаратный плагин `opendeck-ampgd6`.

1. **Установите аппаратный плагин D6 в OpenDeck:**
   Установите `st.lynx.plugins.opendeck-ampgd6.sdPlugin` из магазина плагинов OpenDeck или раздела Releases.
2. **Убедитесь, что система видит деку:**
   ```bash
   lsusb | grep -i 3142:0060
   ```
3. **Добавьте udev-правило**, чтобы OpenDeck мог обращаться к HID-устройству без прав `root`. Создайте файл `/etc/udev/rules.d/40-opendeck-ampgd6.rules`:
   ```bash
   sudo tee /etc/udev/rules.d/40-opendeck-ampgd6.rules >/dev/null <<'EOF'
   SUBSYSTEM=="hidraw", ATTRS{idVendor}=="3142", ATTRS{idProduct}=="0060", MODE="0660", GROUP="plugdev", TAG+="uaccess"
   SUBSYSTEM=="usb", ATTRS{idVendor}=="3142", ATTRS{idProduct}=="0060", MODE="0660", GROUP="plugdev", TAG+="uaccess"
   EOF
   ```
4. **Перезагрузите правила udev** (и проверьте, что ваш пользователь состоит в группе `plugdev`, если она используется в вашем дистрибутиве):
   ```bash
   sudo udevadm control --reload-rules && sudo udevadm trigger
   ```
   Отключите и снова подключите Fifine D6, затем перезапустите OpenDeck.

---

## Первый вход и веб-конфигуратор Studio

Пока аккаунт Twir не подключён, на перетащенной кнопке Twir будет отображаться надпись **SIGN IN**.

1. Кликните по кнопке Twir на сетке вашей деки в **OpenDeck** или **Elgato Stream Deck**.
2. В панели настроек справа (Property Inspector) нажмите **Open Twir Studio Configurator**.
   - В браузере откроется локальная студия **`http://127.0.0.1:38417`** (она работает прямо на вашем компьютере — данные уходят только в сам Twir).
3. В левой панели **Twir Connection**:
   - Оставьте **API Base URL** равным `https://twir.app` (если только вы не используете собственный self-hosted сервер Twir).
   - Поле **OAuth Client ID** оставьте пустым — плагин сам зарегистрирует клиент по OAuth 2.1.
   - Нажмите **Sign in with Twir**.
4. Подтвердите доступ во вкладке Twir, которая откроется в браузере.
   - Через пару секунд индикатор в правом верхнем углу станет зелёным: **Connected as YourName**.
   - Второй индикатор переключится на **Realtime WS** (мгновенные push-обновления) или **REST Polling (fallback)** на более старых серверах Twir.
5. *(Опционально — для модераторов и мульти-каналов)* Выберите нужный канал в списке **Active Channel (X-Channel-ID)** и нажмите **Save**.
6. Выберите любой слот в разделе **Deck Slots**, настройте параметры, цвета и шаблон с живым превью 144×144 и нажмите **Save & Push to Deck**.

> **Совет:** хотите быстро поменять подпись на кнопке, не открывая браузер? Впишите текст прямо в поле **Quick Button Label** в панели Property Inspector.

---

## Автономный режим Studio (`--studio`) — тест без физической деки

Хотите оформить кнопки или нажимать их с **Virtual Web Deck** в браузере без запуска OpenDeck или Elgato Stream Deck? Запустите бинарник плагина напрямую с флагом `--studio`:

- **Linux:**
  ```bash
  ~/.config/opendeck/plugins/app.twir.streamdeck.sdPlugin/bin/twir-streamdeck-plugin-linux-x86_64 --studio
  ```
- **macOS:**
  ```bash
  "$HOME/Library/Application Support/opendeck/plugins/app.twir.streamdeck.sdPlugin/bin/twir-streamdeck-plugin-macos" --studio
  ```
- **Windows (PowerShell):**
  ```powershell
  & "$env:APPDATA\Elgato\StreamDeck\Plugins\app.twir.streamdeck.sdPlugin\bin\twir-streamdeck-plugin-windows-x86_64.exe" --studio
  ```

Откройте **`http://127.0.0.1:38417`** в браузере, нажмите **+ Virtual Slot** для создания кнопок и используйте блок **Virtual Web Deck** внизу страницы:
- **Левый клик** по виртуальной кнопке → **короткое нажатие (Short Press)**.
- **Правый клик** по виртуальной кнопке → **долгое нажатие (Long Press)**.

---

## Частые вопросы и решение проблем (FAQ)

### Браузер не открылся после нажатия «Open Twir Studio Configurator»
Откройте **[http://127.0.0.1:38417](http://127.0.0.1:38417)** вручную в любом браузере. Если порт `38417` уже занят другой программой, плагин автоматически выберет свободный локальный порт — найдите строку `Twir Stream Deck Studio server listening` в логе плагина хост-приложения (или в выводе `stderr`).

### На кнопках написано `SIGN IN` или `OFFLINE`
1. Откройте Studio (`http://127.0.0.1:38417`) и посмотрите на статус в правом верхнем углу.
2. Если там **Not signed in**, нажмите **Sign in with Twir** и завершите авторизацию в браузере.
3. Если вы скопировали `tokens.json` с другого компьютера и видите ошибку `invalid_grant`, нажмите **Sign out** (или удалите `tokens.json`) и войдите заново — в Twir refresh-токены одноразовые ради безопасности.

### Часть кнопок (`TTS Control`, `Donation Goal`, `End Credits`, `Alert Box`, `Stream Info`) показывает `OFFLINE`
Эти эндпоинты и OAuth-подписки GraphQL WebSocket требуют сервер Twir с изменениями из MR `!577`. На более старых self-hosted версиях Twir плагин автоматически переключается на **REST Polling**, поэтому остальные экшены (`Live Stats`, `BRB`, `Song Requests`, `Giveaway`, `Resource Toggle`, `Variable`, `Dudes Safe Mode`, `Custom API`) продолжают спокойно работать.

### Linux: OpenDeck не видит Fifine D6
1. Проверьте, что устройство видно в выводе `lsusb | grep -i 3142:0060`.
2. Перепроверьте `/etc/udev/rules.d/40-opendeck-ampgd6.rules` и выполните `sudo udevadm control --reload-rules && sudo udevadm trigger`.
3. Отключите и снова подключите USB-кабель (если кнопки мерцают, избегайте USB-хабов без собственного питания).
4. Убедитесь, что в OpenDeck установлен аппаратный плагин `opendeck-ampgd6`.

### macOS Gatekeeper блокирует запуск («не удаётся открыть, так как разработчик не подтверждён»)
Неподписанные бинарники сообщества на macOS при первом запуске могут вызывать предупреждение Gatekeeper. Один раз снимите атрибут карантина с папки плагина в Терминале:

```bash
# Для Elgato Stream Deck:
xattr -dr com.apple.quarantine "$HOME/Library/Application Support/com.elgato.StreamDeck/Plugins/app.twir.streamdeck.sdPlugin"

# Для OpenDeck:
xattr -dr com.apple.quarantine "$HOME/Library/Application Support/opendeck/plugins/app.twir.streamdeck.sdPlugin"
```

После этого перезапустите Elgato Stream Deck или OpenDeck.

### Windows SmartScreen показывает «Система Windows защитила ваш компьютер»
При первом запуске нового релиза Windows SmartScreen может показать предупреждение, так как бинарник пока не подписан EV-сертификатом. Нажмите **Подробнее (More info)** → **Выполнить в любом случае (Run anyway)** (или откройте свойства `twir-streamdeck-plugin-windows-x86_64.exe` правой кнопкой → поставьте галочку **Разблокировать / Unblock** → **OK**). Подлинность файлов всегда можно сверить по `SHA256SUMS.txt`, приложенному к каждому релизу на GitHub.

### На кнопках отображаются пустые квадратики вместо текста (Linux)
Установите стандартный системный шрифт с поддержкой латиницы и кириллицы (например, `DejaVu Sans`, `Noto Sans` или `Inter`) через менеджер пакетов, либо укажите шрифт в `visual.font_family` в `config.json`.

### Нужны подробные логи для баг-репорта?
Запустите плагин или OpenDeck с переменной окружения `RUST_LOG=debug`. Логи пишутся строго в `stderr` и никогда не содержат OAuth-токенов.

---

## Вариант B: Сборка из исходников (для разработчиков)

### Требования

- [Rust](https://www.rust-lang.org/tools/install) (edition 2024; рекомендуется последний stable)
- Системные шрифты (`DejaVu Sans`, `Inter` или `Noto Sans` — подхватываются автоматически через `fontdb`)

### Сборка, тестирование и локальная установка

```bash
git clone https://github.com/twirapp/streamdeck.git twir-streamdeck
cd twir-streamdeck

# Запуск всех изолированных юнит- и HTTP-тестов
cargo test --workspace

# Релизная сборка, генерация статических иконок и установка в OpenDeck
./scripts/install-opendeck.sh
```

Скрипт `install-opendeck.sh` сам определяет Linux (`x86_64`) или macOS, собирает `twir-streamdeck-plugin` и `twir-render-icons`, перегенерирует `plugin/icons/*.png` и устанавливает `app.twir.streamdeck.sdPlugin` в папку плагинов OpenDeck (путь можно переопределить через `OPENDECK_PLUGINS_DIR=...`, а профиль сборки — через `BUILD_PROFILE=debug`).

### Полезные команды разработчика

| Команда                                                                        | Назначение                                                               |
| ------------------------------------------------------------------------------ | ------------------------------------------------------------------------ |
| `cargo test --workspace`                                                       | Запустить все юнит- и интеграционные тесты во всех 4 крейтах             |
| `cargo clippy --workspace --all-targets -- -D warnings`                        | Строгая проверка линтером по всем целям                                  |
| `cargo fmt --all --check`                                                      | Проверить форматирование `rustfmt`                                       |
| `./scripts/install-opendeck.sh`                                                | Релизная сборка + рендер статических иконок + установка в OpenDeck       |
| `BUILD_PROFILE=debug ./scripts/install-opendeck.sh`                            | Быстрая debug-сборка и переустановка во время локальной разработки       |
| `cargo run -p twir-deck-openaction --bin twir-render-icons -- plugin/icons`    | Перегенерировать статические PNG-иконки в `plugin/icons/`                |
| `cargo run -p twir-deck-openaction --bin twir-streamdeck-plugin -- --studio`   | Запустить автономный веб-конфигуратор и Virtual Deck без OpenDeck        |
