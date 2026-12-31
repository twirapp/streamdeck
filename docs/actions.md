# Экшены и визуальная кастомизация

Все 13 экшенов объявлены в `plugin/manifest.json` под плагином `app.twir.streamdeck` с флагами:

- `"DisableAutomaticStates": true` — внешний вид целиком рендерит `twir-deck-render` (нативные заголовки OpenDeck очищаются, чтобы не перекрывать SVG-типографику).
- `"SupportedInMultiActions": true` — любой экшен можно вставлять в штатные Multi-Action последовательности OpenDeck / Elgato (например: переключить сцену OBS + запустить Twir BRB одной кнопкой).

## Справочник экшенов

| Экшен (название)              | UUID                                   | Контроллеры       | Короткое нажатие                                         | Долгое нажатие (`long_press_ms`)          | Поворот / нажатие энкодера               |
| ----------------------------- | -------------------------------------- | ----------------- | -------------------------------------------------------- | ----------------------------------------- | ---------------------------------------- |
| **Live Stats KPI**            | `app.twir.streamdeck.dashboard-stats`  | Keypad            | Принудительное обновление статистики                     | То же                                     | —                                        |
| **BRB Timer**                 | `app.twir.streamdeck.brb`              | Keypad            | Переключить BRB Start / Stop (живой отсчёт `MM:SS`)      | Принудительный `brb_stop`                 | —                                        |
| **Song Requests**             | `app.twir.streamdeck.song-requests`    | Keypad, Encoder   | Действие выбранного `mode`                               | `long_press_mode` (по дефолту `skip`)     | Громкость `±volume_step` / Play-Pause    |
| **TTS Control**               | `app.twir.streamdeck.tts`              | Keypad, Encoder   | `toggle_enabled` / `toggle_auto_read` / `volume_up/down` | `long_press_mode` (по дефолту `toggle_auto_read`) | Громкость TTS `±volume_step` / Toggle |
| **Stream Info Preset**        | `app.twir.streamdeck.stream-info`      | Keypad            | Применить заголовок и/или категорию (`PATCH stream-info`)| То же                                     | —                                        |
| **Donation Goal**             | `app.twir.streamdeck.donation-goal`    | Keypad, Encoder   | Добавить `+step` к активной цели                         | Вычесть `-step` (если `long_press_subtracts`) | `±step` на тик / добавить `+step`    |
| **End Credits Roll**          | `app.twir.streamdeck.end-credits`      | Keypad            | Запустить прокрутку титров (`end-credits/roll`)          | То же                                     | —                                        |
| **Alert Box**                 | `app.twir.streamdeck.alert-box`        | Keypad            | Вкл/выкл Alert Box или отправить live preview            | Live test preview (если `long_press_preview`) | —                                    |
| **Giveaway**                  | `app.twir.streamdeck.giveaway`         | Keypad            | Старт/стоп розыгрыша (или выбор победителя)              | Выбрать победителя (`choose-winners`)     | —                                        |
| **Resource Toggle**           | `app.twir.streamdeck.toggle`           | Keypad            | Вкл/выкл выбранный Event, Command, Timer или Keyword     | То же                                     | —                                        |
| **Variable Counter / Script** | `app.twir.streamdeck.variable`         | Keypad, Encoder   | `increment` / `decrement` / `set_value` / `evaluate_script` | Сброс в `0` (если `long_press_reset: true`) | `±step` на тик / выполнить `mode`     |
| **Dudes Safe Mode**           | `app.twir.streamdeck.dudes-safe-mode`  | Keypad            | Переключить Safe Mode (ON / OFF)                         | То же                                     | —                                        |
| **Custom Twir REST Action**   | `app.twir.streamdeck.custom-api`       | Keypad            | Произвольный REST-запрос к Twir API                      | То же                                     | —                                        |

### Детали `ActionConfig` (`crates/twir-deck-core/src/slot.rs`)

- **`dashboard_stats`** — `metric`: `viewers` | `uptime` | `followers` | `messages` | `subs` | `emotes`. Получает живые обновления по GraphQL-подписке `dashboardStats` (с фоллбэком на `GET /v1/dashboard/stats`). Числа `>= 10 000` компактно форматируются (`12.4K`, `1.2M`).
- **`brb`** — `minutes` (по умолчанию `5`), `text` (по умолчанию `"AFK FOR"` в пресете), `long_press_stops` (`true`). Гидратируется через `GET /v1/channels/overlays/brb/state`, получает мгновенные события `overlaysBeRightBackStart` / `overlaysBeRightBackStop` и локально тикает обратный отсчёт `MM:SS` (или `+MM:SS` при опоздании) раз в секунду без сетевых запросов.
- **`song_requests`** — `mode`: `play_pause` | `skip` | `play_next` | `volume_up` | `volume_down` | `clear_queue` | `current_track`; `volume_step` (`10`); `long_press_mode` (`Option<SongRequestMode>`). Живые обновления идут по `songRequestPlaybackState`, `songRequestQueueUpdated` и `nowPlayingCurrentTrack`.
- **`tts_control`** — `mode`: `toggle_enabled` | `toggle_auto_read` | `volume_up` | `volume_down`; `volume_step` (`10`); `long_press_mode` (в пресете `toggle_auto_read`). Работает через `GET`/`PATCH /v1/channels/overlays/tts` + подписку `overlaysTTS`.
- **`stream_info_preset`** — `platform`: `twitch` | `kick` | `vk_video_live`; `title`; `category_id`; `category_name`. Применяет пресет через `PATCH /v1/channels/stream-info` и подсвечивает кнопку состоянием `Active`, когда текущий заголовок/категория из `dashboardStats` совпадают с пресетом.
- **`donation_goal`** — `step` (строка десятичной суммы, по умолчанию `"5"`), `long_press_subtracts` (`true`). Отображает прогресс-бар (`TemplateKind::Progress`) и обновляется в реальном времени по подписке `overlaysDonationGoal`.
- **`end_credits`** — без параметров; читает статус включённости (`GET /v1/channels/overlays/end-credits`) и запускает титры (`POST /v1/channels/overlays/end-credits/roll`).
- **`alert_box`** — `alert_box_id`, `alert_box_name`, `mode`: `toggle_enabled` | `preview`, `event_type` (по умолчанию `"FOLLOW"`), `long_press_preview` (`true`). Переключает состояние через `PATCH /v1/alert-boxes/{id}` и отправляет живые тестовые алерты через `POST /v1/alert-boxes/{id}/preview` с `deliver_to_overlay: true`.
- **`giveaway`** — `giveaway_id` (если пуст — используется последний розыгрыш канала), `giveaway_name`, `mode`: `toggle_start_stop` | `choose_winner`, `long_press_choose_winner` (`true`). Показывает живой счётчик участников из `GET /v1/giveaways/{id}/participants` и подписки `giveawaysParticipants`.
- **`toggle_resource`** — `target_kind`: `event` | `command` | `timer` | `keyword`; `target_id` (UUID из автодополнения студии); `target_name`. Для команд, таймеров и ключевых слов выполняется безопасный read-modify-write, сохраняющий все поля схемы Twir.
- **`variable`** — `mode`: `increment` | `decrement` | `set_value` | `evaluate_script`; `variable_id`; `variable_name`; `step` (`1`); `set_value`; `script` (JS-код для `POST /v1/variables/evaluate`); `long_press_reset` (`bool`).
- **`dudes_safe_mode`** — без параметров; читает текущую политику (`GET /v1/channels/overlays/dudes/policy`) и инвертирует `safe_mode`.
- **`custom_api`** — `method` (`GET`/`POST`/`PUT`/`PATCH`/`DELETE`), `path` (например `/v1/events`), `body_json` (опциональный JSON), `value_json_path` — экстрактор скалярного значения из ответа (JSON Pointer `/data/viewers` или dot-нотация `$.data.items.0.title`).

## Шаблоны кнопок (`TemplateKind`)

Выбираются в `visual.template` (`crates/twir-deck-render/src/templates.rs`):

| Значение     | Назначение                                                                               |
| ------------ | ---------------------------------------------------------------------------------------- |
| `icon_label` | Иконка + заголовок + подзаголовок + угловой бейдж (универсальный шаблон)                 |
| `toggle`     | Индикатор состояния ON/OFF с акцентом, иконкой, заголовком и статусом                    |
| `counter`    | Крупное числовое/текстовое значение (`primary_value`) + подпись и иконка (KPI, счётчики) |
| `progress`   | Полосная шкала прогресса (`runtime.progress` в диапазоне `0.0..=1.0`: цель, громкость)   |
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

| Плейсхолдер              | Источник (экшен)     | Пример значения                |
| ------------------------ | -------------------- | ------------------------------ |
| `{{brb.status}}`         | BRB Timer            | `OFF`, `04:30`, `+00:12`       |
| `{{brb.remaining}}`      | BRB Timer            | `04:30`, `5m`                  |
| `{{brb.minutes}}`        | BRB Timer            | `5`                            |
| `{{song.title}}`         | Song Requests        | `Lofi Beats`, `No track`       |
| `{{song.artist}}`        | Song Requests        | `FM-84`                        |
| `{{song.volume}}`        | Song Requests        | `65`                           |
| `{{song.status}}`        | Song Requests        | `PLAY`, `PAUSE`, `NOW`, `IDLE` |
| `{{song.queue}}`         | Song Requests        | `3`                            |
| `{{tts.status}}`         | TTS Control          | `ON`, `OFF`                    |
| `{{tts.auto_read}}`      | TTS Control          | `AUTO ON`, `AUTO OFF`          |
| `{{tts.volume}}`         | TTS Control          | `75`                           |
| `{{tts.voice}}`          | TTS Control          | `en-US`                        |
| `{{stream.title}}`       | Stream Info Preset   | Заголовок стрима               |
| `{{stream.category}}`    | Stream Info Preset   | `Just Chatting`                |
| `{{stream.status}}`      | Stream Info Preset   | `ACTIVE`, `APPLY`, `APPLIED`   |
| `{{goal.title}}`         | Donation Goal        | `New Mic`                      |
| `{{goal.current}}`       | Donation Goal        | `65`                           |
| `{{goal.target}}`        | Donation Goal        | `100`                          |
| `{{goal.currency}}`      | Donation Goal        | `USD`                          |
| `{{goal.percent}}`       | Donation Goal        | `65%`                          |
| `{{credits.status}}`     | End Credits          | `READY`, `ROLLING`, `DISABLED` |
| `{{credits.title}}`      | End Credits          | Заголовок титров               |
| `{{alertbox.name}}`      | Alert Box            | `Main Alerts`                  |
| `{{alertbox.status}}`    | Alert Box            | `LIVE`, `MUTED`, `SENT FOLLOW` |
| `{{giveaway.name}}`      | Giveaway             | `!join`                        |
| `{{giveaway.status}}`    | Giveaway             | `ACTIVE`, `STOPPED`, `WINNER`  |
| `{{giveaway.participants}}` | Giveaway          | `42`                           |
| `{{giveaway.winner}}`    | Giveaway             | `Alice`                        |
| `{{dudes.safe_mode}}`    | Dudes Safe Mode      | `SAFE ON`, `OFF`               |
| `{{target.name}}`        | Resource Toggle      | Имя ивента/команды/таймера/ключа |
| `{{target.state}}`       | Resource Toggle      | `ON`, `OFF`, `SETUP`, `404`    |
| `{{var.name}}`           | Variable             | `deaths`                       |
| `{{var.value}}`          | Variable             | `42`                           |
| `{{custom.value}}`       | Custom API           | Значение по JSONPath или `OK`  |
| `{{stats.viewers}}`      | Live Stats           | `142`                          |
| `{{stats.uptime}}`       | Live Stats           | `1h35m`, `OFF`                 |
| `{{stats.live}}`         | Live Stats           | `LIVE`, `OFFLINE`              |
| `{{stats.followers}}`    | Live Stats           | `3500`                         |
| `{{stats.messages}}`     | Live Stats           | `912`                          |
| `{{stats.subs}}`         | Live Stats           | `48`                           |
| `{{stats.emotes}}`       | Live Stats           | `230`                          |
| `{{stats.title}}`        | Live Stats           | Заголовок стрима               |
| `{{stats.category}}`     | Live Stats           | Категория / игра               |
| `{{status}}`             | Любой (offline)      | `SIGN IN`                      |
| `{{error}}`              | Любой (error)        | Текст последней ошибки         |

## Встроенные иконки

Определены в `crates/twir-deck-render/src/icons.rs` (21 векторная иконка `24×24`, окрашиваются цветом акцента):

`twir`, `bolt`, `clock` (`brb`), `play_pause` (`music`), `play`, `pause`, `skip` (`next`), `volume_up` (`volume`), `volume_down`, `mic` (`tts`), `tag` (`stream_info`, `broadcast`), `target` (`goal`), `film` (`credits`), `bell` (`alert`), `gift` (`giveaway`), `trash` (`clear`), `shield` (`safe`, `dudes`), `toggle` (`power`), `hash` (`counter`, `variable`), `code` (`api`, `terminal`), `chart` (`stats`).

### Заметка по `custom_svg`

При `visual.template = "custom_svg"` рендерер берёт разметку из `visual.custom_svg`, подставляет `{{placeholder}}` и растеризует в `resvg`. Рекомендуется использовать `viewBox="0 0 144 144"`, системные шрифты (без внешних `@import`/URL) и помнить, что для `ImageFormat::JpegRotated180` (будущий Direct HID для Fifine D6) итоговая картинка автоматически переворачивается на 180°.
