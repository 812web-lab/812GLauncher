# paths.rs и config.rs

## paths.rs — где хранятся данные

`data_dir()` (порядок):
1. env `812GLAUNCHER_HOME` (непустая) — возвращается как есть;
2. Windows: `%APPDATA%\812GLauncher`;
3. Linux/прочее: `$XDG_CONFIG_HOME/812glauncher`, иначе `~/.config/812glauncher`.

`config_path()` = `data_dir()/config.toml`; `cache_path()` = `data_dir()/library-cache.json` (наследие, сейчас
основные кэши лежат в именованных файлах, см. `data-files.md`). `home_dir()`: `%USERPROFILE%` / `$HOME` / `"."`.

`steam_roots()` — кандидаты корней Steam (папки, внутри которых `steamapps`): `$STEAM_ROOT`, затем
Windows `C:\Program Files (x86)\Steam`, `C:\Program Files\Steam`; Linux `~/.local/share/Steam`, `~/.steam/steam`,
`~/.steam/root`, `~/.var/app/com.valvesoftware.Steam/data/Steam`. Сортируется и дедуплицируется.

`battlenet_product_dbs()` — кандидаты `product.db`: Windows `C:\ProgramData\Battle.net\Agent\product.db` и
`...\Agent\data\product.db`; Linux: `~/.wine/drive_c/ProgramData/...`, `~/Games/battlenet/drive_c/...`,
Lutris `~/.local/share/lutris/runners/wine/battlenet/drive_c/...`, а также все Proton-префиксы
`~/.steam/steam/steamapps/compatdata/*/pfx/drive_c/ProgramData/...` и `~/.local/share/Steam/.../compatdata/*/pfx/...`.

## config.rs — конфиг `config.toml`

`Config` (`#[serde(default)]`, `Default`): `steam: SteamConfig`, `epic: EpicConfig`, `battlenet: BattlenetConfig`,
`proton: ProtonConfig`, `downloads: DownloadsConfig`. `Config::load(path)` читает TOML (нет файла → `Default`),
`save(path)` пишет TOML (создаёт папку? родитель создаётся при необходимости — см. реализацию), `enabled(store)`.

    [steam]
    enabled = true           # плагин включён (Launcher::new не создаёт выключенный провайдер)
    steam_id = "7656..."     # SteamID64 из OpenID-входа
    steam_name = "MYM812"    # ник из профиля Steam
    api_key = ""             # наследие (Web API не используется)
    local_roots = []         # явные корни Steam; пусто = автопоиск
    launch_silent = true     # запускать Steam-игры без окна Steam (steam -silent, затем steam://run/<appid>; Linux)

    [epic]
    enabled = true
    legendary_bin = ""       # пусто = ~/.config/812glauncher/bin/legendary (автоскачивание)
    access_token = ""        # OAuth Epic (заполняется после входа)
    refresh_token = ""
    account_id = ""
    display_name = ""
    expires_epoch = 0        # unix-время истечения access_token
    # EpicConfig::authorized() = непустой access_token (и refresh_token/account_id по смыслу)

    [battlenet]
    enabled = true
    product_db = ""          # пусто = автопоиск product.db (Windows, Wine, Lutris, Proton)
    account = ""             # battleTag/displayName из веб-сессии (кэш battlenet-web.json)
    auto_close_after_game = false  # закрывать Battle.net после выхода из игры (запуск через Battle.net)

    [proton]
    enabled = true
    tool = ""                # name выбранной сборки ProtonTool (например "Proton 11.0"); пусто = не использовать

    [overlay]              # Внутриигровой оверлей (см. overlay.md)
    enabled = true
    visible = true         # переключается Shift+Num 8
    fps = true
    cpu = true
    ram = true
    gpu = true
    vram = true
    position = "top-left"  # top-left | top-right | bottom-left | bottom-right
    orientation = "horizontal"  # horizontal | vertical
    order = ["fps", "cpu", "ram", "gpu", "vram"]

    [downloads]
    speed_limit_mbps = 0.0   # ограничение скорости загрузки установок Epic, 0 = без ограничения (Unix)
