[English](../../README.md) | **Русский (Быстрый старт)**

# Twir Stream Deck — Быстрый старт

Управляйте оверлеями, алертами, TTS, Song Requests, розыгрышами, пресетами стрима, счётчиками и живой статистикой **[Twir](https://twir.app)** прямо со Stream Deck — без Python, Node.js и консоли.

## Поддерживаемые устройства

Плагин работает в **Elgato Stream Deck** (Windows / macOS) и **[OpenDeck](https://github.com/nekename/OpenDeck)** (Linux / Windows / macOS):

- **Elgato Stream Deck** (Mini, MK.2, XL, Neo, Stream Deck+, Pedal)
- **Fifine AmpliGame D6** (через OpenDeck)
- **Loupedeck**, **Ajazz / Mirabox / StreamDock** и любые деки с поддержкой OpenDeck
- **Virtual Web Deck** в браузере — можно настраивать и нажимать кнопки даже без физической деки

---

## Установка в 3 шага (из GitHub Releases)

1. **Скачайте последний релиз** на странице [GitHub Releases](https://github.com/twirapp/streamdeck/releases/latest):
   - **Для Elgato Stream Deck (Windows / macOS):** скачайте `app.twir.streamdeck-vX.Y.Z.streamDeckPlugin` и откройте файл двойным кликом → нажмите **Install**.
   - **Для OpenDeck (Linux / Windows / macOS):** скачайте `app.twir.streamdeck-vX.Y.Z.sdPlugin.zip`, откройте OpenDeck → **Plugins** → **Install from File** (или распакуйте папку `app.twir.streamdeck.sdPlugin` в каталог плагинов OpenDeck) и перезапустите OpenDeck.
2. **Перетащите любую кнопку из категории Twir** на слот вашей деки (доступно 13 экшенов: Live Stats, BRB Timer, Song Requests, TTS Control, Stream Info Preset, Donation Goal, End Credits, Alert Box, Giveaway, Resource Toggle, Variable Counter, Dudes Safe Mode, Custom REST API).
3. **Войдите в Twir через браузер:**
   - Кликните по кнопке в OpenDeck / Elgato и нажмите **Open Twir Studio Configurator** в панели настроек справа.
   - Откроется локальная студия **`http://127.0.0.1:38417`**.
   - Нажмите **Sign in with Twir** и подтвердите доступ в браузере.
   - *(Опционально)* Если вы модератор или управляете несколькими каналами, выберите нужный канал в списке **Active Channel (X-Channel-ID)** и нажмите **Save**.

---

## Настройка Fifine AmpliGame D6 на Linux (OpenDeck)

1. Установите в OpenDeck аппаратный плагин для D6: `st.lynx.plugins.opendeck-ampgd6.sdPlugin`.
2. Убедитесь, что система видит деку (`3142:0060`):
   ```bash
   lsusb | grep -i 3142:0060
   ```
3. Создайте udev-правило для доступа без `root` и примените его:
   ```bash
   sudo tee /etc/udev/rules.d/40-opendeck-ampgd6.rules >/dev/null <<'EOF'
   SUBSYSTEM=="hidraw", ATTRS{idVendor}=="3142", ATTRS{idProduct}=="0060", MODE="0660", GROUP="plugdev", TAG+="uaccess"
   SUBSYSTEM=="usb", ATTRS{idVendor}=="3142", ATTRS{idProduct}=="0060", MODE="0660", GROUP="plugdev", TAG+="uaccess"
   EOF
   sudo udevadm control --reload-rules && sudo udevadm trigger
   ```
4. Переподключите USB-кабель деки и перезапустите OpenDeck.

---

## Частые вопросы

- **macOS пишет, что разработчик не проверен (Gatekeeper):** снимите карантин с папки плагина одной командой в Терминале и перезапустите Elgato / OpenDeck:
  ```bash
  xattr -dr com.apple.quarantine "$HOME/Library/Application Support/com.elgato.StreamDeck/Plugins/app.twir.streamdeck.sdPlugin"
  # или для OpenDeck:
  xattr -dr com.apple.quarantine "$HOME/Library/Application Support/opendeck/plugins/app.twir.streamdeck.sdPlugin"
  ```
- **Windows SmartScreen:** нажмите **Подробнее (More info)** → **Выполнить в любом случае (Run anyway)** или разблокируйте `.exe` в свойствах файла. Контрольные суммы доступны в `SHA256SUMS.txt` каждого релиза.
- **Кнопка показывает `SIGN IN`:** откройте `http://127.0.0.1:38417` и нажмите **Sign in with Twir**.
- **Автономный режим без деки (`--studio`):** запустите бинарник плагина с флагом `--studio`, откройте `http://127.0.0.1:38417` и используйте встроенную **Virtual Web Deck** (левый клик — короткое нажатие, правый клик — долгое).

---

## Примеры раскладок и подробная документация

Готовые раскладки на 6 и 15 кнопок и пошаговые рецепты настройки каждого экшена (счётчик смертей, BRB с отсчётом `MM:SS`, кнопка паники TTS, смена категории стрима в 1 клик, розыгрыши, донат-цель и др.) собраны в основной документации на английском:

- **[Examples & Recipes Cookbook](../examples.md)** — готовые раскладки и рецепты кнопок
- **[Getting Started (EN)](../getting-started.md)** — полная инструкция по установке, сборке из исходников и устранению проблем
- **[Actions & Visual Templates](../actions.md)** — справочник всех 13 экшенов, 5 SVG-шаблонов, 21 иконки и `{{placeholder}}`
- **[Configuration & OAuth](../configuration.md)** — `config.json`, OAuth 2.1 + PKCE, self-hosted Twir и мульти-канал
- **[Architecture](../architecture.md)** и **[API & Protocols](../api.md)** — для разработчиков
