[English](../examples.md) | **Русский**

# Книга примеров и рецептов

Готовые раскладки Stream Deck и пошаговые рецепты кнопок для **Twir Stream Deck Studio** (`http://127.0.0.1:38417`). Все названия полей, шаблонов, иконок и переменных `{{placeholder}}` ниже в точности соответствуют интерфейсу Studio, чтобы вы могли просто скопировать их и сразу начать стримить.

> **Впервые здесь?** Сначала установите плагин и войдите в Twir по **[Руководству по установке](./getting-started.md)**, а затем возвращайтесь сюда — собрать рабочую деку можно за пару минут.

---

## Рекомендуемые раскладки деки

### Минималистичная раскладка на 6 кнопок (Stream Deck Mini / компактная страница)

Отлично подходит, если у вас всего 6 клавиш и под рукой нужно держать самое главное на эфире:

```text
+-----------------+-----------------+-----------------+
|  1. Viewers     |  2. BRB (5m)    |  3. TTS Mute    |
|  [Counter]      |  [Icon+Label]   |  [Toggle Pill]  |
|  Live KPI       |  Tap/Hold Stop  |  Hold: AutoRead |
+-----------------+-----------------+-----------------+
|  4. Songs       |  5. Alerts      |  6. End Credits |
|  [Icon+Label]   |  [Toggle Pill]  |  [Icon+Label]   |
|  Play / Hold:>> |  Mute / Hold:Tst|  Roll Overlay   |
+-----------------+-----------------+-----------------+
```

### Полная раскладка стримера на 15 кнопок (Fifine AmpliGame D6 / Stream Deck MK.2)

Полноценный пульт управления трансляцией: статистика, оверлеи, музыка, алерты, интерактивы и кнопки экстренного реагирования:

```text
+---------------+---------------+---------------+---------------+---------------+
|  1. Viewers   |  2. Uptime    |  3. Just Chat |  4. Gaming    |  5. BRB (5m)  |
|  [Counter]    |  [Counter]    |  [StreamInfo] |  [StreamInfo] |  [Icon+Label] |
+---------------+---------------+---------------+---------------+---------------+
|  6. Songs     |  7. Vol +10   |  8. Vol -10   |  9. TTS Mute  | 10. Alerts    |
|  Play/Hold:>> |  [Progress]   |  [Progress]   |  [Toggle]     | Mute/Hold:Tst |
+---------------+---------------+---------------+---------------+---------------+
| 11. Deaths +1 | 12. Goal +$5  | 13. Giveaway  | 14. DudesSafe | 15. Credits   |
| Hold: Reset 0 | [ProgressBar] | Hold: Winner  | Panic Shield  | Roll Overlay  |
+---------------+---------------+---------------+---------------+---------------+
```

> **Полезный трюк (Multi-Actions):** у каждого экшена Twir включён флаг `SupportedInMultiActions: true`. В OpenDeck или Elgato Stream Deck можно собрать одну кнопку **Multi-Action**, которая одновременно переключит сцену OBS на «Скоро вернусь» **и** запустит **BRB Timer** в Twir!

---

## Пошаговые рецепты кнопок

Как применить любой рецепт ниже:
1. Перетащите нужный экшен из категории **Twir** на свободный слот вашей деки.
2. Нажмите **Open Twir Studio Configurator** в панели Property Inspector.
3. Перенесите значения в **Button Configurator** и нажмите **Save & Push to Deck**.

---

### 1. Счётчик живых зрителей и аптайма стрима

**Зачем нужно:** видеть текущий онлайн и длительность эфира одним взглядом (или сделать вторую кнопку под фолловеров, сообщения в чате, сабов или смайлы) с мгновенным обновлением через WebSocket.

- **Action Type (Тип экшена):** `Live Stats KPI` (`dashboard_stats`)
- **Action Settings (Настройки экшена):**
  - **Metric:** `viewers` *(или создайте копию кнопки с `uptime`, `followers`, `messages`, `subs` либо `emotes`)*
- **Visual Settings (Оформление):**
  - **Visual Template:** `Big Counter` (`counter`)
  - **Icon:** `chart`
  - **Label:** `Viewers` *(можно написать `Зрители`)*
  - **Subtitle:** `{{stats.uptime}}`
  - **Corner Badge:** `{{stats.live}}`
- **Цвета (по желанию):**
  - `idle`: Accent `#7C6CFF`, Background `#181B24`
  - `active` *(включается автоматически, когда стрим онлайн)*: Accent `#2EE59D`, Background `#142620`
- **Как работает:**
  - **Автоматически:** обновляется в реальном времени (числа от `10 000` аккуратно сокращаются до `12.4K`, `1.2M`).
  - **Короткое / долгое нажатие:** принудительно запрашивает свежую статистику из Twir.

---

### 2. Кнопка BRB на 5 минут с живым обратным отсчётом `MM:SS`

**Зачем нужно:** в одно касание запустить оверлей «Скоро вернусь» и видеть точный отсчёт `MM:SS` прямо на клавише — кнопка загорится тёплым янтарным цветом, а если задержитесь дольше 5 минут, начнёт считать `+MM:SS`.

- **Action Type (Тип экшена):** `BRB Timer (Start / Stop)` (`brb`)
- **Action Settings (Настройки экшена):**
  - **Minutes:** `5`
  - **Overlay Text:** `AFK FOR` *(или, например, `СКОРО ВЕРНУСЬ`)*
- **Visual Settings (Оформление):**
  - **Visual Template:** `Icon + Label` (`icon_label`) *(или `Progress Bar`, если хочется убывающую полоску времени!)*
  - **Icon:** `clock`
  - **Label:** `BRB {{brb.status}}`
  - **Subtitle:** `Hold: Stop`
  - **Corner Badge:** `{{brb.minutes}}m`
- **Цвета (вкладка состояния Active):**
  - `active`: Accent `#F5B841`, Background `#332612` *(уже задано в стандартном пресете, который также меняет активную подпись на `{{brb.remaining}}`)*
- **Как работает:**
  - **Короткое нажатие:** запускает 5-минутный BRB-оверлей, если он выключен, или останавливает, если уже идёт.
  - **Долгое нажатие:** принудительно останавливает BRB-оверлей (удобно, если вернулись раньше).
  - **Живой тик:** каждую секунду считает локально (`04:59`, `04:58`, …) без лишних запросов к серверу.

---

### 3. Кнопка паники TTS Mute и переключение авточтения чата

**Зачем нужно:** мгновенно заглушить озвучку TTS, если в чате начался хаос, а долгим нажатием включать/выключать автоматическое чтение всех сообщений чата — плюс плавно крутить громкость энкодером.

- **Action Type (Тип экшена):** `TTS Control` (`tts_control`)
- **Action Settings (Настройки экшена):**
  - **Short Press Mode:** `toggle_enabled`
  - **Volume Step:** `10`
  - *(По умолчанию на долгое нажатие в пресете уже назначено `toggle_auto_read`)*
- **Visual Settings (Оформление):**
  - **Visual Template:** `Toggle Pill` (`toggle`)
  - **Icon:** `mic`
  - **Label:** `TTS`
  - **Subtitle:** `{{tts.auto_read}}`
  - **Corner Badge:** `{{tts.volume}}%`
- **Цвета (по желанию):**
  - `idle` *(TTS выключен)*: Accent `#FF5C72`, Background `#2A151A`
  - `active` *(TTS включён)*: Accent `#2EE59D`, Background `#142822`
- **Как работает:**
  - **Короткое нажатие:** мгновенно переключает TTS **ON / OFF**.
  - **Долгое нажатие:** переключает **авточтение сообщений чата** (`AUTO ON` / `AUTO OFF`).
  - **Крутилка / Энкодер (Stream Deck+ / Loupedeck):** поворот меняет громкость TTS с шагом `±10%`; нажатие на крутилку включает/выключает TTS.

---

### 4. Пресеты стрима «Общение» и «Игра» в один клик

**Зачем нужно:** менять название трансляции и категорию/игру одним нажатием — и сразу видеть, какой пресет сейчас стоит на канале, потому что активная кнопка сама подсвечивается зелёным.

Создайте **две кнопки** рядом:

#### Кнопка A — Just Chatting (Общение)
- **Action Type (Тип экшена):** `Stream Info Preset` (`stream_info_preset`)
- **Action Settings (Настройки экшена):**
  - **Platform:** `Twitch` *(также поддерживаются `Kick` и `VK Video Live`)*
  - **Category ID:** `509658` *(официальный ID категории Just Chatting на Twitch)*
  - **Stream Title:** `Cozy Catch-Up & Q&A | !socials` *(укажите своё название стрима)*
  - **Category Display Name:** `Just Chatting`
- **Visual Settings (Оформление):**
  - **Visual Template:** `Icon + Label` (`icon_label`)
  - **Icon:** `tag`
  - **Label:** `Just Chat`
  - **Subtitle:** `{{stream.category}}`
  - **Corner Badge:** `{{stream.status}}`

#### Кнопка B — Игровой пресет
- **Action Type (Тип экшена):** `Stream Info Preset` (`stream_info_preset`)
- **Action Settings (Настройки экшена):**
  - **Platform:** `Twitch`
  - **Category ID:** `32982` *(пример: Grand Theft Auto V — замените на ID вашей игры или оставьте пустым, чтобы менять только название)*
  - **Stream Title:** `Ranked Grind! | !commands` *(укажите своё название стрима)*
  - **Category Display Name:** `GTA V`
- **Visual Settings (Оформление):**
  - **Visual Template:** `Icon + Label` (`icon_label`)
  - **Icon:** `bolt`
  - **Label:** `Gaming`
  - **Subtitle:** `{{stream.category}}`
  - **Corner Badge:** `{{stream.status}}`

- **Как работает:**
  - **Короткое нажатие:** отправляет в Twir обновление названия и/или категории стрима (`PATCH /v1/channels/stream-info`).
  - **Живой индикатор:** кнопка переходит в состояние `Active` (зелёная рамка + бейдж `ACTIVE`), когда текущие название и категория канала совпадают с пресетом.

---

### 5. Счётчик смертей / побед со сбросом по удержанию

**Зачем нужно:** считать смерти на боссе, победы или локальные мемы стрима с крупной читаемой цифрой на клавише и сбрасывать счётчик в `0` при старте новой игры.

- **Подготовка:** создайте числовую пользовательскую переменную (например, `deaths` со стартовым значением `0`) в панели управления Twir в разделе **Variables**.
- **Action Type (Тип экшена):** `Variable Counter / Script` (`variable`)
- **Action Settings (Настройки экшена):**
  - **Mode:** `increment`
  - **Variable:** выберите `deaths` из выпадающего списка (подгружается автоматически)
  - **Step:** `1`
- **Visual Settings (Оформление):**
  - **Visual Template:** `Big Counter` (`counter`)
  - **Icon:** `hash`
  - **Label:** `{{var.name}}` *(или напишите `Deaths` / `Смерти`)*
  - **Subtitle:** `Hold: Reset`
  - **Corner Badge:** `+1`
- **Цвета (по желанию):**
  - `active`: Accent `#FF5C72`, Background `#2C161D`
- **Как работает:**
  - **Короткое нажатие:** прибавляет `+1` к переменной Twir и сразу обновляет команду в чате, оверлей и цифру на кнопке.
  - **Долгое нажатие:** сбрасывает переменную обратно в `0` (включено в пресете по умолчанию).
  - **Крутилка / Энкодер:** поворот по часовой / против часовой стрелки прибавляет или вычитает `±step`.

---

### 6. Song Requests: текущий трек + пропуск + громкость

**Зачем нужно:** управлять заказами музыки зрителей без сворачивания игры — видеть название трека, ставить на паузу, пропускать неудачные треки долгим нажатием и при желании добавить отдельные кнопки громкости или крутилку.

- **Action Type (Тип экшена):** `Song Requests` (`song_requests`)
- **Action Settings (Настройки экшена):**
  - **Mode:** `play_pause` *(стандартный пресет также вешает `skip` на долгое нажатие)*
  - **Volume Step:** `10`
- **Visual Settings (Оформление):**
  - **Visual Template:** `Icon + Label` (`icon_label`)
  - **Icon:** `play_pause`
  - **Label:** `Songs`
  - **Subtitle:** `{{song.title}}`
  - **Corner Badge:** `{{song.volume}}%`
- **Дополнительные кнопки-компаньоны (по желанию):**
  - **Пропуск / Очередь:** Mode `skip`, Icon `skip`, Label `Skip`, Subtitle `Queue: {{song.queue}}`
  - **Громкость +/-:** Mode `volume_up` или `volume_down`, Visual Template `Progress Bar` (`progress`), Icon `volume_up` / `volume_down`, Label `SR Vol`
  - **Экстренная очистка очереди:** Mode `clear_queue`, Icon `trash`, Label `Clear SR`, Accent `#FF5C72`
- **Как работает:**
  - **Короткое нажатие:** запускает или ставит на паузу Song Requests.
  - **Долгое нажатие:** мгновенно пропускает текущий трек.
  - **Крутилка / Энкодер:** поворот меняет громкость на `±10%`; нажатие включает Play/Pause.

---

### 7. Шкала цели сборов (Donation Goal)

**Зачем нужно:** наблюдать за заполнением активной цели донатов Twir прямо на Stream Deck, а также вручную добавлять оффлайн-взносы (`+5`) или исправлять промахи (`-5`) прямо с кнопки.

- **Action Type (Тип экшена):** `Donation Goal` (`donation_goal`)
- **Action Settings (Настройки экшена):**
  - **Step Amount:** `5` *(поддерживаются и дробные значения, например `2.50`)*
  - **Long Press Subtracts:** `Yes (-step)`
- **Visual Settings (Оформление):**
  - **Visual Template:** `Progress Bar` (`progress`)
  - **Icon:** `target`
  - **Label:** `{{goal.title}}`
  - **Subtitle:** `{{goal.percent}}`
  - **Corner Badge:** `{{goal.percent}}`
- **Цвета (по желанию):**
  - `idle`: Accent `#7C6CFF`, Background `#181B24`
  - `active` *(автоматически включается при достижении 100%!)*: Accent `#2EE59D`, Background `#122B22`
- **Как работает:**
  - **Автоматически:** показывает `current/target` над живой полосой прогресса, обновляется мгновенно по WebSocket.
  - **Короткое нажатие:** добавляет `+5` к активной цели сборов.
  - **Долгое нажатие:** вычитает `-5` из активной цели сборов.
  - **Крутилка / Энкодер:** поворот добавляет/вычитает `±step` за каждый щелчок; нажатие добавляет `+step`.

---

### 8. Розыгрыш (Giveaway): старт/стоп и выбор победителя

**Зачем нужно:** запустить розыгрыш в чате, в реальном времени видеть на большом счётчике, сколько зрителей записалось, закрыть приём заявок и выбрать победителя одним долгим нажатием.

- **Action Type (Тип экшена):** `Giveaway` (`giveaway`)
- **Action Settings (Настройки экшена):**
  - **Giveaway:** оставьте `Latest channel giveaway` (или выберите конкретный розыгрыш из списка)
  - **Mode:** `Start / Stop (Hold: Pick Winner)` (`toggle_start_stop`)
- **Visual Settings (Оформление):**
  - **Visual Template:** `Big Counter` (`counter`)
  - **Icon:** `gift`
  - **Label:** `{{giveaway.name}}`
  - **Subtitle:** `{{giveaway.status}}`
  - **Corner Badge:** `GW`
- **Цвета (по желанию):**
  - `active` *(идёт набор участников)*: Accent `#2EE59D`, Background `#172B24`
- **Как работает:**
  - **Автоматически:** показывает живое число участников (`{{giveaway.participants}}`) по мере входа зрителей в чате.
  - **Короткое нажатие:** запускает розыгрыш, если он остановлен, или закрывает приём заявок, если он активен.
  - **Долгое нажатие:** выбирает победителя (`choose-winners`) и выводит его ник прямо на кнопку (`{{giveaway.winner}}`).

---

### 9. Финальные титры (End Credits) и Alert Box (мьют / тест)

#### 9A. Запуск финальных титров (End Credits Roll)
**Зачем нужно:** красиво запустить оверлей финальных титров Twir, пока вы прощаетесь со зрителями.

- **Action Type (Тип экшена):** `End Credits Roll` (`end_credits`)
- **Action Settings (Настройки экшена):** *(дополнительные поля не требуются)*
- **Visual Settings (Оформление):**
  - **Visual Template:** `Icon + Label` (`icon_label`)
  - **Icon:** `film`
  - **Label:** `End Credits`
  - **Subtitle:** `{{credits.status}}`
  - **Corner Badge:** `ROLL`
- **Как работает:**
  - **Короткое / долгое нажатие:** вызывает `POST /v1/channels/overlays/end-credits/roll` и подсвечивает кнопку статусом `ROLLING`. *(Если End Credits отключены в Twir, покажет `DISABLED`.)*

#### 9B. Мьют и тестовый алерт (Alert Box)
**Зачем нужно:** быстро заглушить экранные алерты во время сюжетной катсцены или важного разговора, а перед стартом стрима отправить живой тестовый алерт, чтобы проверить звук и картинку в OBS.

- **Action Type (Тип экшена):** `Alert Box` (`alert_box`)
- **Action Settings (Настройки экшена):**
  - **Alert Box:** выберите свой основной бокс (например, `Main Alerts`) из выпадающего списка
  - **Mode:** `Toggle Enabled / Muted` (`toggle_enabled`)
  - **Preview Event Type:** `FOLLOW` *(или `DONATE`, `RAIDED`, `SUBSCRIBE`)*
- **Visual Settings (Оформление):**
  - **Visual Template:** `Toggle Pill` (`toggle`)
  - **Icon:** `bell`
  - **Label:** `{{alertbox.name}}`
  - **Subtitle:** `{{alertbox.status}}`
  - **Corner Badge:** `ALERTS`
- **Как работает:**
  - **Короткое нажатие:** переключает Alert Box между `LIVE` и `MUTED`.
  - **Долгое нажатие:** отправляет живой тестовый алерт (`FOLLOW` или выбранный вами тип события) прямо в оверлей OBS!

---

### 10. Быстрый переключатель команд, таймеров, ключевых слов и событий

**Зачем нужно:** включать и отключать любую команду Twir (например, `!sr`), периодический таймер (реклама/анонс), ключевое слово или сценарий событий с живой индикацией ON/OFF.

- **Action Type (Тип экшена):** `Event / Command / Timer / Keyword Toggle` (`toggle_resource`)
- **Action Settings (Настройки экшена):**
  - **Resource Kind:** `command` *(или `event`, `timer`, `keyword`)*
  - **Target ID:** выберите нужный элемент из автоматически подгружаемого списка (например, `!sr` или `Discord Promo Timer`)
- **Visual Settings (Оформление):**
  - **Visual Template:** `Toggle Pill` (`toggle`)
  - **Icon:** `toggle`
  - **Label:** `{{target.name}}`
  - **Subtitle:** `{{target.state}}`
  - **Corner Badge:** `TWIR`
- **Как работает:**
  - **Короткое / долгое нажатие:** безопасно включает или выключает выбранный ресурс (не затрагивая остальные его настройки в Twir) и обновляет индикатор переключателя.

---

### 11. Экстренный Safe Mode для оверлея Dudes

**Зачем нужно:** мгновенно включить безопасный режим (Safe Mode) для пользовательских спрайтов Twir Dudes, если на экране вдруг появился нежелательный спрайт.

- **Action Type (Тип экшена):** `Dudes Safe Mode` (`dudes_safe_mode`)
- **Action Settings (Настройки экшена):** *(дополнительные поля не требуются)*
- **Visual Settings (Оформление):**
  - **Visual Template:** `Toggle Pill` (`toggle`)
  - **Icon:** `shield`
  - **Label:** `Safe Mode`
  - **Subtitle:** `{{dudes.safe_mode}}`
  - **Corner Badge:** `DUDES`
- **Цвета (вкладка состояния Active):**
  - `active` *(уже настроено в стандартном пресете)*: Accent `#FF5C72`, Background `#3D161E` — кнопка горит красным, чтобы вы точно не забыли выключить Safe Mode обратно!
- **Как работает:**
  - **Короткое / долгое нажатие:** переключает Dudes Safe Mode между `SAFE ON` и `OFF`.

---

### 12. Продвинутая кнопка Custom Twir API (`value_json_path`)

**Зачем нужно:** вызывать любой эндпоинт Twir REST API, для которого ещё нет отдельного экшена, и выводить нужное поле из JSON-ответа прямо на кнопку.

#### Пример: получить текущий онлайн (или любое другое поле REST-ответа)
- **Action Type (Тип экшена):** `Custom Twir REST API` (`custom_api`)
- **Action Settings (Настройки экшена):**
  - **Method:** `GET`
  - **Twir API Path:** `/v1/dashboard/stats`
  - **Extract Value JSON Path:** `$.stream_viewers` *(поддерживается также JSON Pointer, например `/stream_viewers`, и вложенные пути вроде `$.0.name`)*
  - **JSON Body:** *(оставьте пустым для `GET`)*
- **Visual Settings (Оформление):**
  - **Visual Template:** `Big Counter` (`counter`) *(или `Icon + Label`)*
  - **Icon:** `code`
  - **Label:** `API Check`
  - **Subtitle:** `{{custom.value}}`
  - **Corner Badge:** `REST`
- **Как работает:**
  - **Короткое / долгое нажатие:** отправляет авторизованный REST-запрос в Twir (с автоматическими `Authorization: Bearer` и `X-Channel-ID`), извлекает скалярное значение по вашему пути (или показывает `OK`, если путь не задан) и подставляет его в `{{custom.value}}` и `primary_value`.

> **Совет для `POST` / `PATCH` / `PUT`:** укажите валидный JSON в поле **JSON Body** (например, `{"enabled": true}`). Каждый запрос автоматически использует вашу текущую OAuth-сессию и выбранный канал.

---

## Что дальше?

- Хотите тонко настроить все 5 визуальных шаблонов, цвета состояний или написать собственный `custom_svg`? Смотрите **[Экшены и визуальные шаблоны](./actions.md)**.
- Хотите изменить длительность долгого нажатия (`long_press_ms`, по умолчанию `550 ms`) или подключить self-hosted сервер Twir? Смотрите **[Конфигурация и OAuth](./configuration.md)**.
