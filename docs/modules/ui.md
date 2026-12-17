# Интерфейс: ui/index.html, ui/app.js, ui/styles.css

Чистые HTML/CSS/JS без сборщика и фреймворков. Подключается через `frontendDist: ../ui`.
Дизайн: пиксельный двуцветный (фон `#0A0F0A`, акцент `#2BAD72` и его прозрачные варианты для линий, нулевые
скругления, рамки 2px, системный моноширинный шрифт, сетка 16px, без теней). Всё UI на русском.

## Выпадающие списки в стиле лаунчера (`enhanceSelect`)

Нативные `<select>` скрываются (`.native-select-hidden`), а поверх них строится собственный список `.pselect`:
кнопка `.pselect-btn` (классы `pixel-input pixel-select`, тёмный фон, рамка 2px, своя стрелка) и меню `.pselect-menu`
из кнопок `.pselect-opt` (тёмный фон `var(--bg)`, рамка 2px, разделители `var(--fg-line)`, наведение `var(--fg-soft)`,
активный пункт инвертируется: фон `var(--fg)`, текст `var(--bg)`). Значение по-прежнему хранится в `select.value`,
выбор шлёт `change`; `syncSelect(sel)` обновляет подпись кнопки после программной установки значения.
Меню закрывается по клику вне списка и по Escape, одновременно открыто только одно меню (`closeAllMenus`).

- `#sortSel` — сортировка библиотеки; тексты опций короткие («ПО УМОЛЧАНИЮ» и т.д.), кнопка показывает их с префиксом
  из `data-label-prefix="СОРТИРОВКА: "`.
- `#proton_tool` — выбор сборки Proton; меню перестраивается при каждом открытии (опции приходят из ядра после
  `loadProtonTools` → `fillProtonSelect`, который вызывает `syncSelect`).

Причина отказа от нативных меню: системное GTK-меню WebKitGTK не подчиняется теме лаунчера (светлый фон, серые пункты),
а на KDE Wayland открытый нативный поп-ап мог перехватывать ввод и блокировать закрытие окна крестиком.

## Экраны (`view-*`, переключаются `switchView(view)` по кнопкам верхнего горизонтального меню)

Верхнее меню: `⚙ НАСТРОЙКИ`, `▦ БИБЛИОТЕКА`, `● ПРОФИЛЬ` (`.nav-item` с `data-view`, переключают экраны). Справа сверху — кнопка `#refreshBtn` «ОБНОВИТЬ БИБЛИОТЕКУ» (как обычная `btn btn-small`, перезагрузка библиотеки) и справа от неё `syncInfo` (дата и время последнего обновления).
Нижний статус-бар (`.statusbar`): слева `statusText`/`errorsText`, справа название компании `.statusbar-brand` «812WEB».

- **БИБЛИОТЕКА** (`#view-library`):
  - слева колонка: `storeRow` — чипы магазинов, первый «БИБЛИОТЕКА» (все), затем STEAM / EPIC GAMES / BATTLE.NET
    (фильтр по магазину); `stateRow` — сегмент ВСЕ / УСТАНОВЛЕНО / ДОСТУПНО / ИЗБРАННОЕ (чипы `.segmented`: у всех полная
    рамка 2px и зазор 4px между ними, поэтому при переносе на вторую строку стеночки сохраняются); поле ПОИСК; `#sortSel` — сортировка
    (ПО УМОЛЧАНИЮ / ПО НАЗВАНИЮ / ПО ВРЕМЕНИ В ИГРЕ / ПО РАЗМЕРУ / НЕДАВНИЕ, по `extra.last_played`; выбор в localStorage;
    отображается кастомным списком `.pselect`, кнопка «СОРТИРОВКА: ...»); `gameList` — текстовый список
    (без обложек; у установленных — маленькая иконка магазина в квадратике: буква S/E/B 3×5); внизу `authLogos` — «АВТОРИЗОВАНО»
    с иконками магазинов, где вход выполнен.
  - справа `gamePage` — карточка выбранной игры (рендер `renderGamePage`): в правом верхнем углу две кнопки:
    `.fav-btn[data-fav]` (звезда, избранное; список `state.favorites` в localStorage `812gl-favorites`, чип «ИЗБРАННОЕ»)
    и левее неё кнопка-глазик
    `.eye-btn[data-open-store]` (SVG-глаз) → `invoke('open_link', {url: storePageUrl(g)})`: открывает страницу игры в браузере
    (Steam — `store.steampowered.com/app/<id>/`, Epic — поиск `store.epicgames.com/ru/browse?q=<название>`, Battle.net — официальный
    сайт серии по коду продукта: WoW/WoW Forever/Classic — worldofwarcraft.blizzard.com, Hearthstone, Diablo IV/III/II,
    Overwatch, SC2, SC1, WC3, Heroes); название, кнопка ИГРАТЬ / УСТАНОВИТЬ (или «УСТАНОВКА N%» / «ПРОВЕРКА N%» disabled); у установленных Epic —
    «ПРОВЕРИТЬ ФАЙЛЫ» (`data-act="verify"`), у установленных Epic/Steam — «УДАЛИТЬ» (`data-act="uninstall"`, строка `.page-extra`);
    во время Epic-установки — кнопки ПАУЗА/ПРОДОЛЖИТЬ и ОТМЕНА (`data-inst="pause|resume|cancel"`), отмена даёт тост «ОТМЕНЕНО»;
    при `extra.update_required` (Steam StateFlags) в блоке состояния показывается «ТРЕБУЕТ ОБНОВЛЕНИЯ В STEAM»;
    описание игры `.game-desc` и строки деталей (`game_details`: ДАТА ВЫХОДА, РАЗРАБОТЧИК, ИЗДАТЕЛЬ, ЖАНРЫ, PROTONDB);
    колонка «ОБ ИГРЕ» (магазин, источник, размер, два счётчика времени:
    «ВРЕМЯ В ИГРЕ (МАГАЗИН)» из `extra.playtime_minutes` или «НЕ ОТДАЁТСЯ», и «ЧЕРЕЗ ЛАУНЧЕР» из `extra.playtime_tracked_minutes`
    (0 МИН, если ещё не играли через лаунчер), путь установки, ID), блок «СИСТЕМНЫЕ ТРЕБОВАНИЯ» (ленивая загрузка `loadRequirements` → команда
    `game_requirements`: МИНИМАЛЬНЫЕ / РЕКОМЕНДУЕМЫЕ, источник, «ЗАГРУЗКА ТРЕБОВАНИЙ...», «магазин не отдал...»),
    колонка «СОСТОЯНИЕ» (блок установки: прогресс-бар, ВЕС ИГРЫ, СКАЧАНО X / Y (N%), СКОРОСТЬ ЗАГРУЗКИ (с пометкой ЛИМИТ),
    ЗАПИСЬ НА ДИСК, ОСТАЛОСЬ; ошибка — текст).
- **НАСТРОЙКИ** (`#view-settings`): переключатель категорий `#settingsTabs` (`data-set-tab`): «МАГАЗИНЫ И АВТОРИЗАЦИЯ»
  (`stores`: секции STEAM, EPIC GAMES, BATTLE.NET), «СОВМЕСТИМОСТЬ И ЗАГРУЗКИ» (`compat`: ЗАГРУЗКИ, PROTON), «ВНЕШНИЙ ВИД»
  (`look`: ОФОРМЛЕНИЕ), «ОВЕРЛЕЙ» (`overlay`: плагин и показ, подсказка SHIFT+NUM 8, `#ovPosGrid` — 4 угла, `#ovOrientation` —
  горизонтально/вертикально, `#ovMetrics` — список счётчиков с галочками и стрелками ↑↓ порядка, `#ovPreview` — живой
  предпросмотр на метриках `overlay_metrics`; состояние черновика `state.overlayDraft`, при сохранении уходит в `overlay`). Секции помечены `data-cat`, `applySettingsTab()` скрывает лишние; активная вкладка хранится в
  `state.settingsTab`. Формы секций STEAM (войти/выйти, подтянуть библиотеку, чекбокс «ПЛАГИН ВКЛЮЧЁН»,
  чекбокс `#steam_silent` «НЕ ОТКРЫВАТЬ ОКНО STEAM ПРИ ЗАПУСКЕ ИГР» (`[steam] launch_silent`, по умолчанию вкл.,
  подсказка `.hint-note`), local_roots), EPIC (войти через Epic → окно с полем `authorizationCode` и кнопкой «ЗАВЕРШИТЬ ВХОД», выйти, чекбокс),
  BATTLE.NET (войти/выйти, чекбокс, product_db), ЗАГРУЗКИ (`downloads_speed` — ограничение скорости МБ/с;
  `downloads_dir` + кнопка `downloads_dir_browse` «ОБЗОР…» → команда `pick_folder` — папка установки игр Epic,
  пусто = ~/Games), ОФОРМЛЕНИЕ (цвет лаунчера: 8 пресетов `#ui_swatches .swatch[data-color]` + поле `ui_accent` для
  своего `#RRGGBB`, живое превью через `applyTheme()`; сохраняется в `[ui] accent`), PROTON (чекбокс, селект
  `proton_tool`). Кнопки СОХРАНИТЬ (`saveSettings` → `save_config`, применяет тему) и НАЗАД (возвращает тему из
  сохранённого конфига).
- **Кнопки Battle.net в карточке**: у установленной игры Battle.net две кнопки, приоритетная — через Battle.net:
  `btn-play[data-act="launch"]` «ИГРАТЬ ЧЕРЕЗ BATTLE.NET» (наш лаунчер Battle.net с `--disable-gpu --exec=launch`) и
  `btn[data-act="launch_direct"]` «ИГРАТЬ БЕЗ BATTLE.NET» (прямой запуск exe через `proton run`); у не установленной —
  «УСТАНОВИТЬ» и «ИГРАТЬ ЧЕРЕЗ BATTLE.NET». `runAction` понимает `launch_direct` →
  `invoke('launch_direct', {store, id})`, статус «ЗАПУСК БЕЗ BATTLE.NET: ...». В демо-режиме
  `launch_direct` возвращает note «ДЕМО-РЕЖИМ: прямой запуск без Battle.net: <id>».
- **В настройках BATTLE.NET** блок «ЛАУНЧЕР BATTLE.NET (БЕЗ STEAM, ЧЕРЕЗ ВЫБРАННЫЙ PROTON)»:
  статус `#bnetLauncherState` («BATTLE.NET УСТАНОВЛЕН: <bnet_dir>» / «ЛАУНЧЕР НЕ УСТАНОВЛЕН (ПАПКА: ...)»),
  кнопка `#bnetInstallBtn` «СКАЧАТЬ И УСТАНОВИТЬ BATTLE.NET» → `invoke('battlenet_install')`, после запуска
  установщика кнопка переходит в «СКАЧИВАНИЕ...»/«УСТАНОВКА...» и идёт опрос `battlenet_launcher_status`
  каждые 4 с (до 150 попыток = 10 минут; при `installed=true` опрос снимается, кнопка возвращается, тост
  «BATTLE.NET УСТАНОВЛЕН...»). При установленном лаунчере видны `#bnetOpenBtn` «ОТКРЫТЬ BATTLE.NET»
  (`battlenet_open`) и `#bnetStopBtn` «ЗАКРЫТЬ BATTLE.NET» (`battlenet_stop`, `wineserver -k`).
  Подсказка `#bnetLauncherHint` показывает папку (`bnet_dir`) и какой Proton используется (`proton`:
  для Battle.net Experimental заменяется стабильным). Статус перепроверяется при возврате фокуса в окно
  (`window.focus`, если открыты настройки). В BATTLE.NET также чекбокс `#battlenet_autoclose` «ЗАКРЫВАТЬ BATTLE.NET ПОСЛЕ ВЫХОДА ИЗ ИГРЫ»
  (`battlenet.auto_close_after_game`); в ЗАГРУЗКАХ — строка `#diskFree` (команда `disk_free`), в магазинах — заметка `.sync-note`
  «БИБЛИОТЕКА ОБНОВЛЕНА: дата» (пишется в `refresh()` в localStorage). Демо-моки: `battlenet_launcher_status` (installed=true,
  `/home/user/Games812/Battle.net`, proton `Proton 11.0`), `battlenet_install`, `battlenet_open` (возвращает
  note), `battlenet_stop` (возвращает строку).
- **ПРОФИЛЬ** (`#view-profile`): `renderProfile` — список профилей, регистрация ника, переключение, выход
  (`profiles_list`/`profile_register`/`profile_switch`/`profile_logout`).

## Окно оверлея (`overlay.html`, `overlay.css`, `overlay.js`)
- Отдельное прозрачное полноэкранное окно поверх игры (`overlay_poll` раз в 500 мс: `{config, metrics, accent}`).
- Метки: `FPS`, `ЦП`, `ОЗУ`, `ГП`, `VRAM`; значения: `60`, `12%`, `9.1 / 15.6 ГБ`, `45%`, `3.0 / 8.0 ГБ`; нет данных — `—`.
- Раскладка: `.ov-root.pos-{top-left|top-right|bottom-left|bottom-right}` + `.horizontal|.vertical`; чипы
  `.ov-chip` (тёмный фон rgba(10,15,10,0.82), рамка 2px цветом акцента лаунчера `--ov-accent`, белые значения).
  Пересборка чипов только при смене порядка/набора счётчиков, иначе обновляются только значения.

## Модальное окно установки Epic (`#compModal`)

Открывается из `requestInstall(game)`: для `store === 'epic'` запрашивает `invoke('epic_components', {id})` (кэш в
`state.components[key]`); если `components` пуст (игра без SDL) — установка идёт сразу (`runAction('install', game)`).
Иначе `openComponentsModal(game, opts)`:

- компоненты: обязательные `[■]` (класс `comp-req`, не кликаются), опциональные `[ ]`/`[X]` (`data-comp="id"`), с описанием
  и подписью id; выбор запоминается на сессию (`state.compChoice[key]`);
- языки (если `opts.languages` не пуст): секция «ЯЗЫКИ (ВЫБРАНО: N ИЗ M; АНГЛИЙСКИЙ ВХОДИТ ВСЕГДА)», строка English
  (всегда `[X]`, `comp-na`), далее переключаемые языки (`data-lang="id"`, `state.compLangSel`); по умолчанию включены все
  языки, выбор запоминается (`state.compLangChoice[key]`);
- кнопка `compConfirm` — «УСТАНОВИТЬ (+N)» (N = выбранные опциональные), `compCancel`/клик по фону/Esc — закрыть.
  Подтверждение: `runAction('install', game, chosenComponents, chosenLanguages)` → `invoke('install_game', {store, id,
  components, languages})`.

## Логика и состояние (`state`)

`state`: `config`, `library`, `storeFilter`, `stateFilter` (installed/available), `search`, `selectedKey` (`store:id`),
`busy`, `protonTools`, `profiles`, `installs` (map из install_states), `installTimer`, `requirements`/`reqLoading`,
`components`, `compChoice`, `compLangChoice`, `compGame/compComps/compLangs/compSelected/compLangSel`, `view`,
`bnetLauncher` (последний ответ `battlenet_launcher_status`), `bnetPolling` (id интервала опроса установки Battle.net),
`settingsTab` (`stores`/`compat`/`look`).

- `refresh()` — `statuses` + `library`, перерисовка (`renderAll`), `pollInstallStates()`.
- `pollInstallStates()` — `invoke('install_states')`; сравнение с предыдущим состоянием (percent/message/state);
  переход в `done` → тост «УСТАНОВЛЕНО: ...» и `refresh()`; переход в `error` → тост «ОШИБКА УСТАНОВКИ: ...»;
  пока есть активные (`starting/downloading/installing`) — опрос каждые ~1.2 с (`startInstallWatch`).
- `runAction(kind, game, components, languages)` — `busy`-защита, статус («УСТАНОВКА: …», «ЗАПУСК: …» или
  «ЗАПУСК БЕЗ BATTLE.NET: …»), `invoke('install_game' | 'launch_direct' | 'launch_game')`, для Epic-установки
  запускает опрос прогресса; ошибка → тост и статус.
- `renderGameList` (фильтры store/state/search, двойной клик — установить/запустить), `renderStoreRow`, `renderStateRow`,
  `renderGamePage`, `renderAuth` (логотипы авторизованных), `renderProfile`, `loadProfiles`, `loadProtonTools`,
  `fillSettings`/`collectSettings`/`saveSettings`, `switchView`, `showToast`/`setStatus`, `fmtSize`/`fmtPlaytime`.

## Демо-режим (`mockInvoke`)

`invoke(cmd, args)` проверяет наличие `window.__TAURI_INTERNALS__`; если его нет (браузер), вызывает `mockInvoke(cmd, args)`.
Мок отвечает на все команды: `get_config` (конфиг с включёнными плагинами), `statuses`, `library` (демо-игры STEAM/EPIC:
AA Sugar, Fortnite, Overwatch, Portal, Total War: WARHAMMER III, Counter-Strike 2 и др.), `proton_tools`, `install_game`
(создаёт демо-установку Fortnite, учитывает `components`/`languages` в note), `install_states` (прогресс + скорость +
вес 30500 МБ, скорость 24.5 МБ/с, запись 18.2, ETA), `game_requirements` (тексты для steam/epic, пусто для battlenet),
`epic_components` (Fortnite: 3 компонента + 8 языков; остальные — пусто), `launch_direct`, `battlenet_launcher_status`,
`battlenet_install`, `battlenet_open`, `battlenet_stop`, `install_pause/resume/cancel`, `verify_game`, `uninstall_game`,
`game_details`, `disk_free`, `profiles_list` и т.д.
Открытие: `file:///.../ui/index.html?r=N` в браузере (параметр `r` сбрасывает кэш). Демо-режим используется для
проверки вёрстки и кликов без сборки Tauri и не затрагивает реальные данные.

## Тема (цвет лаунчера)

`applyTheme(accent)` (в `app.js`) нормализует `#RGB`/`#RRGGBB` и выставляет на `document.documentElement`
переменные `--fg`, `--fg-rgb`, `--fg-dim`, `--fg-line`, `--fg-ghost`, `--fg-soft`. В `styles.css` все прозрачности
акцента записаны как `rgba(var(--fg-rgb), α)`, фон `--bg` всегда `#0A0F0A`. Тема применяется при `fillSettings()`
(в т.ч. при старте: `init` → `fillSettings`), меняется вживую при клике по свотчу или вводе hex и закрепляется
кнопкой СОХРАНИТЬ; отмена (`НАЗАД`) возвращает сохранённый цвет. В демо-режиме `pick_folder` возвращает
`/home/user/Games812`, `get_config` содержит `ui.accent` и `downloads.install_dir`.

## Стили (`styles.css`)

CSS-переменные цветов/линий, классы `.nav-item`, `.store-row`, `.chip-row`, `.game-row`, `.gamepage`, `.btn`, `.btn-play`,
`.progress`, `.install-stats`, `.req-text`, `.req-note`, `.req-source`, `.modal-overlay`/`.modal`/`.comp-row`/`.comp-box`/
`.comp-main`/`.comp-name`/`.comp-desc`/`.comp-tag`/`.comp-section`/`.modal-actions`, `.toast` и т.д. Разметка карточки
строится строками в `renderGamePage` (шаблонные строки, экранирование через `esc()`).

## Кнопки «О МОЕЙ СИСТЕМЕ» и «О ЛАУНЧЕРЕ» (правая часть статус-бара)
- В `.statusbar-right` рядом с брендом 812WEB находятся две кнопки `.status-link`:
  `#aboutSystemBtn` («О МОЕЙ СИСТЕМЕ») и `#aboutLauncherBtn` («О ЛАУНЧЕРЕ»).
- **О системе** (`#sysModal`, `.sys-modal`): при открытии вызывает команду `system_info` (в демо-режиме `MOCK.system_info`)
  и рисует таблицу `.sys-row` (ключ `.sys-key`, значение `.sys-val`): ОС, ядро, графическая среда, компьютер, процессор,
  потоки, ОЗУ (`X.X ГБ занято / Y.Y ГБ всего`), видеокарта, видеопамять. Строка `.sys-note` «Данные собраны локально...»
  имеет такие же отступы `9px 10px`, как строки таблицы. Кнопки: ОБНОВИТЬ (`#sysRefreshBtn`), СКОПИРОВАТЬ (`#sysCopyBtn`,
  `copySystemInfo` → `systemInfoText` → Tauri `copy_to_clipboard` / `navigator.clipboard` / textarea, затем надпись
  «СКОПИРОВАНО» и тост), ЗАКРЫТЬ; `X`, клик по фону и Esc закрывают окно.
- **О лаунчере** (`#aboutModal`, `.about-modal`): вкладки строятся из массива `ABOUT_TABS` (9 вопросов: зачем нужен,
  «всё есть плагин», магазины и вход, запуск игр, Proton, оверлей, данные и пароли, ограничения, автор). Слева
  вертикальная колонка `.about-tab` (`data-about-tab`, активная инвертирована), справа `.about-panel` с ответом.
  Переключение — `selectAboutTab(id)`; окно закрывается `closeLauncherModal()` (кнопка X, фон, Esc).
- Обе модалки используют общий `.modal-overlay`/`.modal` в пиксельном стиле, без системных диалогов; фон модалки
  затемняет лаунчер (`rgba(5, 8, 5, 0.86)`).

## Пометки Proton «ТОЛЬКО ДЛЯ LINUX»
Во всех местах интерфейса, где упоминается Proton (заголовок раздела PROTON, блок лаунчера Battle.net, подписи чекбокса и
списка сборок, подсказки Epic/Battle.net/Proton, ответы вкладок «О лаунчере»), добавлена пометка, что Proton нужен только
пользователям Linux; на Windows игры запускаются нативно. Бейдж: `.only-linux` (рамка 1px, мелкий шрифт, серый акцент).

## Вкладка «ОБНОВЛЕНИЯ»
- В `#settingsTabs` добавлена кнопка `data-set-tab="updates"` с подписью «ОБНОВЛЕНИЯ», секция `data-cat="updates"`.
- Элементы: `#updateState` (текущая версия / статус), `#updateCheckBtn` («ПРОВЕРИТЬ ОБНОВЛЕНИЯ»), `#updateBox`,
  `#updateTitle`, `#updateNotes`, `#updateProgressBox`/`#updateBar` (классы `.progress`/`.progress-fill`),
  `#updateProgressText`, `#updateInstallBtn`.
- `initUpdates()` вызывается из `init()`: получает `app_version`, вешает обработчики, через 1.2 с делает тихую проверку
  (`checkForUpdates(true)`), при наличии обновления показывает тост. При ошибке тихой проверки ничего не ломается.
- `installUpdateClick()`: подтверждение через `confirm`, опрос `update_progress` каждые 350 мс, `invoke('install_update')`,
  тост и статус; ошибки показываются в `#updateProgressText` и тостом.
- В демо-режиме (`MOCK`) есть `app_version`, `check_update` (доступно демо-обновление 0.1.2), `install_update`, `update_progress`.

## Окно запуска (splash.html)
- Отдельная страница `ui/splash.html` в пиксельном стиле: бренд, версия, полоса прогресса, статус, процент.
- JS вызывает `app_version`, `startup_begin`, опрашивает `startup_status` каждые 180 мс; при `downloading` показывает МБ.
- Главное окно `index.html` после открытия проверяет `startup_status` и при `offline`/`error` показывает тост
  «АВТОНОМНЫЙ РЕЖИМ».

## Версия лаунчера и обратная связь в профиле
- В верхней панели рядом с брендом показывается `#launcherVersion` (`vX.Y.Z`), значение берётся из `app_version`.
- Внизу вкладки «ПРОФИЛЬ» (и при созданном профиле, и без него) добавлен блок «ОБРАТНАЯ СВЯЗЬ»:
  кнопки `#bugReportBtn` «СООБЩИТЬ О БАГЕ» и `#featureRequestBtn` «ПРЕДЛОЖИТЬ ОБНОВЛЕНИЕ».
  Пока это заглушки: по клику показывают тост, что отправка появится после подключения Telegram-бота и входа через Telegram.
- Версия локальной сборки поднята до 0.1.2 (`tauri.conf.json`, `src-tauri/Cargo.toml`), в `MOCK` `app_version` = 0.1.2.
