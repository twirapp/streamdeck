# Экшены и визуальная кастомизация

Все 8 экшенов объявлены в `plugin/manifest.json` под плагином `app.twir.streamdeck` с флагами:

- `"DisableAutomaticStates": true` — внешний вид целиком рендерит `twir-deck-render` (нативные заголовки OpenDeck очищаются, чтобы не перекрывать SVG-типографику).
- `"SupportedInMultiActions": true` — любой экшен можно вставлять в штатные Multi-Action последовательности OpenDeck / Elgato (например: переключить сцену OBS + запустить Twir BRB одной кнопкой).

## Справочник экшенов

| Экшен (название)              | UUID                                   | Контроллеры       | Короткое нажатие                         | Долгое нажатие (`long_press_ms`) | Поворот / нажатие энкодера       |
| ----------------------------- | -------------------------------------- | ----------------- | ---------------------------------------- | -------------------------------- | -------------------------------- |
| **BRB Start / Stop**          | `app.twir.streamdeck.brb`              | Keypad            | Переключить BRB Start / Stop             | Принудительный `brb_stop`        | —                                |
| **Song Requests**             | `app.twir.streamdeck.song-requests`    | Keypad, Encoder   | Действие выбранного `mode`               | `long_press_mode` (по дефолту `skip`) | Громкость `±volume_step` / Play-Pause |
| **Dudes Safe Mode**           | `app.twir.streamdeck.dudes-safe-mode`  | Keypad            | Переключить Safe Mode (ON / OFF)         | То же                            | —                                |
| **Event / Command / Timer**   | `app.twir.streamdeck.toggle`           | Keypad            | Вкл/выкл выбранный Event, Command или Timer | То же                         | —                                |
| **Variable Counter / Script** | `app.twir.streamdeck.variable`         | Keypad, Encoder   | `increment` / `decrement` / `set_value` / `evaluate_script` | Сброс в `0` (если `long_press_reset: true`) | `±step` на тик / выполнить `mode` |
| **Custom Twir REST Action**   | `app.twir.streamdeck.custom-api`       | Keypad            | Произвольный REST-запрос к Twir API      | То же                            | —                                |
| **Dashboard Stats KPI**       | `app.twir.streamdeck.dashboard-stats`  | Keypad            | Принудительное обновление статистики     | То же                            | —                                |
| **Bot Platform Toggle**       | `app.twir.streamdeck.bot-toggle`       | Keypad            | Вкл/выкл бота Twir на выбранной платформе| То же                            | —                                |

### Детали `ActionConfig` (`crates/twir-deck-core/src/slot.rs`)

- **`brb`** — `minutes` (по умолчанию `5`), `text` (по умолчанию `"AFK FOR"` в пресете), `long_press_stops` (`true`).
- **`song_requests`** — `mode`: `play_pause` | `skip` | `play_next` | `volume_up` | `volume_down` | `clear_queue` | `current_track`; `volume_step` (`10`); `long_press_mode` (`Option<SongRequestMode>`). В режиме `current_track` нажатие переключает Play/Pause.
- **`dudes_safe_mode`** — без параметров; читает текущую политику (`GET /v1/channels/overlays/dudes/policy`) и инвертирует `safe_mode`.
- **`toggle_resource`** — `target_kind`: `event` | `command` | `timer`; `target_id` (UUID из автодополнения студии); `target_name`. Для команд и таймеров выполняется безопасный read-modify-write, сохраняющий все поля схемы Twir.
- **`variable`** — `mode`: `increment` | `decrement` | `set_value` | `evaluate_script`; `variable_id`; `variable_name`; `step` (`1`); `set_value`; `script` (JS-код для `POST /v1/variables/evaluate`); `long_press_reset` (`bool`).
- **`custom_api`** — `method` (`GET`/`POST`/`PUT`/`PATCH`/`DELETE`), `path` (например `/v1/events`), `body_json` (опциональный JSON), `value_json_path` — экстрактор скалярного значения из ответа (поддерживает JSON Pointer `/data/viewers` и dot-нотацию `$.data.items.0.title` / `data.viewers`).
- **`dashboard_stats`** — `metric`: `viewers` | `followers` | `messages` | `subs` | `emotes`. Числа `>= 10 000` компактно форматируются (`12.4K`, `1.2M`).
- **`bot_toggle`** — `platform` (`"TWITCH"`, `"KICK"`, `"VK_VIDEO_LIVE"`, `"YOUTUBE"` — сравнение регистронезависимое).

## Шаблоны кнопок (`TemplateKind`)

Выбираются в `visual.template` (`crates/twir-deck-render/src/templates.rs`):

| Значение     | Назначение                                                                               |
| ------------ | ---------------------------------------------------------------------------------------- |
| `icon_label` | Иконка + заголовок + подзаголовок + угловой бейдж (универсальный шаблон)                 |
| `toggle`     | Индикатор состояния ON/OFF с акцентом, иконкой, заголовком и статусом                    |
| `counter`    | Крупное числовое/текстовое значение (`primary_value`) + подпись и иконка (KPI, счётчики) |
| `progress`   | Кольцевая/полосная шкала прогресса (`runtime.progress` в диапазоне `0.0..=1.0`, громкость)|
| `custom_svg` | Полностью пользовательский SVG (`visual.custom_svg`) с интерполяцией `{{placeholder}}`   |

## Состояния и дефолтные палитры (`ButtonStateKind`)

Любая кнопка находится в одном из 5 состояний. Для каждого состояния можно переопределить цвета (`bg_color`, `bg_gradient_end`, `accent_color`, `text_color`, `border_color`), `icon`, `label` и `subtitle` в `visual.states.<state>`:

| Состояние | Когда активно                                   | Фон (градиент)          | Акцент / рамка |
| --------- | ----------------------------------------------- | ----------------------- | -------------- |
| `idle`    | Обычное неактивное состояние                    | `#181B24` → `#11131A`   | `#7C6CFF` / `#2B3142` |
| `active`  | Включено / играет трек / стрим онлайн / BRB ON  | `#221C44` → `#14112B`   | `#2EE59D` |
| `offline` | Нет OAuth-сессии или эндпоинт вернул `404`      | `#17181C` → `#121316`   | `#5E6472` / `#272A33` |
| `loading` | Выполняется операция                            | `#1D2230` → `#141824`   | `#F5B841` |
| `error`   | Ошибка API или конфигурации                     | `#32151A` → `#1F0D11`   | `#FF5C72` |

## Плейсхолдеры (`{{placeholder}}`)

Подставляются в `label`, `subtitle`, `badge` и `custom_svg`. Неизвестные ключи заменяются пустой строкой, а значения автоматически экранируются через `xml_escape`.

| Плейсхолдер         | Источник (экшен)     | Пример значения         |
| ------------------- | -------------------- | ----------------------- |
| `{{brb.status}}`    | BRB                  | `OFF`, `5m`             |
| `{{brb.minutes}}`   | BRB                  | `5`                     |
| `{{song.title}}`    | Song Requests        | `Lofi Beats`, `No track`|
| `{{song.volume}}`   | Song Requests        | `65`                    |
| `{{song.status}}`   | Song Requests        | `PLAY`, `PAUSE`, `IDLE` |
| `{{song.queue}}`    | Song Requests        | `0`                     |
| `{{dudes.safe_mode}}`| Dudes Safe Mode     | `SAFE ON`, `OFF`        |
| `{{target.name}}`   | Toggle Resource      | Имя ивента/команды/таймера |
| `{{target.state}}`  | Toggle Resource      | `ON`, `OFF`, `SETUP`, `404` |
| `{{var.name}}`      | Variable             | `deaths`                |
| `{{var.value}}`     | Variable             | `42`                    |
| `{{custom.value}}`  | Custom API           | Значение по JSONPath или `OK` |
| `{{stats.viewers}}` | Dashboard Stats      | `142`                   |
| `{{stats.followers}}`| Dashboard Stats     | `3500`                  |
| `{{stats.messages}}`| Dashboard Stats      | `912`                   |
| `{{stats.subs}}`    | Dashboard Stats      | `48`                    |
| `{{stats.emotes}}`  | Dashboard Stats      | `230`                   |
| `{{stats.title}}`   | Dashboard Stats      | Заголовок стрима        |
| `{{stats.category}}`| Dashboard Stats      | Категория / игра        |
| `{{bot.state}}`     | Bot Platform Toggle  | `ON`, `OFF`             |
| `{{status}}`        | Любой (offline)      | `SIGN IN`               |
| `{{error}}`         | Любой (error)        | Текст последней ошибки  |

## Встроенные иконки

Определены в `crates/twir-deck-render/src/icons.rs` (векторные `24×24`, окрашиваются цветом акцента):

`twir`, `bolt`, `clock` (`brb`), `play_pause` (`music`), `play`, `pause`, `skip` (`next`), `volume_up` (`volume`), `volume_down`, `trash` (`clear`), `shield` (`safe`, `dudes`), `toggle` (`power`), `hash` (`counter`, `variable`), `code` (`api`, `terminal`), `chart` (`stats`), `bot`.

### Заметка по `custom_svg`

При `visual.template = "custom_svg"` рендерер берёт разметку из `visual.custom_svg`, подставляет `{{placeholder}}` и растеризует в `resvg`. Рекомендуется использовать `viewBox="0 0 144 144"`, системные шрифты (без внешних `@import`/URL) и помнить, что для `ImageFormat::JpegRotated180` (будущий Direct HID для Fifine D6) итоговая картинка автоматически переворачивается на 180°.
