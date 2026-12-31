[English](README.md) | **Русский**

# Twir Stream Deck

Управляйте оверлеями, алертами, TTS, Song Requests, розыгрышами, пресетами стрима, счётчиками и живой статистикой канала **[Twir](https://twir.app)** прямо со Stream Deck — с живым обновлением кнопок, встроенным **веб-конфигуратором Studio** и без лишних зависимостей (Python и Node.js не нужны).

## Быстрый старт (3 шага — без консоли и кода)

1. **Скачайте и установите последний релиз** со страницы **[GitHub Releases](https://github.com/twirapp/streamdeck/releases/latest)**:
   - **Elgato Stream Deck (Windows / macOS):** скачайте `app.twir.streamdeck-vX.Y.Z.streamDeckPlugin` и **откройте файл двойным кликом** для установки.
   - **OpenDeck (Linux / Windows / macOS — Fifine AmpliGame D6, Loupedeck, StreamDock, Elgato):** скачайте `app.twir.streamdeck-vX.Y.Z.sdPlugin.zip`, откройте OpenDeck → **Plugins** → **Install from File** (или распакуйте `app.twir.streamdeck.sdPlugin/` в папку `plugins`) и перезапустите OpenDeck.
2. **Перетащите кнопку Twir и войдите в аккаунт:**
   - Перетащите любой экшен из категории **Twir** на слот вашей деки.
   - Нажмите **Open Twir Studio Configurator** в правой панели, затем нажмите **Sign in with Twir** в браузере (`http://127.0.0.1:38417`).
3. **Настройте первые кнопки:**
   - Меняйте подписи, цвета, иконки и шаблоны с живым предпросмотром — или за секунды скопируйте готовые раскладки и рецепты кнопок.

**С чего начать:**
- **[Руководство по установке и запуску](docs/ru/getting-started.md)** — пошаговая установка, настройка **Fifine AmpliGame D6** на Linux (`udev`), macOS Gatekeeper / Windows SmartScreen, режим `--studio` (Virtual Web Deck) и FAQ
- **[Книга примеров и рецептов](docs/ru/examples.md)** — готовые раскладки на 6 и 15 кнопок + 12 рецептов для Studio (зрители, таймер BRB на 5 минут, кнопка паники TTS, пресеты стрима, счётчик смертей, Song Requests, цель донатов, розыгрыши, алерты и др.)

---

## Поддерживаемые устройства

- **Elgato Stream Deck** (Mini, MK.2, XL, Neo, Stream Deck+, Pedal) на Windows и macOS
- **Fifine AmpliGame D6**, **Loupedeck**, **Razer Stream Controller**, **Ajazz / Mirabox / StreamDock** через [OpenDeck](https://github.com/nekename/OpenDeck) на Linux, Windows и macOS
- **Virtual Web Deck** в браузере (можно оформлять и нажимать кнопки даже без физического устройства)

## Чем можно управлять

- **13 встроенных экшенов Twir** — живые метрики, таймер BRB `MM:SS`, Song Requests, мьют/громкость TTS, пресеты названия и игры в 1 клик, шкала цели донатов, запуск End Credits, мьют/тест Alert Box, розыгрыши, переключатели команд/таймеров/ключевых слов/событий, счётчики и скрипты переменных, Dudes Safe Mode и произвольные запросы к REST API (все совместимы с **Multi-Actions**).
- **Обновление в реальном времени и гибкий дизайн** — мгновенная синхронизация через GraphQL WebSocket (с автопереходом на REST-опрос), 5 SVG-шаблонов, 21 векторная иконка, живые переменные `{{placeholder}}` и цвета по состояниям.
- **Безопасность и гибкость** — вход по OAuth 2.1 + PKCE в один клик, приватное локальное хранилище (`0600`), переключение каналов для модераторов (`X-Channel-ID`) и поддержка self-hosted Twir.

<details>
<summary><strong>Все 13 встроенных экшенов (полная таблица)</strong></summary>

| Экшен                                      | Что делает                                                                                 | Крутилка / Энкодер |
| ------------------------------------------ | ------------------------------------------------------------------------------------------ | ------------------ |
| **Live Stats KPI**                         | Онлайн-зрители, аптайм стрима, фолловеры, сообщения в чате, сабы или смайлы                | —                  |
| **BRB Timer**                              | Запуск/остановка оверлея «Скоро вернусь» с живым таймером `MM:SS` прямо на кнопке          | —                  |
| **Song Requests**                          | Play/Pause, Skip, Play Next, Громкость ±, очистка очереди и отображение текущего трека     | Громкость + Play   |
| **TTS Control**                            | Вкл/выкл TTS, авточтение сообщений чата и регулировка громкости TTS                        | Громкость + Mute   |
| **Stream Info Preset**                     | Смена названия и категории/игры стрима в одно нажатие (подсвечивается зелёным, когда активен) | —                |
| **Donation Goal**                          | Живая шкала цели сборов; нажатие добавляет `+step`, удержание вычитает `-step`, крутилка меняет сумму | Шаг ±step |
| **End Credits Roll**                       | Запуск финальных титров Twir End Credits в конце стрима                                    | —                  |
| **Alert Box**                              | Мьют/анмьют Alert Box или отправка живого тестового алерта в оверлей                       | —                  |
| **Giveaway**                               | Старт/стоп розыгрыша со счётчиком участников в реальном времени; удержание выбирает победителя | —              |
| **Event / Command / Timer / Keyword Toggle** | Включение и отключение любого Event, Command, Timer или Keyword с живой синхронизацией ON/OFF | —              |
| **Variable Counter / Script**              | Увеличение/уменьшение счётчиков (смерти, победы), установка значения или запуск JS-скриптов | Шаг ±step         |
| **Dudes Safe Mode**                        | Экстренное включение/выключение Safe Mode для кастомных спрайтов Twir Dudes в одно нажатие | —                  |
| **Custom Twir REST Action**                | Вызов любого эндпоинта Twir REST API с выводом значения из JSON-ответа на кнопку           | —                  |

</details>

---

## Подробная документация и раздел для разработчиков

| Руководство                                                       | Содержание                                                                                               |
| ----------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------- |
| [Быстрый старт и установка](docs/ru/getting-started.md)           | Установка из релизов (Elgato и OpenDeck), настройка Fifine D6, OAuth-вход, `--studio`, частые вопросы    |
| [Книга примеров и рецептов](docs/ru/examples.md)                  | Готовые раскладки на 6 и 15 кнопок + 12 пошаговых рецептов для Studio                                    |
| [Экшены и визуальные шаблоны](docs/ru/actions.md)                 | Полный справочник всех 13 экшенов, 5 SVG-шаблонов, 21 иконки, состояний и переменных `{{vars}}`          |
| [Конфигурация и OAuth](docs/ru/configuration.md)                  | `config.json`, `tokens.json`, переменные окружения, OAuth 2.1 + PKCE и self-hosted Twir                  |
| [Архитектура](docs/ru/architecture.md)                            | Крейты воркспейса, поток событий, кросс-дековый `ButtonSlot`, GraphQL WS realtime и SVG-рендерер         |
| [API и протоколы](docs/ru/api.md)                                 | Локальный Studio HTTP API, команды Property Inspector, Twir REST API и GraphQL WS                        |
| [Дорожная карта и бэклог](docs/ru/backlog.md)                     | Реализованные этапы и ближайшие планы развития                                                           |
| [English Documentation](README.md)                                | Full English README and documentation suite (`docs/`)                                                    |

<details>
<summary><strong>Сборка из исходников и информация для разработчиков</strong></summary>

Большинству пользователей достаточно скачать готовый релиз выше. Если вы хотите собрать плагин самостоятельно, установите [Rust](https://www.rust-lang.org/tools/install) (edition 2024, актуальный stable):

- **Стек:** Rust Cargo workspace (`twir-deck-core`, `twir-deck-render`, `twir-deck-server`, `twir-deck-openaction`), `openaction`, `axum`, `reqwest` (`rustls`), `tokio-tungstenite`, `resvg` + `tiny-skia`. Без внешних рантаймов.

```bash
git clone https://github.com/twirapp/streamdeck.git twir-streamdeck
cd twir-streamdeck
cargo test --workspace
./scripts/install-opendeck.sh
```

Чтобы протестировать веб-конфигуратор Studio и виртуальную деку (Virtual Web Deck) без физического устройства:

```bash
cargo run -p twir-deck-openaction --bin twir-streamdeck-plugin -- --studio
```

Подробные команды разработчика, границы крейтов и правила разработки описаны в [docs/ru/getting-started.md](docs/ru/getting-started.md#вариант-b-сборка-из-исходников-для-разработчиков), [docs/ru/architecture.md](docs/ru/architecture.md) и [AGENTS.md](AGENTS.md).

</details>
