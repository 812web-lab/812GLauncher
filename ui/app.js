/* 812GLauncher UI. Чистый JS без сборщика: в Tauri вызывает команды ядра,
   в обычном браузере работает на демо-данных (удобно смотреть дизайн). */
(function () {
  'use strict';

  const $ = (id) => document.getElementById(id);

  const STORES = {
    steam: { title: 'STEAM', short: 'STEAM' },
    epic: { title: 'EPIC GAMES', short: 'EPIC' },
    battlenet: { title: 'BATTLE.NET', short: 'BATTLE.NET' },
  };

  const hasTauri = !!(window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke);

  /* ------------------------------------------------------------------ демо-режим */
  const MOCK = {
    config: {
      steam: { enabled: true, steam_id: '', steam_name: '', api_key: '', local_roots: [], launch_silent: true },
      epic: { enabled: true, legendary_bin: 'legendary', access_token: '', refresh_token: '', account_id: '', display_name: '', expires_epoch: 0 },
      battlenet: { enabled: true, product_db: '', account: '', auto_close_after_game: false, use_proton: true },
      proton: { enabled: true, tool: '' },
      downloads: { speed_limit_mbps: 0, install_dir: '' },
      ui: { accent: '#2BAD72' },
      overlay: {
        enabled: true, visible: true, fps: true, cpu: true, cpu_temp: true, ram: true, gpu: true, gpu_temp: true, vram: true,
        position: 'top-left', orientation: 'horizontal',
        order: ['fps', 'cpu', 'cpu_temp', 'ram', 'gpu', 'gpu_temp', 'vram'],
      },
    },
    protonTools: [
      { name: 'Proton 9.0 (Beta)', dir: '/home/user/.steam/steam/steamapps/common/Proton 9.0 (Beta)', script: '/home/user/.steam/steam/steamapps/common/Proton 9.0 (Beta)/proton', wine: '/home/user/.steam/steam/steamapps/common/Proton 9.0 (Beta)/files/bin/wine64', source: 'steam' },
      { name: 'Proton - Experimental', dir: '/home/user/.steam/steam/steamapps/common/Proton - Experimental', script: '/home/user/.steam/steam/steamapps/common/Proton - Experimental/proton', wine: '/home/user/.steam/steam/steamapps/common/Proton - Experimental/files/bin/wine64', source: 'steam' },
      { name: 'GE-Proton10-4', dir: '/home/user/.steam/steam/compatibilitytools.d/GE-Proton10-4', script: '/home/user/.steam/steam/compatibilitytools.d/GE-Proton10-4/proton', wine: '/home/user/.steam/steam/compatibilitytools.d/GE-Proton10-4/files/bin/wine64', source: 'custom' },
    ],
    profiles: {
      profiles: [{ id: 'p1', nickname: 'Мирослав', telegram_id: null, created_epoch: 0 }],
      current: 'p1',
    },
    installs: {},
    report: {
      games: [
        { store: 'steam', id: '400', title: 'Portal', installed: true, size_bytes: 7_300_000_000, source: 'account', install_path: '/home/user/Steam/steamapps/common/Portal', extra: { playtime_minutes: 320, playtime_tracked_minutes: 37, last_played: Math.floor(Date.now() / 1000) - 1800 } },
        { store: 'steam', id: '730', title: 'Counter-Strike 2', installed: false, size_bytes: null, source: 'account', extra: { playtime_minutes: 120 } },
        { store: 'steam', id: '620', title: 'Portal 2', installed: false, size_bytes: null, source: 'account', extra: { playtime_minutes: 45 } },
        { store: 'steam', id: '1142710', title: 'Total War: WARHAMMER III', installed: true, size_bytes: 98_000_000_000, source: 'account', install_path: '/home/user/Steam/steamapps/common/Total War WARHAMMER III', extra: { playtime_minutes: 610, update_required: true } },
        { store: 'epic', id: 'Sugar', title: 'AA Sugar', installed: true, size_bytes: 12_345_678_901, source: 'account', install_path: '/games/Sugar', extra: {} },
        { store: 'epic', id: 'Fortnite', title: 'Fortnite', installed: false, size_bytes: null, source: 'account', extra: {} },
        { store: 'battlenet', id: 'prometheus', title: 'Overwatch', installed: true, size_bytes: null, source: 'local', install_path: 'C:/Games/Overwatch', extra: { product_code: 'Pro', version: '2.15.0', playtime_tracked_minutes: 45, last_played: Math.floor(Date.now() / 1000) - 5400 } },
      ],
      statuses: [
        { store: 'steam', state: 'ready', message: 'Купленные игры подтягиваются из аккаунта' },
        { store: 'epic', state: 'needs_auth', message: 'Нужен вход в аккаунт Epic Games' },
        { store: 'battlenet', state: 'ready', message: 'Локальная библиотека Battle.net' },
      ],
      errors: [],
    },
  };

  async function mockInvoke(cmd, args) {
    switch (cmd) {
      case 'get_config':
        return JSON.parse(JSON.stringify(MOCK.config));
      case 'save_config':
        MOCK.config = args.config;
        return null;
      case 'statuses':
        return MOCK.report.statuses;
      case 'library':
        return JSON.parse(JSON.stringify(MOCK.report));
      case 'pick_folder':
        return '/home/user/Games812';
      case 'launch_direct':
        return { action: { kind: 'run', program: 'env', args: ['WINEPREFIX=/home/user/Games/Battle.net/pfx', 'wine64', 'Wow.exe'] }, executed: true, note: 'ДЕМО-РЕЖИМ: прямой запуск без Battle.net: ' + args.id };
      case 'battlenet_launcher_status':
        return { installed: true, exe: '/home/user/Games812/Battle.net/pfx/drive_c/Program Files (x86)/Battle.net/Battle.net Launcher.exe', prefix: '/home/user/Games812/Battle.net/pfx', base: '/home/user/Games812', bnet_dir: '/home/user/Games812/Battle.net', proton: 'Proton 11.0' };
      case 'battlenet_install':
        return { installer: '/home/user/Games812/Battle.net/Battle.net-Setup.exe', note: 'Установщик Battle.net скачан и запущен под Proton. Пройдите установку в открывшемся окне' };
      case 'battlenet_open':
        return { action: { kind: 'run', program: 'env', args: ['STEAM_COMPAT_DATA_PATH=/home/user/Games812/Battle.net', 'proton', 'run', 'Battle.net.exe', '--in-process-gpu'] }, executed: true, note: 'Battle.net запущен (Proton: Proton 11.0)' };
      case 'battlenet_stop':
        return 'Battle.net и его процессы закрыты';
      case 'install_pause':
        { const st = MOCK.installs[args.store + ':' + args.id]; if (st) { st.paused = true; } return null; }
      case 'install_resume':
        { const st = MOCK.installs[args.store + ':' + args.id]; if (st) { st.paused = false; } return null; }
      case 'install_cancel':
        { const st = MOCK.installs[args.store + ':' + args.id]; if (st) { st.state = 'cancelled'; st.paused = false; st.pid = 0; st.message = 'отменено'; } return null; }
      case 'verify_game':
        { MOCK.installs[args.store + ':' + args.id] = { store: args.store, id: args.id, title: args.id, state: 'verifying', kind: 'verify', pid: 1, paused: false, percent: 0, message: 'проверка файлов...', updated: 0 }; return { note: 'Проверка файлов запущена: ' + args.id }; }
      case 'uninstall_game':
        if (args.store === 'epic') {
          MOCK.installs['epic:' + args.id] = { store: 'epic', id: args.id, title: args.id, state: 'starting', kind: 'uninstall', pid: 1, paused: false, percent: 0, message: 'удаление...', updated: 0 };
          return { note: 'Удаление запущено: ' + args.id };
        }
        return { note: 'Удаление через Steam: ' + args.id };
      case 'game_details':
        if (args.store === 'steam') {
          return { description: 'Демо-описание игры: коротко о том, о чём игра.', release_date: '19 апр. 2011', developers: 'Valve', publishers: 'Valve', genres: 'Экшены, Головоломки', protondb: 'platinum' };
        }
        return { description: '', release_date: '', developers: '', publishers: '', genres: '', protondb: '' };
      case 'app_version':
        return '0.1.2';
      case 'startup_status':
        return { phase: 'done', percent: 100, downloaded_mb: 0, total_mb: 0, offline: false, message: 'СКАНИРОВАНИЕ ЗАВЕРШЕНО' };
      case 'check_update':
        return { current_version: '0.1.0', latest_version: '0.1.2', available: true, notes: 'Демо-обновление: улучшения оверлея и исправления.', pub_date: '2026-12-17', asset: { name: '812GLauncher_0.1.2_amd64.AppImage', url: 'https://example.com/demo.AppImage', sha256: 'demo' } };
      case 'install_update':
        return 'ДЕМО-РЕЖИМ: ОБНОВЛЕНИЕ УСТАНОВЛЕНО';
      case 'update_progress':
        return { active: false, percent: 100, downloaded_mb: 0, total_mb: 0, message: 'ГОТОВО' };
      case 'disk_free':
        return 512 * 1024 * 1024 * 1024;
      case 'overlay_metrics':
        return { fps: 60, cpu_percent: 18.4, cpu_temp_c: 62.4, ram_used_mb: 9216, ram_total_mb: 16000, gpu_percent: 42, gpu_temp_c: 48.6, vram_used_mb: 3100, vram_total_mb: 8192 };
      case 'overlay_poll':
        return { config: MOCK.config.overlay, metrics: { fps: 60, cpu_percent: 18.4, cpu_temp_c: 62.4, ram_used_mb: 9216, ram_total_mb: 16000, gpu_percent: 42, gpu_temp_c: 48.6, vram_used_mb: 3100, vram_total_mb: 8192 }, accent: '#2BAD72' };
      case 'overlay_toggle': {
        const ov = MOCK.config.overlay;
        ov.visible = !ov.visible;
        return ov.visible;
      }
      case 'proton_tools':
        return JSON.parse(JSON.stringify(MOCK.protonTools));
      case 'steam_login':
        MOCK.config.steam.steam_id = '76561198000000000';
        MOCK.config.steam.steam_name = 'Player';
        return { display_name: 'Player' };
      case 'steam_store_login':
        MOCK.report.games.push({ store: 'steam', id: '730', title: 'Counter-Strike 2', installed: false, size_bytes: null, source: 'account', extra: { playtime_minutes: 0 } });
        return { count: 1, account: 'Player' };
      case 'battlenet_login':
        MOCK.config.battlenet.account = 'Player#1234';
        return { count: 0, account: 'Player#1234' };
      case 'steam_logout':
        MOCK.config.steam.steam_id = '';
        MOCK.config.steam.steam_name = '';
        return null;
      case 'open_link':
        return null;
      case 'profiles_list':
        return JSON.parse(JSON.stringify(MOCK.profiles));
      case 'profile_register':
        {
          const p = { id: 'p' + (MOCK.profiles.profiles.length + 1), nickname: args.nickname, telegram_id: null, created_epoch: 0 };
          MOCK.profiles.profiles.push(p);
          MOCK.profiles.current = p.id;
          return p;
        }
      case 'profile_switch':
        MOCK.profiles.current = args.id;
        return MOCK.profiles.profiles.find((p) => p.id === args.id) || null;
      case 'profile_logout':
        MOCK.profiles.current = null;
        return null;
      case 'epic_login_begin':
        return 'https://www.epicgames.com/id/login?redirectUrl=https%3A%2F%2Fwww.epicgames.com%2Fid%2Fapi%2Fredirect%3FclientId%3D34a02cf8f4414e29b15921876da36f9a%26responseType%3Dcode';
      case 'epic_login_finish':
        MOCK.config.epic.account_id = 'acc1';
        MOCK.config.epic.display_name = 'Player';
        MOCK.config.epic.access_token = 'mock';
        MOCK.config.epic.refresh_token = 'mock';
        return { display_name: 'Player' };
      case 'epic_logout':
        MOCK.config.epic.account_id = '';
        MOCK.config.epic.display_name = '';
        MOCK.config.epic.access_token = '';
        MOCK.config.epic.refresh_token = '';
        return null;
      case 'install_game':
        if (args.store === 'epic') {
          MOCK.installs['epic:' + args.id] = { store: 'epic', id: args.id, title: args.id, state: 'downloading', kind: 'install', pid: 1, paused: false, percent: 0, message: 'подготовка установки...', install_size_mb: 30500, download_size_mb: 29000, downloaded_mb: 0, download_speed_mbps: 0, disk_write_mbps: 0, eta: '', speed_limit_mbps: 0, updated: 0 };
          const chosen = args.components || [];
          const langs = args.languages || [];
          const lgArgs = ['install', '--yes'].concat(chosen.length ? chosen.map((c) => '--install-tag ' + c) : ['--skip-sdl']).concat([args.id]);
          return { action: { kind: 'run', program: 'legendary', args: lgArgs }, executed: true, note: 'Установка запущена: ' + args.id + (chosen.length ? ' (компоненты: ' + chosen.join(', ') + ')' : '') + (langs.length ? ' (языки: ' + langs.join(', ') + ')' : '') };
        }
        return { action: { kind: 'open_url', url: 'steam://install/' + args.id }, executed: true, note: 'ДЕМО-РЕЖИМ (браузер): ' + args.id };
      case 'epic_components':
        if (args.id === 'Fortnite') {
          return {
            components: [
              { id: '__required', name: 'Fortnite Core, Battle Royale, and Save the World', description: 'Common files required to play Fortnite plus the entirety of Battle Royale and Save the World.', tags: ['CosmeticPreInstall', 'FortniteBR', 'Langru', ''], required: true },
              { id: 'epic_assets', name: 'Epic Quality Assets (Streamed by default)', description: 'Epic quality assets, streamed by default.', tags: ['FortniteBREpicOptionalInstall'], required: false },
              { id: 'high_assets', name: 'High Quality Assets (Streamed by default)', description: 'High quality assets, streamed by default.', tags: ['FortniteBRHighOptionalInstall'], required: false },
            ],
            languages: [
              { id: 'de', name: 'Deutsch', tag: 'Langde' },
              { id: 'es419', name: 'Espa\u00f1ol (Latinoam\u00e9rica)', tag: 'Langes419' },
              { id: 'esES', name: 'Espa\u00f1ol (Espa\u00f1a)', tag: 'LangesES' },
              { id: 'fr', name: 'Fran\u00e7ais', tag: 'Langfr' },
              { id: 'it', name: 'Italiano', tag: 'Langit' },
              { id: 'pl', name: 'Polski', tag: 'Langpl' },
              { id: 'ru', name: '\u0420\u0443\u0441\u0441\u043a\u0438\u0439', tag: 'Langru' },
              { id: 'cn', name: '\u4e2d\u6587\uff08\u7b80\u4f53\uff09', tag: 'LangzhCN' },
            ],
          };
        }
        return { components: [], languages: [] };
      case 'game_requirements':
        if (args.store === 'steam') {
          return {
            minimum: '- ОС *: Windows 7 / Vista / XP\n- Процессор: Pentium 4 3 ГГц / Dual Core 2.0\n- Оперативная память: 2 GB ОЗУ\n- Видеокарта: 128 МБ видеопамяти, DirectX 9.0c\n- Место на диске: 10 GB',
            recommended: '- ОС *: Windows 10\n- Процессор: Intel Core i5\n- Оперативная память: 8 GB ОЗУ\n- Видеокарта: 2 GB, DirectX 11',
            source: 'steam',
          };
        }
        if (args.store === 'epic') {
          return {
            minimum: '- ОС: Windows 10 64-bit\n- Процессор: Core i3-3225 3.3 ГГц\n- Оперативная память: 8 GB\n- Видеокарта: Intel HD 4000 / Radeon R7 240\n- Место на диске: 30 GB',
            recommended: '- ОС: Windows 11 64-bit\n- Процессор: Core i5-7300U 3.5 ГГц\n- Оперативная память: 16 GB\n- Видеокарта: GTX 960 / R9 280',
            source: 'epic',
          };
        }
        return { minimum: '', recommended: '', source: 'battlenet' };
      case 'install_states':
        for (const k in MOCK.installs) {
          const st = MOCK.installs[k];
          if (st.paused) continue;
          if (st.state === 'starting' || st.state === 'downloading' || st.state === 'verifying') {
            if (!st.kind) st.kind = 'install';
            if (st.kind === 'uninstall') { st.state = 'done'; st.message = 'удалено'; st.title = st.title || st.id; continue; }
            st.percent = Math.min(100, Math.round((st.percent || 0) + 17));
            st.state = st.percent >= 100 ? 'done' : (st.kind === 'verify' ? 'verifying' : 'downloading');
            if (st.kind === 'verify') { st.message = 'Verifying files: ' + st.percent + '%'; continue; }
            const lim = (MOCK.config.downloads && MOCK.config.downloads.speed_limit_mbps) || 0;
            st.install_size_mb = 30500;
            st.download_size_mb = 29000;
            st.downloaded_mb = Math.round(st.install_size_mb * st.percent / 1000 * 10) / 10;
            st.download_speed_mbps = lim > 0 ? Math.min(24.5, lim) : 24.5;
            st.disk_write_mbps = Math.min(st.download_speed_mbps, 18.2);
            st.eta = st.state === 'done' ? '' : '00:1' + Math.max(0, 9 - Math.floor(st.percent / 12)) + ':30';
            st.speed_limit_mbps = lim;
            st.message = st.state === 'done' ? 'установлено' : '= Progress: ' + st.percent.toFixed(2) + '%';
          }
        }
        return JSON.parse(JSON.stringify(Object.values(MOCK.installs)));
      case 'launch_game':
        return { action: { kind: 'open_url', url: 'steam://run/' + args.id }, executed: true, note: 'ДЕМО-РЕЖИМ (браузер): ' + args.id };
      case 'system_info':
        return {
          os_name: 'Arch Linux', kernel: '7.2.7-arch1-1', desktop: 'KDE Plasma 6 (Wayland)',
          hostname: 'DEMO-PC', cpu_model: 'Intel(R) Core(TM) i7-13650HX', cpu_threads: 20,
          ram_used_mb: 9312, ram_total_mb: 15921, gpu_name: 'NVIDIA GeForce RTX 4060 Laptop GPU', gpu_vram_mb: 8188,
        };
      default:
        throw new Error('неизвестная команда ' + cmd);
    }
  }

  function invoke(cmd, args) {
    if (hasTauri) return window.__TAURI__.core.invoke(cmd, args || {});
    return mockInvoke(cmd, args || {});
  }

  /* ------------------------------------------------------------------ состояние */
  const state = {
    config: null,
    report: { games: [], statuses: [], errors: [] },
    storeFilter: 'all',   // 'all' = «БИБЛИОТЕКА» (все магазины вместе)
    stateFilter: 'all',   // 'all' | 'installed' | 'available'
    search: '',
    selectedKey: null,
    busy: false,
    protonTools: [],
    profiles: { profiles: [], current: null },
    installs: {},
    installTimer: null,
    requirements: {},
    reqLoading: {},
    details: {},
    detailsLoading: {},
    sortMode: 'default',
    favorites: [],
    overlayDraft: null,
    bnetLauncher: null,
    systemInfo: null,
    bnetPolling: null,
    settingsTab: 'stores',
    update: null,
    updatePolling: null,
    launcherVersion: '',
    components: {},
    compChoice: {},
    compLangChoice: {},
    compGame: null,
    compComps: [],
    compLangs: [],
    compSelected: {},
    compLangSel: {},
    view: 'library',
  };

  /* ------------------------------------------------------------------ утилиты */
  const esc = (s) =>
    String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  const keyOf = (g) => g.store + ':' + g.id;

  function fmtSize(bytes) {
    if (bytes == null || !isFinite(bytes)) return 'НЕТ ДАННЫХ';
    const gb = bytes / 1e9;
    if (gb >= 1) return gb.toFixed(1) + ' ГБ';
    return Math.max(1, Math.round(bytes / 1e6)) + ' МБ';
  }

  function fmtPlaytime(minutes) {
    if (typeof minutes !== 'number') return null;
    if (minutes < 60) return minutes + ' МИН';
    return Math.round(minutes / 60) + ' Ч';
  }

  /* Избранное: хранится локально в браузере/webview (ключи "store:id"). */
  function loadFavs() {
    try {
      const a = JSON.parse(localStorage.getItem('812gl-favorites') || '[]');
      return Array.isArray(a) ? a : [];
    } catch (e) {
      return [];
    }
  }
  function saveFavs() {
    try { localStorage.setItem('812gl-favorites', JSON.stringify(state.favorites || [])); } catch (e) { /* нет хранилища */ }
  }
  function isFav(g) { return (state.favorites || []).includes(keyOf(g)); }
  function toggleFav(g) {
    const k = keyOf(g);
    const i = (state.favorites || []).indexOf(k);
    if (i >= 0) state.favorites.splice(i, 1); else state.favorites.push(k);
    saveFavs();
    renderStateRow();
    renderGameList();
    renderGamePage();
    showToast((i >= 0 ? 'УБРАНО ИЗ ИЗБРАННОГО: ' : 'В ИЗБРАННОЕ: ') + g.title, 2500);
  }

  /* Дата и время для заметок синхронизации. */
  function fmtDateTime(ms) {
    if (!ms) return '';
    const d = new Date(ms);
    const p = (n) => String(n).padStart(2, '0');
    return p(d.getDate()) + '.' + p(d.getMonth() + 1) + '.' + d.getFullYear() + ' ' + p(d.getHours()) + ':' + p(d.getMinutes());
  }
  function storeMinutesOf(g) {
    const ex = g.extra || {};
    return (typeof ex.playtime_minutes === 'number' ? ex.playtime_minutes : 0) +
      (typeof ex.playtime_tracked_minutes === 'number' ? ex.playtime_tracked_minutes : 0);
  }

  function timeNow() {
    const d = new Date();
    return String(d.getHours()).padStart(2, '0') + ':' + String(d.getMinutes()).padStart(2, '0');
  }

  function setStatus(text) {
    $('statusText').textContent = text;
  }

  let toastTimer = null;
  function showToast(text, ms) {
    const t = $('toast');
    t.textContent = text;
    t.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { t.hidden = true; }, ms || 5000);
  }

  /* Иконки магазинов: буква (S / E / B) 3x5 в квадратике 9x9, с отступом от рамки. */
  const LETTERS = {
    steam: ['.##', '#..', '.#.', '..#', '##.'],
    epic: ['###', '#..', '##.', '#..', '###'],
    battlenet: ['##.', '#.#', '##.', '#.#', '##.'],
  };

  function logo(store) {
    const letter = LETTERS[store];
    if (!letter) return '';
    const rows = ['#########', '#.......#'];
    for (const r of letter) rows.push('#..' + r + '..#');
    rows.push('#.......#', '#########');
    let rects = '';
    for (let y = 0; y < rows.length; y++) {
      for (let x = 0; x < rows[y].length; x++) {
        if (rows[y][x] === '#') rects += '<rect x="' + x + '" y="' + y + '" width="1" height="1"/>';
      }
    }
    return '<svg class="store-logo" viewBox="0 0 9 9" shape-rendering="crispEdges" fill="currentColor" aria-hidden="true">' + rects + '</svg>';
  }

  /* ------------------------------------------------------------------ фильтры и список игр */
  function allGames() {
    return state.report.games || [];
  }

  function countInstalled(list) {
    return list.filter((g) => g.installed).length;
  }

  function visibleGames() {
    const q = state.search.trim().toLowerCase();
    const list = allGames().filter((g) => {
      if (state.storeFilter !== 'all' && g.store !== state.storeFilter) return false;
      if (state.stateFilter === 'installed' && !g.installed) return false;
      if (state.stateFilter === 'available' && g.installed) return false;
      if (state.stateFilter === 'favorite' && !isFav(g)) return false;
      if (!q) return true;
      return g.title.toLowerCase().includes(q) || String(g.id).toLowerCase().includes(q);
    });
    const mode = state.sortMode || 'default';
    const num = (g, f) => (g.extra && typeof g.extra[f] === 'number' ? g.extra[f] : 0);
    list.sort((a, b) => {
      if (mode === 'name') return a.title.toLowerCase().localeCompare(b.title.toLowerCase());
      if (mode === 'playtime') return storeMinutesOf(b) - storeMinutesOf(a) || a.title.localeCompare(b.title);
      if (mode === 'size') return (b.size_bytes || 0) - (a.size_bytes || 0) || a.title.localeCompare(b.title);
      if (mode === 'recent') return num(b, 'last_played') - num(a, 'last_played') || a.title.localeCompare(b.title);
      if (a.installed !== b.installed) return a.installed ? -1 : 1;
      return a.title.toLowerCase().localeCompare(b.title.toLowerCase());
    });
    return list;
  }

  function renderStoreRow() {
    const games = allGames();
    const statuses = state.report.statuses || [];
    const chips = [];
    chips.push(
      '<button class="chip' + (state.storeFilter === 'all' ? ' active' : '') + '" data-store="all">' +
      'БИБЛИОТЕКА<span class="count">' + games.length + '</span></button>'
    );
    for (const s of statuses) {
      const meta = STORES[s.store] || { short: s.store.toUpperCase() };
      const count = games.filter((g) => g.store === s.store).length;
      chips.push(
        '<button class="chip' + (state.storeFilter === s.store ? ' active' : '') + '" data-store="' + esc(s.store) + '">' +
        logo(s.store) + esc(meta.short) + '<span class="count">' + count + '</span></button>'
      );
    }
    $('storeRow').innerHTML = chips.join('');
  }

  function renderStateRow() {
    const base = allGames().filter((g) => state.storeFilter === 'all' || g.store === state.storeFilter);
    const installed = countInstalled(base);
    const available = base.length - installed;
    const favCount = base.filter((g) => isFav(g)).length;
    const items = [
      ['all', 'ВСЕ', base.length],
      ['installed', 'УСТАНОВЛЕНО', installed],
      ['available', 'ДОСТУПНО', available],
      ['favorite', 'ИЗБРАННОЕ', favCount],
    ];
    $('stateRow').innerHTML = items.map(([val, label, count]) =>
      '<button class="chip' + (state.stateFilter === val ? ' active' : '') + '" data-state="' + val + '">' +
      label + '<span class="count">' + count + '</span></button>'
    ).join('');
  }

  function renderGameList() {
    const games = visibleGames();
    const list = $('gameList');
    if (!games.length) {
      list.innerHTML = '<div class="gamelist-empty">' + (allGames().length === 0
        ? 'БИБЛИОТЕКА ПУСТА.<br>ПОДКЛЮЧИТЕ МАГАЗИН В НАСТРОЙКАХ'
        : 'НИЧЕГО НЕ НАЙДЕНО') + '</div>';
      return;
    }
    // Иконка магазина только у установленных игр; у остальных ярлыков нет.
    list.innerHTML = games.map((g) => {
      const sel = state.selectedKey === keyOf(g) ? ' selected' : '';
      const remote = g.installed ? '' : ' remote';
      const badge = g.installed ? logo(g.store) : '';
      return (
        '<button class="game-row' + remote + sel + '" data-key="' + esc(keyOf(g)) + '" title="' + esc(g.title) + '">' +
        '<span class="game-name">' + esc(g.title) + '</span>' + badge +
        '</button>'
      );
    }).join('');
  }

  /* ------------------------------------------------------------------ карточка игры */
  /* Страница игры в магазине (для кнопки с глазиком): Steam — по appid, Epic — поиск по названию,
     Battle.net — официальный сайт серии по коду продукта. */
  function storePageUrl(g) {
    const id = String(g.id || '');
    if (g.store === 'steam') return id ? 'https://store.steampowered.com/app/' + encodeURIComponent(id) + '/' : '';
    if (g.store === 'epic') return 'https://store.epicgames.com/ru/browse?q=' + encodeURIComponent(g.title || id);
    if (g.store === 'battlenet') {
      const code = String((g.extra && g.extra.product_code) || id).toUpperCase();
      const map = {
        WOW: 'https://worldofwarcraft.blizzard.com/ru-ru/',
        WOWF: 'https://worldofwarcraft.blizzard.com/ru-ru/',
        WOWC: 'https://worldofwarcraft.blizzard.com/ru-ru/',
        WTCG: 'https://hearthstone.blizzard.com/ru-ru',
        FEN: 'https://diablo4.blizzard.com/ru-ru',
        D3: 'https://diablo3.blizzard.com/ru-ru',
        OSI: 'https://diablo2.blizzard.com/ru-ru',
        PRO: 'https://overwatch.blizzard.com/ru-ru',
        S2: 'https://starcraft2.blizzard.com/ru-ru',
        S1: 'https://starcraft.blizzard.com/ru-ru',
        W3: 'https://warcraft3.blizzard.com/ru-ru',
        HERO: 'https://heroesofthestorm.blizzard.com/ru-ru',
      };
      return map[code] || 'https://www.blizzard.com/ru-ru/';
    }
    return '';
  }

  function selectedGame() {
    if (!state.selectedKey) return null;
    return allGames().find((g) => keyOf(g) === state.selectedKey) || null;
  }

  function renderGamePage() {
    const page = $('gamePage');
    const g = selectedGame();
    if (!g) {
      page.innerHTML = '<div class="page-empty">ВЫБЕРИТЕ ИГРУ В БИБЛИОТЕКЕ<br>КЛИКНИТЕ ПО НАЗВАНИЮ, ЧТОБЫ ОТКРЫТЬ КАРТОЧКУ</div>';
      return;
    }
    const meta = STORES[g.store] || { title: g.store.toUpperCase() };
    const installed = !!g.installed;
    const source = g.source === 'account' ? 'КУПЛЕНО В АККАУНТЕ' : 'НАЙДЕНО ЛОКАЛЬНО';

    // Установка в процессе: прогресс из installs.json (опрос install_states).
    const inst = state.installs[g.store + ':' + g.id];
    const taskActiveStates = ['starting', 'downloading', 'installing', 'verifying'];
    const installing = !!(inst && taskActiveStates.includes(inst.state));
    const installFailed = !!(inst && inst.state === 'error');
    const taskKind = (inst && inst.kind) || 'install';
    const taskPaused = !!(inst && inst.paused);
    const taskWord = taskKind === 'verify' ? 'ПРОВЕРКА' : 'УСТАНОВКА';
    const taskPctText = taskWord + ' ' + Math.round((inst && inst.percent) || 0) + '%';

    // Как в Steam: сколько весит игра, сколько скачано, скорость загрузки и запись на диск.
    function fmtMb(mb) {
      const v = Number(mb) || 0;
      if (v >= 1024) return (v / 1024).toFixed(2) + ' ГБ';
      if (v >= 1) return v.toFixed(1) + ' МБ';
      return '0 МБ';
    }
    let installStatsHtml = '';
    if (installing && inst) {
      let statsHtml = '';
      if (taskKind === 'install') {
        const totalMb = (inst.install_size_mb && inst.install_size_mb > 0) ? inst.install_size_mb : (inst.download_size_mb || 0);
        const dlMb = inst.downloaded_mb || 0;
        const rowsI = [];
        rowsI.push(['ВЕС ИГРЫ', totalMb > 0 ? fmtMb(totalMb) : '...']);
        rowsI.push(['СКАЧАНО', fmtMb(dlMb) + (totalMb > 0 ? ' / ' + fmtMb(totalMb) : '') + ' (' + Math.round(inst.percent || 0) + '%)']);
        let speed = taskPaused ? 'ПАУЗА' : fmtMb(inst.download_speed_mbps || 0) + '/С';
        if (inst.speed_limit_mbps && inst.speed_limit_mbps > 0) speed += ' (ЛИМИТ ' + fmtMb(inst.speed_limit_mbps) + '/С)';
        rowsI.push(['СКОРОСТЬ ЗАГРУЗКИ', speed]);
        rowsI.push(['ЗАПИСЬ НА ДИСК', fmtMb(inst.disk_write_mbps || 0) + '/С']);
        if (inst.eta) rowsI.push(['ОСТАЛОСЬ', String(inst.eta)]);
        statsHtml = '<div class="install-stats">' + rowsI.map(([k, v]) =>
          '<div class="meta-row"><span class="k">' + esc(k) + '</span><span class="v">' + esc(v) + '</span></div>').join('') + '</div>';
      } else if (taskKind === 'verify') {
        statsHtml = '<div class="install-stats"><div class="meta-row"><span class="k">ПРОВЕРКА ФАЙЛОВ</span><span class="v">' + Math.round(inst.percent || 0) + '%</span></div></div>';
      }
      let controls = '';
      if (g.store === 'epic') {
        controls = '<div class="install-controls">' +
          (taskPaused ? '<button class="btn" data-inst="resume">ПРОДОЛЖИТЬ</button>' : '<button class="btn" data-inst="pause">ПАУЗА</button>') +
          '<button class="btn" data-inst="cancel">ОТМЕНА</button></div>';
      }
      installStatsHtml = statsHtml + controls;
    }

    // Кнопка как в Steam: «ИГРАТЬ» у установленной, «УСТАНОВИТЬ» у доступной.
    // У Battle.net две кнопки: приоритетная «ИГРАТЬ ЧЕРЕЗ BATTLE.NET» и запасная «ИГРАТЬ БЕЗ BATTLE.NET»
    // (прямой запуск exe игры через Proton, экономит 5-6 ГБ RAM).
    let primary, secondary = '';
    if (installing) {
      primary = '<button class="btn-play" disabled>' + (taskPaused ? 'ПАУЗА ' : '') + taskPctText + '</button>';
    } else if (installed) {
      if (g.store === 'battlenet') {
        primary = '<button class="btn-play" data-act="launch">ИГРАТЬ ЧЕРЕЗ BATTLE.NET</button>';
        secondary = '<button class="btn" data-act="launch_direct">ИГРАТЬ БЕЗ BATTLE.NET</button>';
      } else {
        primary = '<button class="btn-play" data-act="launch">ИГРАТЬ</button>';
        secondary = '<button class="btn" data-act="install">ПЕРЕУСТАНОВИТЬ</button>';
      }
    } else if (g.store === 'battlenet') {
      primary = '<button class="btn-play" data-act="install">УСТАНОВИТЬ</button>' +
                '<button class="btn" data-act="launch">ИГРАТЬ ЧЕРЕЗ BATTLE.NET</button>';
    } else {
      primary = '<button class="btn-play" data-act="install">УСТАНОВИТЬ</button>';
    }
    let extraActions = '';
    if (installed && !installing) {
      if (g.store === 'epic') extraActions += '<button class="btn btn-small" data-act="verify" title="Проверить целостность файлов игры">ПРОВЕРИТЬ ФАЙЛЫ</button>';
      if (g.store !== 'battlenet') extraActions += '<button class="btn btn-small" data-act="uninstall" title="Удалить игру">УДАЛИТЬ</button>';
    }

    // Детали игры (описание, дата выхода, жанры, оценка ProtonDB): ленивая загрузка.
    const dkey = g.store + ':' + g.id;
    const det = state.details[dkey];
    if (!det && !state.detailsLoading[dkey]) {
      state.detailsLoading[dkey] = true;
      invoke('game_details', { store: g.store, id: g.id })
        .then((d) => { state.details[dkey] = d || {}; })
        .catch(() => { state.details[dkey] = {}; })
        .finally(() => { state.detailsLoading[dkey] = false; if (state.selectedKey === keyOf(g) && state.view === 'library') renderGamePage(); });
    }

    // Системные требования (ленивая загрузка из магазина + кэш в ядре).
    const rkey = g.store + ':' + g.id;
    const req = state.requirements[rkey];
    let reqHtml = '';
    if (!req) {
      reqHtml = '<div class="req-note">ЗАГРУЗКА ТРЕБОВАНИЙ...</div>';
      loadRequirements(g);
    } else if (!req.minimum && !req.recommended) {
      reqHtml = '<div class="req-note">' + (g.store === 'battlenet'
        ? 'BATTLE.NET не отдаёт системные требования через API.'
        : 'Магазин не отдал системные требования для этой игры.') + '</div>';
    } else {
      if (req.minimum) reqHtml += '<div class="section-label">МИНИМАЛЬНЫЕ</div><div class="req-text">' + esc(req.minimum) + '</div>';
      if (req.recommended) reqHtml += '<div class="section-label">РЕКОМЕНДУЕМЫЕ</div><div class="req-text">' + esc(req.recommended) + '</div>';
      const srcName = req.source === 'steam' ? 'STEAM' : (req.source === 'epic' ? 'EPIC GAMES' : '');
      if (srcName) reqHtml += '<div class="req-source">ИСТОЧНИК: ' + srcName + '</div>';
    }

    const rows = [];
    rows.push(['МАГАЗИН', meta.title]);
    rows.push(['ИСТОЧНИК', source]);
    rows.push(['РАЗМЕР', fmtSize(g.size_bytes)]);
    // Время в игре: данные магазина + то, что лаунчер насчитал сам (Epic, Battle.net).
    const ex = g.extra || {};
    // Два отдельных счётчика: время из магазина и время, наигранное именно через лаунчер.
    const storeMin = typeof ex.playtime_minutes === 'number' ? ex.playtime_minutes : null;
    const trackedMin = typeof ex.playtime_tracked_minutes === 'number' ? ex.playtime_tracked_minutes : null;
    rows.push(['ВРЕМЯ В ИГРЕ (МАГАЗИН)', storeMin !== null ? (storeMin > 0 ? fmtPlaytime(storeMin) : '0 МИН') : 'НЕ ОТДАЁТСЯ']);
    rows.push(['ЧЕРЕЗ ЛАУНЧЕР', trackedMin !== null ? (trackedMin > 0 ? fmtPlaytime(trackedMin) : '0 МИН') : '0 МИН']);
    const PD_LABELS = { platinum: 'ПЛАТИНА', gold: 'ЗОЛОТО', silver: 'СЕРЕБРО', bronze: 'БРОНЗА', borked: 'НЕ ЗАПУСКАЕТСЯ', pending: 'МАЛО ОТЧЁТОВ' };
    if (det) {
      if (det.release_date) rows.push(['ДАТА ВЫХОДА', String(det.release_date)]);
      if (det.developers) rows.push(['РАЗРАБОТЧИК', String(det.developers)]);
      if (det.publishers) rows.push(['ИЗДАТЕЛЬ', String(det.publishers)]);
      if (det.genres) rows.push(['ЖАНРЫ', String(det.genres)]);
      if (det.protondb) rows.push(['PROTONDB', PD_LABELS[String(det.protondb).toLowerCase()] || String(det.protondb).toUpperCase()]);
    }
    if (g.extra && g.extra.version) rows.push(['ВЕРСИЯ', String(g.extra.version)]);
    if (g.install_path) rows.push(['ПУТЬ УСТАНОВКИ', g.install_path]);
    rows.push(['ID', String(g.id)]);

    const storeUrl = storePageUrl(g);
    const eyeSvg = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square" aria-hidden="true">' +
      '<path d="M2 12c2.5-4.5 6-7 10-7s7.5 2.5 10 7c-2.5 4.5-6 7-10 7s-7.5-2.5-10-7z"/>' +
      '<circle cx="12" cy="12" r="3"/></svg>';
    const favSvg = '<svg viewBox="0 0 24 24" fill="' + (isFav(g) ? 'currentColor' : 'none') + '" stroke="currentColor" stroke-width="2" stroke-linecap="square" aria-hidden="true"><path d="M12 2l3.1 6.3 6.9 1-5 4.9 1.2 6.9L12 17.8 5.8 21.1 7 14.2 2 9.3l6.9-1z"/></svg>';
    page.innerHTML =
      '<div class="page-head">' +
        (storeUrl ? '<button type="button" class="eye-btn" data-open-store title="ОТКРЫТЬ СТРАНИЦУ ИГРЫ В МАГАЗИНЕ" aria-label="Открыть страницу игры в магазине">' + eyeSvg + '</button>' : '') +
        '<button type="button" class="fav-btn' + (isFav(g) ? ' active' : '') + '" data-fav title="' + (isFav(g) ? 'УБРАТЬ ИЗ ИЗБРАННОГО' : 'В ИЗБРАННОЕ') + '" aria-label="В избранное">' + favSvg + '</button>' +
        '<div class="kicker">' + logo(g.store) + '<span>' + esc(meta.title) + '</span><span class="sep">·</span>' +
        '<span>' + (installed ? 'УСТАНОВЛЕНА' : 'ДОСТУПНА') + '</span></div>' +
        '<h1 class="page-title">' + esc(g.title) + '</h1>' +
        ((det && det.description) ? '<div class="game-desc">' + esc(det.description) + '</div>' : '') +
        '<div class="page-rule"></div>' +
        '<div class="page-actions">' + primary + secondary + '</div>' +
        (extraActions ? '<div class="page-actions page-extra">' + extraActions + '</div>' : '') +
      '</div>' +
      '<div class="page-grid">' +
        '<div class="page-col">' +
          '<div class="section-label">ОБ ИГРЕ</div>' +
          '<div class="meta-list">' +
            rows.map(([k, v]) => '<div class="meta-row"><span class="k">' + esc(k) + '</span><span class="v">' + esc(v) + '</span></div>').join('') +
          '</div>' +
          '<div class="section-label">СИСТЕМНЫЕ ТРЕБОВАНИЯ</div>' +
          reqHtml +
        '</div>' +
        '<div class="page-col">' +
          '<div class="section-label">СОСТОЯНИЕ</div>' +
          '<div class="state-box">' +
            '<div class="state-big ' + (installed ? 'installed' : 'remote') + '">' +
              (installing
                ? (taskKind === 'uninstall' ? 'УДАЛЕНИЕ' : (taskPaused ? 'ПАУЗА ' : '') + taskPctText)
                : (installed ? 'УСТАНОВЛЕНА' : 'НЕ УСТАНОВЛЕНА')) + '</div>' +
            (installing
              ? '<div class="progress"><div class="progress-fill" style="width:' + Math.max(2, Math.min(100, Math.round(inst.percent || 0))) + '%"></div></div>' + installStatsHtml
              : '') +
            ((g.extra && g.extra.update_required)
              ? '<div class="state-warn">ТРЕБУЕТ ОБНОВЛЕНИЯ В STEAM</div>'
              : '') +
            '<div class="state-store">' + logo(g.store) + '<span>' + esc(meta.title) + '</span></div>' +
            '<div class="state-note">' + (installing
              ? esc(inst.message || 'загрузка...')
              : (installFailed
                ? 'ОШИБКА: ' + esc(inst.message || '')
                : (installed
                  ? 'Игра готова к запуску.'
                  : 'Игра доступна в вашей библиотеке. Нажмите «УСТАНОВИТЬ».'))) + '</div>' +
          '</div>' +
        '</div>' +
      '</div>';
  }

  /* ------------------------------------------------------------------ авторизация и профиль */
  function authorizedStores() {
    return (state.report.statuses || []).filter((s) => s.state === 'ready').map((s) => s.store);
  }

  function authLogosHtml() {
    const stores = authorizedStores();
    if (!stores.length) return '<span class="auth-none">НЕТ</span>';
    return stores.map((s) => '<span title="' + esc((STORES[s] || {}).title || s) + '">' + logo(s) + '</span>').join('');
  }

  function renderAuth() {
    $('authLogos').innerHTML = authLogosHtml();
    const pa = $('profileAuth');
    if (pa) pa.innerHTML = authLogosHtml();
  }

  /* Профиль: регистрация (ник выбирает сам пользователь), переключение, выход. */
  function renderProfile() {
    const holder = $('profileContent');
    if (!holder) return;
    const games = allGames();
    const installed = countInstalled(games);
    const statuses = state.report.statuses || [];
    const data = state.profiles || { profiles: [], current: null };
    const list = data.profiles || [];
    const cur = list.find((p) => p.id === data.current) || null;

    let storeTotal = 0;
    let trackedTotal = 0;
    for (const gg of games) {
      const ex = gg.extra || {};
      if (typeof ex.playtime_minutes === 'number') storeTotal += ex.playtime_minutes;
      if (typeof ex.playtime_tracked_minutes === 'number') trackedTotal += ex.playtime_tracked_minutes;
    }
    const cards = [
      [String(games.length), 'ВСЕГО ИГР'],
      [String(installed), 'УСТАНОВЛЕНО'],
      [String(games.length - installed), 'ДОСТУПНО'],
      [String(games.filter((gg) => isFav(gg)).length), 'ИЗБРАННОЕ'],
      [fmtPlaytime(storeTotal) || '0 МИН', 'ВРЕМЯ В ИГРАХ (МАГАЗИН)'],
      [fmtPlaytime(trackedTotal) || '0 МИН', 'ЧЕРЕЗ ЛАУНЧЕР'],
    ];
    for (const s of statuses) {
      const meta = STORES[s.store] || { short: s.store.toUpperCase() };
      cards.push([String(games.filter((g) => g.store === s.store).length), meta.short]);
    }
    const statsHtml = '<div class="profile-stats">' + cards.map(([n, t]) =>
      '<div class="stat"><span class="n">' + esc(n) + '</span><span class="t">' + esc(t) + '</span></div>'
    ).join('') + '</div>';

    const others = list.filter((p) => !cur || p.id !== cur.id);
    const otherRows = others.length
      ? '<div class="side-label">ДРУГИЕ ПРОФИЛИ</div><div class="profile-list">' +
        others.map((p) => '<button type="button" class="btn profile-pick" data-profile="' + esc(p.id) + '">' + esc(p.nickname) + '</button>').join('') +
        '</div>'
      : '';
    const supportBlock =
      '<div class="profile-support">' +
        '<div class="side-label">ОБРАТНАЯ СВЯЗЬ</div>' +
        '<div class="profile-actions profile-support-actions">' +
          '<button type="button" class="btn" id="bugReportBtn">СООБЩИТЬ О БАГЕ</button>' +
          '<button type="button" class="btn" id="featureRequestBtn">ПРЕДЛОЖИТЬ ОБНОВЛЕНИЕ</button>' +
        '</div>' +
        '<em class="profile-note">Кнопки пока не подключены: отправка баг-репортов и предложений появится после входа через Telegram и подключения единого Telegram-бота 812WEB.</em>' +
      '</div>';

    if (cur) {
      holder.innerHTML =
        '<h1 class="profile-name">' + esc(cur.nickname) + '</h1>' +
        '<div class="kicker">' + (cur.telegram_id ? 'TELEGRAM ПРИВЯЗАН' : 'ЛОКАЛЬНЫЙ ПРОФИЛЬ') + '</div>' +
        statsHtml +
        '<div class="side-label">АВТОРИЗОВАНО</div>' +
        '<div class="auth-logos auth-logos-big" id="profileAuth"></div>' +
        '<div class="profile-actions"><button type="button" class="btn" id="profileLogoutBtn">ВЫЙТИ ИЗ ПРОФИЛЯ</button></div>' +
        otherRows +
        supportBlock;
    } else {
      holder.innerHTML =
        '<div class="profile-register">' +
          '<div class="section-label">РЕГИСТРАЦИЯ ПРОФИЛЯ</div>' +
          '<label class="field"><span>НИК (ВЫБИРАЕТЕ САМИ)</span>' +
            '<input class="pixel-input" id="profileNickInput" maxlength="24" placeholder="например Мирослав" autocomplete="off" spellcheck="false"></label>' +
          '<div class="auth-actions">' +
            '<button type="button" class="btn btn-primary" id="profileRegisterBtn">СОЗДАТЬ ПРОФИЛЬ</button>' +
            '<button type="button" class="btn" id="telegramLoginBtn" disabled>ВОЙТИ ЧЕРЕЗ TELEGRAM</button>' +
          '</div>' +
          '<em class="profile-note">Вход через Telegram (OAuth) появится после подключения бота и домена. Сейчас профиль создаётся локально на этом компьютере.</em>' +
        '</div>' +
        statsHtml +
        otherRows +
        supportBlock;
    }
    renderAuth();
  }

  /* Требования подгружаются один раз на игру (ядро кэширует их на диске). */
  async function loadRequirements(g) {
    const rkey = g.store + ':' + g.id;
    if (state.reqLoading[rkey]) return;
    state.reqLoading[rkey] = true;
    try {
      const r = await invoke('game_requirements', { store: g.store, id: g.id, title: g.title });
      state.requirements[rkey] = r || { minimum: '', recommended: '', source: '' };
    } catch (e) {
      state.requirements[rkey] = { minimum: '', recommended: '', source: '' };
    }
    delete state.reqLoading[rkey];
    const cur = selectedGame();
    if (cur && cur.store === g.store && cur.id === g.id) renderGamePage();
  }

  async function loadProfiles() {
    try {
      const d = await invoke('profiles_list');
      state.profiles = d || { profiles: [], current: null };
    } catch (e) {
      state.profiles = { profiles: [], current: null };
    }
    renderProfile();
  }

  function renderAll() {
    renderStoreRow();
    renderStateRow();
    renderGameList();
    renderGamePage();
    renderAuth();
    renderProfile();
  }

  /* ------------------------------------------------------------------ действия */
  async function runAction(kind, game, components, languages) {
    if (state.busy || !game) return;
    state.busy = true;
    const kindLabel = kind === 'install' ? 'УСТАНОВКА: ' : (kind === 'launch_direct' ? 'ЗАПУСК БЕЗ BATTLE.NET: ' : 'ЗАПУСК: ');
    setStatus(kindLabel + game.title);
    try {
      let res;
      if (kind === 'install') {
        res = await invoke('install_game', {
          store: game.store,
          id: game.id,
          components: components || null,
          languages: languages === undefined ? null : languages,
        });
      } else if (kind === 'launch_direct') {
        res = await invoke('launch_direct', { store: game.store, id: game.id });
      } else {
        res = await invoke('launch_game', { store: game.store, id: game.id });
      }
      setStatus(res.note || 'ГОТОВО');
      if (kind === 'install') {
        // установка идёт в фоне: опрашиваем прогресс (install_states)
        if (game.store === 'epic') startInstallWatch();
        else if (game.store === 'steam') setTimeout(refresh, 4000);
      }
    } catch (e) {
      setStatus('ОШИБКА: ' + String(e));
      showToast(String(e), 7000);
    } finally {
      state.busy = false;
    }
  }

  /* Установка: для Epic-игр с selective downloads сначала спрашиваем компоненты и языки. */
  async function requestInstall(game) {
    if (state.busy || !game) return;
    if (game.store !== 'epic') {
      runAction('install', game);
      return;
    }
    const key = game.store + ':' + game.id;
    let opts = state.components[key];
    if (!opts) {
      try {
        opts = await invoke('epic_components', { id: game.id });
      } catch (e) {
        opts = null;
      }
      opts = opts && Array.isArray(opts.components) ? opts : { components: [], languages: [] };
      state.components[key] = opts;
    }
    if (!opts.components.length) {
      runAction('install', game);
      return;
    }
    openComponentsModal(game, opts);
  }

  /* Модальное окно: компоненты (обязательные + опции) и языки (чекбоксы в пиксельном стиле). */
  function openComponentsModal(game, opts) {
    const key = game.store + ':' + game.id;
    state.compGame = game;
    state.compComps = opts.components || [];
    state.compLangs = opts.languages || [];
    const saved = state.compChoice[key];
    state.compSelected = {};
    for (const c of state.compComps) {
      if (c.required) state.compSelected[c.id] = true;
      else if (saved && saved.indexOf(c.id) !== -1) state.compSelected[c.id] = true;
    }
    const savedLangs = state.compLangChoice[key];
    state.compLangSel = {};
    for (const l of state.compLangs) {
      // по умолчанию все языки включены (как в SDL); выбор запоминается на сессию
      state.compLangSel[l.id] = savedLangs ? savedLangs.indexOf(l.id) !== -1 : true;
    }
    $('compTitle').textContent = 'УСТАНОВКА: ' + game.title.toUpperCase();
    $('compSub').textContent = 'Обязательные компоненты включены всегда. Отметьте, что ещё скачать, и выберите языки. Выбор запомнится до следующего запуска лаунчера.';
    renderComponentsModal();
    $('compModal').hidden = false;
  }

  function compRow(box, name, desc, tag, attrs, extraClass) {
    return '<div class="comp-row' + (extraClass || '') + '"' + (attrs || '') + '>' +
      '<span class="comp-box">' + box + '</span>' +
      '<div class="comp-main"><div class="comp-name">' + esc(name) + '</div>' +
      (desc ? '<div class="comp-desc">' + esc(desc) + '</div>' : '') + '</div>' +
      '<span class="comp-tag">' + esc(tag) + '</span>' +
      '</div>';
  }

  function renderComponentsModal() {
    const comps = state.compComps;
    const langs = state.compLangs;
    let html = comps.map((c) => {
      const on = !!state.compSelected[c.id];
      const box = c.required ? '[■]' : (on ? '[X]' : '[ ]');
      return compRow(box, c.name, c.description, c.required ? 'ОБЯЗАТЕЛЬНО' : c.id,
        c.required ? '' : ' data-comp="' + esc(c.id) + '"', c.required ? ' comp-req' : '');
    }).join('');
    if (langs.length) {
      const chosen = langs.filter((l) => state.compLangSel[l.id]).length;
      html += '<div class="comp-section">ЯЗЫКИ (ВЫБРАНО: ' + chosen + ' ИЗ ' + langs.length + '; АНГЛИЙСКИЙ ВХОДИТ ВСЕГДА)</div>';
      html += compRow('[X]', 'English', 'Базовый язык игры', 'всегда',
        '', ' comp-req comp-na');
      html += langs.map((l) => {
        const on = !!state.compLangSel[l.id];
        return compRow(on ? '[X]' : '[ ]', l.name, '', l.tag, ' data-lang="' + esc(l.id) + '"', '');
      }).join('');
    }
    $('compList').innerHTML = html;
    const extra = comps.filter((c) => !c.required && state.compSelected[c.id]).length;
    $('compConfirm').textContent = 'УСТАНОВИТЬ' + (extra > 0 ? ' (+' + extra + ')' : '');
  }

  function closeComponentsModal() {
    $('compModal').hidden = true;
    state.compGame = null;
  }

  /* Опрос прогресса установок: install_states -> карточка + тосты по завершении. */
  async function pollInstallStates() {
    let list = [];
    try {
      list = (await invoke('install_states')) || [];
    } catch (e) {
      return;
    }
    const map = {};
    for (const it of list) map[it.store + ':' + it.id] = it;
    const prev = state.installs || {};
    state.installs = map;
    let changed = false;
    const doneNow = [];
    const errorNow = [];
    const cancelNow = [];
    for (const k in map) {
      const a = map[k];
      const b = prev[k];
      if (!b || b.state !== a.state || b.message !== a.message || Math.round(b.percent || 0) !== Math.round(a.percent || 0) || !!b.paused !== !!a.paused) changed = true;
      if (a.state === 'done' && (!b || b.state !== 'done')) doneNow.push(a);
      if (a.state === 'error' && (!b || b.state !== 'error')) errorNow.push(a);
      if (a.state === 'cancelled' && (!b || b.state !== 'cancelled')) cancelNow.push(a);
    }
    if (changed && state.view === 'library') renderGamePage();
    for (const d of doneNow) {
      const w = d.kind === 'uninstall' ? 'УДАЛЕНО: ' : (d.kind === 'verify' ? 'ПРОВЕРКА ЗАВЕРШЕНА: ' : 'УСТАНОВЛЕНО: ');
      showToast(w + d.title, 4000);
      setStatus(w + d.title);
      refresh();
    }
    for (const e of errorNow) {
      const w = e.kind === 'uninstall' ? 'ОШИБКА УДАЛЕНИЯ: ' : (e.kind === 'verify' ? 'ОШИБКА ПРОВЕРКИ: ' : 'ОШИБКА УСТАНОВКИ: ');
      showToast(w + e.title + ': ' + e.message, 9000);
      setStatus(w + e.message);
    }
    for (const c of cancelNow) {
      showToast('ОТМЕНЕНО: ' + c.title, 4000);
      setStatus('ОТМЕНЕНО: ' + c.title);
    }
    const active = Object.values(map).some((s) => ['starting', 'downloading', 'installing', 'verifying'].includes(s.state));
    if (active) {
      if (!state.installTimer) {
        state.installTimer = setTimeout(() => {
          state.installTimer = null;
          pollInstallStates();
        }, 1200);
      }
    }
  }

  function startInstallWatch() {
    if (state.installTimer) return;
    pollInstallStates();
  }

  async function refresh() {
    $('refreshBtn').disabled = true;
    setStatus('СБОР БИБЛИОТЕКИ...');
    try {
      const report = await invoke('library');
      state.report = report || { games: [], statuses: [], errors: [] };
      if (state.selectedKey && !selectedGame()) state.selectedKey = null;
      renderAll();
      const errors = state.report.errors || [];
      $('errorsText').textContent = errors.length ? 'ОШИБКИ: ' + errors.join(' | ') : '';
      setStatus('ИГР: ' + state.report.games.length + (hasTauri ? '' : ' (ДЕМО-РЕЖИМ)'));
      $('syncInfo').textContent = 'ОБНОВЛЕНО ' + timeNow();
      state.lastSync = Date.now();
      try { localStorage.setItem('812gl-lastsync', String(state.lastSync)); } catch (e) { /* нет хранилища */ }
      renderSyncNotes();
    } catch (e) {
      setStatus('ОШИБКА: ' + String(e));
    } finally {
      $('refreshBtn').disabled = false;
    }
  }

  /* ------------------------------------------------------------------ настройки */

  /* Цвет лаунчера: акцент меняет текст, кнопки, линии и сетку (фон всегда тёмный). */
  function normalizeHex(v) {
    let s = String(v || '').trim();
    if (!s) return null;
    if (!s.startsWith('#')) s = '#' + s;
    if (/^#[0-9a-fA-F]{3}$/.test(s)) s = '#' + s[1] + s[1] + s[2] + s[2] + s[3] + s[3];
    return /^#[0-9a-fA-F]{6}$/.test(s) ? s.toUpperCase() : null;
  }

  function applyTheme(accent) {
    const hex = normalizeHex(accent) || '#2BAD72';
    const r = parseInt(hex.slice(1, 3), 16);
    const g = parseInt(hex.slice(3, 5), 16);
    const b = parseInt(hex.slice(5, 7), 16);
    const st = document.documentElement.style;
    st.setProperty('--fg', hex);
    st.setProperty('--fg-rgb', r + ', ' + g + ', ' + b);
    st.setProperty('--fg-dim', 'rgba(' + r + ', ' + g + ', ' + b + ', 0.58)');
    st.setProperty('--fg-line', 'rgba(' + r + ', ' + g + ', ' + b + ', 0.32)');
    st.setProperty('--fg-ghost', 'rgba(' + r + ', ' + g + ', ' + b + ', 0.08)');
    st.setProperty('--fg-soft', 'rgba(' + r + ', ' + g + ', ' + b + ', 0.10)');
    document.querySelectorAll('#ui_swatches .swatch').forEach((el) => {
      el.classList.toggle('active', normalizeHex(el.dataset.color) === hex);
    });
  }

  function fillSettings() {
    const c = state.config || {};
    const steam = c.steam || {};
    const epic = c.epic || {};
    const bnet = c.battlenet || {};
    $('steam_enabled').checked = steam.enabled !== false;
    $('steam_local_roots').value = (steam.local_roots || []).join('\n');
    $('steam_silent').checked = steam.launch_silent !== false;
    $('epic_enabled').checked = epic.enabled !== false;
    $('battlenet_enabled').checked = bnet.enabled !== false;
    $('battlenet_use_proton').checked = !!bnet.use_proton;
    $('battlenet_autoclose').checked = !!bnet.auto_close_after_game;
    $('battlenet_product_db').value = bnet.product_db || '';
    $('proton_enabled').checked = !c.proton || c.proton.enabled !== false;
    fillProtonSelect(c.proton ? c.proton.tool || '' : '');
    const dl = c.downloads || {};
    $('downloads_speed').value = dl.speed_limit_mbps ? String(dl.speed_limit_mbps) : '';
    $('downloads_dir').value = dl.install_dir || '';
    const accent = (c.ui && c.ui.accent) || '#2BAD72';
    $('ui_accent').value = accent;
    applyTheme(accent);
    renderAuthStates();
    if ($('sortSel')) { $('sortSel').value = state.sortMode || 'default'; syncSelect($('sortSel')); }
    renderSyncNotes();
    fillOverlaySettings();
  }

  /* Заметки «когда последний раз обновляли библиотеку» в секциях магазинов + свободное место. */
  function renderSyncNotes() {
    const txt = state.lastSync ? 'БИБЛИОТЕКА ОБНОВЛЕНА: ' + fmtDateTime(state.lastSync) : '';
    for (const id of ['steamSyncNote', 'epicSyncNote', 'bnetSyncNote']) {
      const el = $(id);
      if (el) el.textContent = txt;
    }
  }

  async function loadDiskFree() {
    const el = $('diskFree');
    if (!el) return;
    const dir = (state.config && state.config.downloads && state.config.downloads.install_dir) || '';
    try {
      const free = await invoke('disk_free', { path: dir || null });
      el.textContent = 'СВОБОДНО НА ДИСКЕ' + (dir ? ' (' + dir + ')' : '') + ': ' + (free > 0 ? fmtSize(free) : 'НЕТ ДАННЫХ');
    } catch (e) {
      el.textContent = '';
    }
  }

  /* Состояние входа Steam / Epic и видимость кнопок «ВЫЙТИ» и поля кода Epic. */
  function renderAuthStates() {
    const c = state.config || {};
    const steam = c.steam || {};
    const epic = c.epic || {};

    const steamIn = !!(steam.steam_id && String(steam.steam_id).trim());
    const s = $('steamAuthState');
    s.textContent = steamIn ? 'ВХОД ВЫПОЛНЕН: ' + (steam.steam_name || steam.steam_id) : 'ВХОД НЕ ВЫПОЛНЕН';
    s.classList.toggle('on', steamIn);
    s.classList.toggle('off', !steamIn);
    $('steamLogoutBtn').hidden = !steamIn;
    $('steamLoginBtn').disabled = steamIn;

    const epicIn = !!(epic.refresh_token || epic.access_token);
    const e = $('epicAuthState');
    e.textContent = epicIn ? 'ВХОД ВЫПОЛНЕН: ' + (epic.display_name || epic.account_id || 'АККАУНТ EPIC') : 'ВХОД НЕ ВЫПОЛНЕН';
    e.classList.toggle('on', epicIn);
    e.classList.toggle('off', !epicIn);
    $('epicLogoutBtn').hidden = !epicIn;
    $('epicLoginBtn').disabled = epicIn;
    if (epicIn) $('epicCodeBox').hidden = true;

    const bnetAcc = (c.battlenet && c.battlenet.account) || '';
    const bnetIn = !!String(bnetAcc).trim();
    const b = $('bnetAuthState');
    b.textContent = bnetIn ? 'ВХОД ВЫПОЛНЕН: ' + bnetAcc : 'ВХОД НЕ ВЫПОЛНЕН';
    b.classList.toggle('on', bnetIn);
    b.classList.toggle('off', !bnetIn);
    $('bnetLogoutBtn').hidden = !bnetIn;
    $('bnetLoginBtn').disabled = bnetIn;
  }

  async function reloadConfig() {
    try {
      state.config = await invoke('get_config');
    } catch (e) {
      showToast('НЕ УДАЛОСЬ ПЕРЕЧИТАТЬ НАСТРОЙКИ: ' + String(e), 6000);
    }
    fillSettings();
  }

  /* Выпадающий список Proton: сборки приходят из ядра (поиск в папках Steam). */
  function fillProtonSelect(selected) {
    const sel = $('proton_tool');
    const tools = state.protonTools || [];
    const opts = ['<option value="">НЕ ВЫБИРАТЬ (ПО УМОЛЧАНИЮ)</option>'];
    let found = false;
    for (const t of tools) {
      const isSel = t.script === selected;
      if (isSel) found = true;
      const label = t.name + (t.source === 'custom' ? ' [CUSTOM]' : ' [STEAM]') + (t.wine ? '' : ' [НЕТ WINE]');
      opts.push('<option value="' + esc(t.script) + '"' + (isSel ? ' selected' : '') + '>' + esc(label) + '</option>');
    }
    if (selected && !found) {
      const tail = selected.split('/').filter(Boolean).pop() || selected;
      opts.push('<option value="' + esc(selected) + '" selected>' + esc(tail + ' [НЕ НАЙДЕН]') + '</option>');
    }
    sel.innerHTML = opts.join('');
    sel.value = selected || '';
    syncSelect(sel);
  }

  /* Состояние лаунчера Battle.net в нашем префиксе (установлен / папка). */
  async function loadBnetLauncherStatus() {
    let info = null;
    try {
      info = await invoke('battlenet_launcher_status');
    } catch (e) {
      info = null;
    }
    state.bnetLauncher = info;
    const el = $('bnetLauncherState');
    if (!el) return;
    const has = !!(info && info.installed);
    el.textContent = has
      ? 'BATTLE.NET УСТАНОВЛЕН: ' + ((info && info.bnet_dir) || '')
      : 'ЛАУНЧЕР НЕ УСТАНОВЛЕН (ПАПКА: ' + ((info && info.bnet_dir) || '...') + ')';
    el.classList.toggle('on', has);
    el.classList.toggle('off', !has);
    if ($('bnetOpenBtn')) $('bnetOpenBtn').style.display = has ? '' : 'none';
    if ($('bnetStopBtn')) $('bnetStopBtn').style.display = has ? '' : 'none';
    const hint = $('bnetLauncherHint');
    if (hint && info) {
      hint.textContent = 'Скачивается в ' + info.bnet_dir + ' (та же папка, что для Epic: настройка «ПАПКА ДЛЯ СКАЧИВАНИЯ ИГР», по умолчанию ~/Games/Battle.net) и ставится в отдельный Wine-префикс. Запускается через Proton' + (info.proton ? ': ' + info.proton + ' (в Proton Experimental окно входа Battle.net пустое, поэтому берётся стабильный)' : '') + '. Proton нужен только на Linux: на Windows Battle.net работает нативно. Нужен только для установки и обновления игр: играть можно кнопкой «ИГРАТЬ БЕЗ BATTLE.NET».';
    }
    // Установка завершилась: останавливаем опрос, возвращаем кнопку.
    if (has && state.bnetPolling) {
      clearInterval(state.bnetPolling);
      state.bnetPolling = null;
      const btn = $('bnetInstallBtn');
      if (btn) { btn.disabled = false; btn.textContent = 'СКАЧАТЬ И УСТАНОВИТЬ BATTLE.NET'; }
      showToast('BATTLE.NET УСТАНОВЛЕН. МОЖНО УСТАНАВЛИВАТЬ ИГРЫ', 5000);
    }
  }

  async function loadProtonTools() {
    try {
      const tools = await invoke('proton_tools');
      state.protonTools = Array.isArray(tools) ? tools : [];
    } catch (e) {
      state.protonTools = [];
    }
    fillProtonSelect(selectedProtonValue());
  }

  function selectedProtonValue() {
    const c = state.config || {};
    if (c.proton && typeof c.proton.tool === 'string' && c.proton.tool) return c.proton.tool;
    return $('proton_tool') ? $('proton_tool').value || '' : '';
  }

  /* ------------------------------------------------------------------ настройки оверлея */
  const OV_LABELS = { fps: 'FPS', cpu: 'ЦП', cpu_temp: 'ТЕМП ЦП', ram: 'ОЗУ', gpu: 'ГП', gpu_temp: 'ТЕМП ГП', vram: 'VRAM' };
  const OV_KEYS = ['fps', 'cpu', 'cpu_temp', 'ram', 'gpu', 'gpu_temp', 'vram'];

  function normalizeOverlayDraft(src) {
    const d = Object.assign({
      enabled: true, visible: true, fps: true, cpu: true, cpu_temp: true, ram: true, gpu: true, gpu_temp: true, vram: true,
      position: 'top-left', orientation: 'horizontal', order: OV_KEYS.slice(),
    }, src || {});
    if (!['top-left', 'top-right', 'bottom-left', 'bottom-right'].includes(d.position)) d.position = 'top-left';
    if (!['horizontal', 'vertical'].includes(d.orientation)) d.orientation = 'horizontal';
    const out = [];
    for (const k of (Array.isArray(d.order) ? d.order : [])) {
      if (OV_KEYS.includes(k) && !out.includes(k)) out.push(k);
    }
    for (const k of OV_KEYS) if (!out.includes(k)) out.push(k);
    d.order = out;
    return d;
  }

  function fillOverlaySettings() {
    if (!$('ovMetrics')) return;
    const c = state.config || {};
    const d = normalizeOverlayDraft(c.overlay || {});
    state.overlayDraft = d;
    $('ov_enabled').checked = d.enabled !== false;
    $('ov_visible').checked = d.visible !== false;
    renderOverlayControls();
    refreshOvPreview();
  }

  function renderOverlayControls() {
    const d = state.overlayDraft;
    if (!d) return;
    document.querySelectorAll('#ovPosGrid [data-ov-pos]').forEach((b) =>
      b.classList.toggle('active', b.dataset.ovPos === d.position));
    document.querySelectorAll('#ovOrientation [data-ov-orient]').forEach((b) =>
      b.classList.toggle('active', b.dataset.ovOrient === d.orientation));
    renderOverlayMetricsList();
    renderOvPreviewChips();
  }

  function renderOverlayMetricsList() {
    const d = state.overlayDraft;
    const box = $('ovMetrics');
    if (!d || !box) return;
    box.innerHTML = d.order.map((k, i) => {
      const checked = d[k] !== false ? ' checked' : '';
      return '<div class="ov-metric-row" data-ov-key="' + k + '">' +
        '<label><input type="checkbox" data-ov-check="' + k + '"' + checked + '><span class="ov-metric-key">' + OV_LABELS[k] + '</span>' +
        '<span>' + ({ fps: 'КАДРЫ В СЕКУНДУ (FPS)', cpu: 'ЗАГРУЗКА ПРОЦЕССОРА', cpu_temp: 'ТЕМПЕРАТУРА ПРОЦЕССОРА', ram: 'ОПЕРАТИВНАЯ ПАМЯТЬ', gpu: 'ЗАГРУЗКА ВИДЕОКАРТЫ', gpu_temp: 'ТЕМПЕРАТУРА ВИДЕОКАРТЫ', vram: 'ВИДЕОПАМЯТЬ' })[k] + '</span></label>' +
        '<button type="button" class="btn btn-small ov-arrow" data-ov-move="up" data-ov-key="' + k + '"' + (i === 0 ? ' disabled' : '') + ' title="Выше">↑</button>' +
        '<button type="button" class="btn btn-small ov-arrow" data-ov-move="down" data-ov-key="' + k + '"' + (i === d.order.length - 1 ? ' disabled' : '') + ' title="Ниже">↓</button>' +
        '</div>';
    }).join('');
  }

  function ovFormatValue(key, m) {
    const num = (v, digits) => (typeof v === 'number' && isFinite(v)) ? (digits ? v.toFixed(digits) : String(Math.round(v))) : '—';
    const gb = (mb) => (typeof mb === 'number' && isFinite(mb)) ? (mb / 1024).toFixed(1) : '—';
    switch (key) {
      case 'fps': return num(m.fps, 0);
      case 'cpu': return (typeof m.cpu_percent === 'number') ? num(m.cpu_percent, 0) + '%' : '—';
      case 'cpu_temp': return (typeof m.cpu_temp_c === 'number') ? num(m.cpu_temp_c, 0) + '°C' : '—';
      case 'ram': return (typeof m.ram_used_mb === 'number' && typeof m.ram_total_mb === 'number') ? gb(m.ram_used_mb) + ' / ' + gb(m.ram_total_mb) + ' ГБ' : '—';
      case 'gpu': return (typeof m.gpu_percent === 'number') ? num(m.gpu_percent, 0) + '%' : '—';
      case 'gpu_temp': return (typeof m.gpu_temp_c === 'number') ? num(m.gpu_temp_c, 0) + '°C' : '—';
      case 'vram': return (typeof m.vram_used_mb === 'number' && typeof m.vram_total_mb === 'number') ? gb(m.vram_used_mb) + ' / ' + gb(m.vram_total_mb) + ' ГБ' : '—';
      default: return '—';
    }
  }

  function renderOvPreviewChips(lastMetrics) {
    const d = state.overlayDraft;
    const root = $('ovPreview');
    const box = $('ovPreviewChips');
    if (!d || !root || !box) return;
    root.className = 'ovp-root pos-' + d.position + ' ' + d.orientation;
    const order = d.order.filter((k) => d[k] !== false);
    const m = lastMetrics || state.ovPreviewMetrics || {};
    box.innerHTML = order.map((k) =>
      '<div class="ovp-chip"><span class="ovp-k">' + OV_LABELS[k] + '</span><span class="ovp-v">' + esc(ovFormatValue(k, m)) + '</span></div>').join('');
  }

  async function refreshOvPreview() {
    if (!$('ovPreview') || !state.overlayDraft) return;
    try {
      state.ovPreviewMetrics = await invoke('overlay_metrics');
    } catch (e) { /* демо/ошибка: оставляем прошлые значения */ }
    renderOvPreviewChips(state.ovPreviewMetrics);
  }

  function collectSettings() {
    return {
      steam: {
        enabled: $('steam_enabled').checked,
        local_roots: $('steam_local_roots').value.split('\n').map((s) => s.trim()).filter(Boolean),
        launch_silent: $('steam_silent').checked,
      },
      epic: {
        enabled: $('epic_enabled').checked,
      },
      battlenet: {
        enabled: $('battlenet_enabled').checked,
        use_proton: $('battlenet_use_proton').checked,
        product_db: $('battlenet_product_db').value.trim(),
        auto_close_after_game: $('battlenet_autoclose').checked,
        account: (state.config.battlenet && state.config.battlenet.account) || '',
      },
      downloads: {
        speed_limit_mbps: Math.max(0, parseFloat($('downloads_speed').value) || 0),
        install_dir: $('downloads_dir').value.trim(),
      },
      ui: {
        accent: normalizeHex($('ui_accent').value) || '#2BAD72',
      },
      proton: {
        enabled: $('proton_enabled').checked,
        tool: $('proton_tool').value,
      },
      overlay: (() => {
        const d = normalizeOverlayDraft(state.overlayDraft || {});
        return {
          enabled: $('ov_enabled').checked,
          visible: $('ov_visible').checked,
          fps: d.fps !== false,
          cpu: d.cpu !== false,
          cpu_temp: d.cpu_temp !== false,
          ram: d.ram !== false,
          gpu: d.gpu !== false,
          gpu_temp: d.gpu_temp !== false,
          vram: d.vram !== false,
          position: d.position,
          orientation: d.orientation,
          order: d.order.slice(),
        };
      })(),
    };
  }

  async function saveSettings(ev) {
    if (ev) ev.preventDefault();
    const config = collectSettings();
    try {
      await invoke('save_config', { config });
      state.config = config;
      applyTheme(config.ui && config.ui.accent);
      showToast('НАСТРОЙКИ СОХРАНЕНЫ', 2500);
      switchView('library');
      await refresh();
    } catch (e) {
      showToast('НЕ УДАЛОСЬ СОХРАНИТЬ: ' + String(e), 6000);
    }
  }

  /* ------------------------------------------------------------------ навигация */
  function applySettingsTab() {
    const tab = state.settingsTab || 'stores';
    document.querySelectorAll('#settingsTabs [data-set-tab]').forEach((b) =>
      b.classList.toggle('active', b.dataset.setTab === tab));
    document.querySelectorAll('#view-settings .set-section').forEach((sec) => {
      sec.style.display = (sec.dataset.cat === tab) ? '' : 'none';
    });
  }

  function switchView(view) {
    state.view = view;
    document.querySelectorAll('.topbar [data-view]').forEach((t) => t.classList.toggle('active', t.dataset.view === view));
    document.querySelectorAll('.view').forEach((v) => v.classList.toggle('active', v.id === 'view-' + view));
    if (view === 'settings') {
      fillSettings();
      applySettingsTab();
      loadProtonTools();
      loadBnetLauncherStatus();
      loadDiskFree();
    }
    if (view === 'profile') loadProfiles();
  }

  /* ------------------------------------------------------------------ события */
  /* ------------------------------------------------------------------ окна «О системе» и «О лаунчере» */
  const ABOUT_TABS = [
    {
      id: 'why', q: 'Зачем нужен лаунчер?',
      html: `<h3>ОДНО ОКНО ВМЕСТО ТРЁХ КЛИЕНТОВ</h3>
        <p>812GLauncher собирает в одном месте игры из <b>Steam</b>, <b>Epic Games</b> и <b>Battle.net</b>. Вместо того чтобы держать три тяжёлых клиента и переключаться между ними, вы видите общую библиотеку, состояние установки и единые настройки.</p>
        <p>Лаунчер не является магазином и не продаёт игры: он показывает то, что уже куплено в ваших аккаунтах, помогает устанавливать и запускать игры и помнит, сколько времени вы в них провели.</p>
        <p>Главное отличие от Steam: интерфейс в фирменном пиксельном стиле 812WEB, тёмная тема по умолчанию, настраиваемый акцентный цвет и внутриигровой оверлей.</p>`,
    },
    {
      id: 'platform', q: 'Одна версия для Arch Linux и Windows 11?',
      html: `<h3>ОДИН ИНТЕРФЕЙС И ОДНИ НАСТРОЙКИ</h3>
        <p>Да, это одна и та же версия лаунчера для Arch Linux и Windows 11: одинаковый интерфейс, одинаковые разделы настроек и одинаковые кнопки. Настройки для Linux (Proton, оверлей, MangoHud) не прячутся от пользователей Windows: включайте только то, что нужно вашей системе.</p>
        <p><b>На Windows</b> Steam-игры, Epic-игры (через legendary) и Battle.net запускаются нативно, без Proton. Раздел Proton можно не настраивать.</p>
        <p><b>На Arch Linux</b> для Epic и Battle.net нужен Proton из установленного Steam. Для Battle.net есть отдельный переключатель «ИСПОЛЬЗОВАТЬ PROTON-СОВМЕСТИМОСТЬ ДЛЯ BATTLE.NET» в разделе BATTLE.NET.</p>
        <p>В комплект уже входят legendary и библиотеки MangoHud, а AppImage несёт в себе библиотеки интерфейса. Steam, драйверы видеокарты и Proton остаются общесистемными.</p>`,
    },
    {
      id: 'plugins', q: 'Что значит «всё есть плагин»?',
      html: `<h3>ОДНО ЯДРО И НЕЗАВИСИМЫЕ МОДУЛИ</h3>
        <p>Лаунчер построен по принципу «всё есть плагин». Есть небольшое ядро (<b>launcher-core</b>), а магазины, Proton (только для Linux), оверлей, профили и установка подключаются как отдельные модули.</p>
        <ul>
          <li>Правка или ошибка в одном плагине не ломает остальные: если Steam недоступен, библиотека Epic и Battle.net всё равно загрузится.</li>
          <li>Магазины можно включать и выключать в разделе «Магазины и авторизация».</li>
          <li>Новые возможности добавляются отдельными плагинами, а не переписыванием ядра.</li>
        </ul>`,
    },
    {
      id: 'stores', q: 'Откуда берутся игры и как устроен вход?',
      html: `<h3>БИБЛИОТЕКА ИЗ ВАШИХ АККАУНТОВ</h3>
        <p><b>Steam.</b> Вход через OpenID, затем окно входа в магазин: по его сессии подтягивается список купленных игр. Установленные игры дополнительно находятся в локальных папках Steam.</p>
        <p><b>Epic Games.</b> Вход по OAuth-коду в окне Epic, список игр приходит из каталога Epic. Для загрузки используется движок <b>legendary</b>, который лаунчер при необходимости скачивает сам.</p>
        <p><b>Battle.net.</b> Вход в окно аккаунта battle.net, купленные игры берутся из данных аккаунта, установленные берутся из локального файла product.db. При желании Battle.net можно установить в отдельный Wine-префикс прямо из настроек.</p>
        <p class="about-muted">Proton-совместимость Battle.net включается переключателем в настройках BATTLE.NET. Она нужна только на Linux: на Windows Battle.net работает нативно.</p>
        <p class="about-muted">Пароли магазинов лаунчер не запрашивает и не хранит: вход происходит в официальных окнах магазинов.</p>`,
    },
    {
      id: 'launch', q: 'Как запускаются игры?',
      html: `<h3>ЕДИНЫЙ ЗАПУСК ДЛЯ ТРЁХ МАГАЗИНОВ</h3>
        <p><b>Steam-игры</b> запускаются через сам Steam. Если клиент ещё не открыт, лаунчер поднимает его скрыто (<b>steam -silent</b>), чтобы не появлялось лишнее окно.</p>
        <p><b>Epic-игры</b> запускаются через legendary с выбранным Proton (Wine). Для игр с выбором компонентов (например, Fortnite) перед установкой можно отметить нужные части и языки.</p>
        <p><b>Battle.net-игры</b> можно запускать двумя способами: через клиент Battle.net или напрямую, без него, экономя несколько гигабайт оперативной памяти. Оба способа работают через выбранный Proton.</p>
        <p class="about-muted">Proton нужен только пользователям Linux. На Windows игры из Epic и Battle.net запускаются нативно, выбор Proton не требуется.</p>
        <p>Во время установки видны вес, скачанный объём, скорость и оставшееся время. Для Epic доступны пауза, продолжение, отмена, проверка файлов и удаление.</p>`,
    },
    {
      id: 'proton', q: 'Что такое Proton и зачем его выбирать?',
      html: `<h3>WINE СЛОЯМИ VALVE</h3>
        <p>Proton это набор компонентов Valve на основе Wine, который позволяет запускать Windows-игры в Linux. Он входит в Steam, но может использоваться и отдельно.</p>
        <p>В настройках «Совместимость и загрузки» лаунчер находит установленные сборки Proton и предлагает выбрать нужную. Выбор влияет на запуск Epic-игр и игр Battle.net. Для Battle.net есть отдельный переключатель «ИСПОЛЬЗОВАТЬ PROTON-СОВМЕСТИМОСТЬ ДЛЯ BATTLE.NET» в разделе BATTLE.NET.</p>
        <p>Если игра не запускается или работает нестабильно, попробуйте другую сборку Proton: у разных версий разная совместимость с играми и античитами.</p>
        <p><b>Proton нужен только пользователям Linux.</b> На Windows игры запускаются нативно, без Wine и Proton, поэтому этот раздел настроек на Windows не требуется.</p>`,
    },
    {
      id: 'overlay', q: 'Как устроен внутриигровой оверлей?',
      html: `<h3>СТАТИСТИКА ПОВЕРХ ИГРЫ</h3>
        <p>Оверлей показывает FPS, среднюю загрузку процессора, общую температуру процессора, занятую оперативную память, загрузку видеокарты, температуру видеокарты и использование видеопамяти. Это отдельное прозрачное окно поверх игры, клики проходят сквозь него.</p>
        <p>Включить и выключить оверлей можно в любой момент клавишами <span class="about-kbd">SHIFT + NUM 8</span>. В разделе «Внутриигровой оверлей» настраиваются каждый счётчик отдельно, угол экрана, вертикальное или горизонтальное расположение и порядок счётчиков. Температура процессора — среднее по датчикам всех ядер (Core в sysfs hwmon, для AMD Tctl/Tdie), температура видеокарты — из nvidia-smi или sysfs AMD.</p>
        <p>На Linux FPS берётся из лога MangoHud (его библиотеки уже встроены в лаунчер, собственный HUD скрыт), на Windows — через встроенный PresentMon, который запускается при старте игры из лаунчера. FPS показывается для активного игрового окна.</p>
        <p class="about-muted">На KDE Wayland окно оверлея автоматически поднимается в верхний слой, чтобы быть видимым поверх полноэкранных игр.</p>`,
    },
    {
      id: 'data', q: 'Где хранятся данные и пароли?',
      html: `<h3>ВСЁ ЛОКАЛЬНО</h3>
        <p>Настройки хранятся в файле <b>~/.config/812glauncher/config.toml</b>. Там же лежат состояние установок, статистика игрового времени и логи MangoHud.</p>
        <p>Сессии магазинов сохраняются в локальных профилях webview и файлах авторизации Epic. Пароли от магазинов не запрашиваются: вы вводите их в официальном окне магазина.</p>
        <p>Лаунчер не отправляет ваши данные третьим лицам. Сеть используется только для работы с самими магазинами: библиотека, обновление данных аккаунта, загрузка игр.</p>`,
    },
    {
      id: 'limits', q: 'Что лаунчер пока не умеет?',
      html: `<h3>ЧЕСТНЫЕ ОГРАНИЧЕНИЯ</h3>
        <ul>
          <li>Игры Battle.net устанавливаются через клиент Battle.net: своего загрузчика Blizzard у лаунчера пока нет.</li>
          <li>FPS в оверлее считается для игр, запущенных из лаунчера: на Linux через MangoHud, на Windows через PresentMon. У игр, запущенных вручную, будет «нет данных».</li>
          <li>Вход в профили через Telegram пока не реализован, профили локальные.</li>
          <li>Выбор языков при установке доступен только для Epic-игр с такой поддержкой (например, Fortnite).</li>
          <li>Windows-версия собирается из того же кода, что и Linux-версия; на Windows Proton и KDE-оверлей не используются, игры запускаются нативно.</li>
        </ul>`,
    },
    {
      id: 'author', q: 'Кто сделал лаунчер?',
      html: `<h3>812WEB</h3>
        <p><b>812GLauncher</b> это проект компании 812WEB. Лаунчер написан на Rust и Tauri, интерфейс сделан на чистых HTML, CSS и JavaScript без сборщика.</p>
        <p>Дизайн вдохновлён пиксельной эстетикой и тёмной темой: нулевые скругления, рамки 2 пикселя, моноширинный шрифт и акцентный зелёный цвет. Основной цвет интерфейса можно изменить в разделе «Внешний вид».</p>
        <p class="about-muted">Спасибо, что пользуетесь 812GLauncher.</p>`,
    },
  ];
  state.aboutTab = 'why';

  function fmtMbGb(mb) {
    if (!mb) return '0.0';
    return (Number(mb) / 1024).toFixed(1);
  }

  function sysRow(key, value) {
    return '<div class="sys-row"><div class="sys-key">' + esc(key) + '</div><div class="sys-val">' + esc(value == null || value === '' ? 'Нет данных' : String(value)) + '</div></div>';
  }

  function renderSystemInfo(info) {
    state.systemInfo = info || {};
    const rows = [
      ['ОПЕРАЦИОННАЯ СИСТЕМА', info.os_name],
      ['ЯДРО LINUX', info.kernel],
      ['ГРАФИЧЕСКАЯ СРЕДА', info.desktop],
      ['КОМПЬЮТЕР', info.hostname],
      ['ПРОЦЕССОР', info.cpu_model],
      ['ПОТОКИ ПРОЦЕССОРА', info.cpu_threads ? String(info.cpu_threads) : ''],
      ['ОПЕРАТИВНАЯ ПАМЯТЬ', info.ram_total_mb ? fmtMbGb(info.ram_used_mb) + ' ГБ занято / ' + fmtMbGb(info.ram_total_mb) + ' ГБ всего' : ''],
      ['ВИДЕОКАРТА', info.gpu_name],
      ['ВИДЕОПАМЯТЬ', info.gpu_vram_mb ? fmtMbGb(info.gpu_vram_mb) + ' ГБ' : 'Нет данных'],
    ];
    let html = '<div class="sys-note">Данные собраны локально на этом компьютере.</div>';
    for (const [k, v] of rows) html += sysRow(k, v);
    $('sysInfoBody').innerHTML = html;
  }

  async function loadSystemInfo() {
    $('sysInfoBody').innerHTML = '<div class="sys-loading">СБОР ДАННЫХ...</div>';
    try {
      const info = await invoke('system_info');
      renderSystemInfo(info || {});
    } catch (e) {
      state.systemInfo = null;
      $('sysInfoBody').innerHTML = '<div class="sys-error">Не удалось получить данные о системе: ' + esc(String(e)) + '</div>';
    }
  }

  function systemInfoText(info) {
    const gb = (mb) => (Number(mb) / 1024).toFixed(1) + ' ГБ';
    return [
      '812GLauncher: система',
      'Операционная система: ' + (info.os_name || 'нет данных'),
      'Ядро Linux: ' + (info.kernel || 'нет данных'),
      'Графическая среда: ' + (info.desktop || 'нет данных'),
      'Компьютер: ' + (info.hostname || 'нет данных'),
      'Процессор: ' + (info.cpu_model || 'нет данных'),
      'Потоки процессора: ' + (info.cpu_threads || 'нет данных'),
      'Оперативная память: ' + (info.ram_total_mb ? gb(info.ram_used_mb) + ' занято / ' + gb(info.ram_total_mb) + ' всего' : 'нет данных'),
      'Видеокарта: ' + (info.gpu_name || 'нет данных'),
      'Видеопамять: ' + (info.gpu_vram_mb ? gb(info.gpu_vram_mb) : 'нет данных'),
    ].join('\n');
  }

  async function copyTextToClipboard(text) {
    if (hasTauri && window.__TAURI__.core && window.__TAURI__.core.invoke) {
      try {
        await window.__TAURI__.core.invoke('copy_to_clipboard', { text });
        return true;
      } catch (e) { /* пробуем navigator.clipboard */ }
    }
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(text);
        return true;
      }
    } catch (e) { /* пробуем через textarea */ }
    try {
      const ta = document.createElement('textarea');
      ta.value = text;
      ta.style.position = 'fixed';
      ta.style.opacity = '0';
      document.body.appendChild(ta);
      ta.focus();
      ta.select();
      const ok = document.execCommand('copy');
      document.body.removeChild(ta);
      return ok;
    } catch (e) {
      return false;
    }
  }

  async function copySystemInfo() {
    if (!state.systemInfo) return;
    const btn = $('sysCopyBtn');
    const text = systemInfoText(state.systemInfo);
    const ok = await copyTextToClipboard(text);
    btn.textContent = ok ? 'СКОПИРОВАНО' : 'НЕ УДАЛОСЬ';
    showToast(ok ? 'СИСТЕМА СКОПИРОВАНА В БУФЕР ОБМЕНА' : 'НЕ УДАЛОСЬ СКОПИРОВАТЬ', 2500);
    setTimeout(() => { btn.textContent = 'СКОПИРОВАТЬ'; }, 1800);
  }

  async function openSystemModal() {
    $('sysModal').hidden = false;
    await loadSystemInfo();
  }
  function closeSystemModal() { $('sysModal').hidden = true; }

  function renderAboutTabs() {
    const nav = $('aboutTabs');
    nav.innerHTML = '';
    ABOUT_TABS.forEach((t, i) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'about-tab' + (t.id === state.aboutTab ? ' active' : '');
      b.setAttribute('role', 'tab');
      b.setAttribute('aria-selected', t.id === state.aboutTab ? 'true' : 'false');
      b.dataset.aboutTab = t.id;
      b.innerHTML = '<span class="about-num">ВОПРОС ' + String(i + 1).padStart(2, '0') + '</span>' + esc(t.q);
      nav.appendChild(b);
    });
    const cur = ABOUT_TABS.find((t) => t.id === state.aboutTab) || ABOUT_TABS[0];
    $('aboutPanel').innerHTML = cur.html;
    $('aboutPanel').setAttribute('aria-label', cur.q);
  }

  function selectAboutTab(id) {
    if (!ABOUT_TABS.some((t) => t.id === id)) return;
    state.aboutTab = id;
    renderAboutTabs();
  }

  function openLauncherModal() {
    renderAboutTabs();
    $('aboutModal').hidden = false;
  }
  function closeLauncherModal() { $('aboutModal').hidden = true; }

  function bindEvents() {
    document.querySelectorAll('.topbar [data-view]').forEach((t) =>
      t.addEventListener('click', () => switchView(t.dataset.view))
    );
    $('settingsForm').addEventListener('submit', saveSettings);
    // Переключатель категорий настроек: магазины / совместимость и загрузки / внешний вид.
    const tabs = $('settingsTabs');
    if (tabs) tabs.addEventListener('click', (e) => {
      const b = e.target.closest('[data-set-tab]');
      if (!b) return;
      state.settingsTab = b.dataset.setTab;
      applySettingsTab();
    });
    $('settingsCancel').addEventListener('click', () => {
      applyTheme(state.config && state.config.ui && state.config.ui.accent);
      switchView('library');
    });
    const profileHolder = $('profileContent');
    if (profileHolder) profileHolder.addEventListener('click', (e) => {
      const b = e.target.closest('#bugReportBtn, #featureRequestBtn');
      if (!b) return;
      showToast(b.id === 'bugReportBtn'
        ? 'ОТПРАВКА БАГ-РЕПОРТА ПОЯВИТСЯ ПОСЛЕ ПОДКЛЮЧЕНИЯ TELEGRAM-БОТА'
        : 'ОТПРАВКА ПРЕДЛОЖЕНИЯ ПОЯВИТСЯ ПОСЛЕ ПОДКЛЮЧЕНИЯ TELEGRAM-БОТА', 4500);
    });

    // Оверлей: положение, ориентация, включение метрик и порядок счётчиков.
    const ovSec = document.querySelector('#view-settings .set-section[data-cat="overlay"]');
    if (ovSec) {
      ovSec.addEventListener('click', (e) => {
        const d = state.overlayDraft;
        if (!d) return;
        const posBtn = e.target.closest('[data-ov-pos]');
        if (posBtn) { d.position = posBtn.dataset.ovPos; renderOverlayControls(); return; }
        const orBtn = e.target.closest('[data-ov-orient]');
        if (orBtn) { d.orientation = orBtn.dataset.ovOrient; renderOverlayControls(); return; }
        const mv = e.target.closest('[data-ov-move]');
        if (mv) {
          const k = mv.dataset.ovKey;
          const i = d.order.indexOf(k);
          const j = mv.dataset.ovMove === 'up' ? i - 1 : i + 1;
          if (i >= 0 && j >= 0 && j < d.order.length) {
            const tmp = d.order[i]; d.order[i] = d.order[j]; d.order[j] = tmp;
            renderOverlayControls();
          }
          return;
        }
      });
      ovSec.addEventListener('change', (e) => {
        const chk = e.target.closest('[data-ov-check]');
        if (chk && state.overlayDraft) {
          state.overlayDraft[chk.dataset.ovCheck] = chk.checked;
          renderOvPreviewChips();
        }
      });
    }
    // Живое превью метрик, пока открыта вкладка ОВЕРЛЕЙ.
    setInterval(() => {
      if (state.view === 'settings' && state.settingsTab === 'overlay') refreshOvPreview();
    }, 1000);

    // Быстрое переключение оверлея из окна лаунчера (дубль глобальной горячей клавиши).
    document.addEventListener('keydown', (e) => {
      if (e.shiftKey && (e.code === 'Numpad8' || e.key === '8') && e.target && !/INPUT|TEXTAREA|SELECT/.test(e.target.tagName || '')) {
        if (e.code !== 'Numpad8') return;
        e.preventDefault();
        invoke('overlay_toggle').then((vis) => {
          if (state.config && state.config.overlay) state.config.overlay.visible = !!vis;
          if ($('ov_visible')) $('ov_visible').checked = !!vis;
          if (state.overlayDraft) { state.overlayDraft.visible = !!vis; }
          showToast(vis ? 'ОВЕРЛЕЙ ВКЛЮЧЁН' : 'ОВЕРЛЕЙ ВЫКЛЮЧЕН', 2500);
        }).catch((err) => showToast('ОВЕРЛЕЙ: ' + String(err), 5000));
      }
    });

    // Оформление: пресеты цвета и ручной HEX-ввод с живым превью.
    $('ui_swatches').addEventListener('click', (e) => {
      const sw = e.target.closest('.swatch');
      if (!sw) return;
      $('ui_accent').value = sw.dataset.color;
      applyTheme(sw.dataset.color);
    });
    $('ui_accent').addEventListener('input', () => {
      const hex = normalizeHex($('ui_accent').value);
      if (hex) applyTheme(hex);
    });

    // Установка лаунчера Battle.net (скачивание в папку установок + префикс под выбранным Proton).
    $('bnetInstallBtn').addEventListener('click', async () => {
      const btn = $('bnetInstallBtn');
      if (btn.disabled) return;
      btn.disabled = true;
      btn.textContent = 'СКАЧИВАНИЕ...';
      try {
        const res = await invoke('battlenet_install');
        showToast(res.note || 'УСТАНОВЩИК BATTLE.NET ЗАПУЩЕН', 9000);
        btn.textContent = 'УСТАНОВКА...';
        let tries = 0;
        clearInterval(state.bnetPolling);
        state.bnetPolling = setInterval(async () => {
          tries += 1;
          await loadBnetLauncherStatus();
          if (tries >= 150) {
            // 10 минут прошло: прекращаем опрос, даём кнопке вернуться (статус обновится по фокусу окна).
            clearInterval(state.bnetPolling);
            state.bnetPolling = null;
            btn.disabled = false;
            btn.textContent = 'СКАЧАТЬ И УСТАНОВИТЬ BATTLE.NET';
          }
        }, 4000);
      } catch (e) {
        btn.disabled = false;
        btn.textContent = 'СКАЧАТЬ И УСТАНОВИТЬ BATTLE.NET';
        showToast('BATTLE.NET: ' + String(e), 9000);
      }
    });

    // Открыть Battle.net (через Proton с --in-process-gpu) и закрыть его (wineserver -k).
    if ($('bnetOpenBtn')) $('bnetOpenBtn').addEventListener('click', async () => {
      try {
        const res = await invoke('battlenet_open');
        showToast((res && res.note) || 'BATTLE.NET ЗАПУЩЕН', 5000);
      } catch (e) {
        showToast('BATTLE.NET: ' + String(e), 9000);
      }
    });
    if ($('bnetStopBtn')) $('bnetStopBtn').addEventListener('click', async () => {
      try {
        const res = await invoke('battlenet_stop');
        showToast(typeof res === 'string' ? res : 'BATTLE.NET ЗАКРЫТ', 4000);
      } catch (e) {
        showToast('BATTLE.NET: ' + String(e), 9000);
      }
    });
    // Возврат фокуса в окно: если открыты настройки, перепроверяем статус лаунчера Battle.net
    // (установка могла закончиться, пока окно было неактивно).
    window.addEventListener('focus', () => {
      if (document.querySelector('.nav-item.active[data-view="settings"]')) loadBnetLauncherStatus();
    });

    // Папка для скачивания игр Epic: системный диалог выбора папки.
    $('downloads_dir_browse').addEventListener('click', async () => {
      try {
        const res = await invoke('pick_folder', {
          start: $('downloads_dir').value.trim() || null,
          title: 'ВЫБЕРИТЕ ПАПКУ ДЛЯ СКАЧИВАНИЯ ИГР',
        });
        if (res) $('downloads_dir').value = res;
      } catch (e) {
        showToast('ВЫБОР ПАПКИ: ' + String(e) + '. Впишите путь вручную.', 7000);
      }
    });
    $('refreshBtn').addEventListener('click', refresh);

    /* ---------- вход через OAuth/OpenID ---------- */
    $('steamLoginBtn').addEventListener('click', async () => {
      const btn = $('steamLoginBtn');
      btn.disabled = true;
      const old = btn.textContent;
      btn.textContent = 'ОЖИДАНИЕ ВХОДА...';
      setStatus('ВОЙДИТЕ В STEAM В ОТКРЫВШЕМСЯ БРАУЗЕРЕ');
      try {
        const res = await invoke('steam_login');
        showToast('ВХОД ЧЕРЕЗ STEAM ВЫПОЛНЕН: ' + ((res && res.display_name) || ''), 4000);
        await reloadConfig();
        await refresh();
      } catch (e) {
        showToast('STEAM: ' + String(e), 8000);
      } finally {
        btn.textContent = old;
        renderAuthStates();
      }
    });

    $('steamLogoutBtn').addEventListener('click', async () => {
      try {
        await invoke('steam_logout');
        await reloadConfig();
        await refresh();
      } catch (e) {
        showToast(String(e), 6000);
      }
    });

    $('epicLoginBtn').addEventListener('click', async () => {
      try {
        await invoke('epic_login_begin');
        $('epicCodeBox').hidden = false;
        $('epicCodeInput').value = '';
        $('epicCodeInput').focus();
        setStatus('ВОЙДИТЕ В EPIC В БРАУЗЕРЕ И ВСТАВЬТЕ КОД АВТОРИЗАЦИИ');
      } catch (e) {
        showToast('EPIC: ' + String(e), 8000);
      }
    });

    $('epicFinishBtn').addEventListener('click', async () => {
      const code = $('epicCodeInput').value.trim();
      if (!code) {
        showToast('ВСТАВЬТЕ КОД АВТОРИЗАЦИИ EPIC', 4000);
        return;
      }
      const btn = $('epicFinishBtn');
      btn.disabled = true;
      try {
        const res = await invoke('epic_login_finish', { code });
        $('epicCodeBox').hidden = true;
        showToast('ВХОД ЧЕРЕЗ EPIC ВЫПОЛНЕН: ' + ((res && res.display_name) || ''), 4000);
        await reloadConfig();
        await refresh();
      } catch (e) {
        showToast('EPIC: ' + String(e), 8000);
      } finally {
        btn.disabled = false;
      }
    });

    $('epicLogoutBtn').addEventListener('click', async () => {
      try {
        await invoke('epic_logout');
        await reloadConfig();
        await refresh();
      } catch (e) {
        showToast(String(e), 6000);
      }
    });

    $('steamStoreBtn').addEventListener('click', async () => {
      const btn = $('steamStoreBtn');
      const old = btn.textContent;
      btn.disabled = true;
      btn.textContent = 'ОЖИДАНИЕ ВХОДА В ОКНЕ STEAM...';
      setStatus('ВОЙДИТЕ В STEAM В ОТКРЫВШЕМСЯ ОКНЕ ЛАУНЧЕРА');
      try {
        const res = await invoke('steam_store_login');
        showToast('БИБЛИОТЕКА STEAM ПОДТЯНУТА: ' + ((res && res.count) || 0) + ' ИГР', 4000);
        await refresh();
      } catch (e) {
        showToast('STEAM: ' + String(e), 8000);
      } finally {
        btn.textContent = old;
        btn.disabled = false;
      }
    });

    $('bnetLoginBtn').addEventListener('click', async () => {
      const btn = $('bnetLoginBtn');
      const old = btn.textContent;
      btn.disabled = true;
      btn.textContent = 'ОЖИДАНИЕ ВХОДА В ОКНЕ BATTLE.NET...';
      setStatus('ВОЙДИТЕ В BATTLE.NET В ОТКРЫВШЕМСЯ ОКНЕ ЛАУНЧЕРА');
      try {
        const res = await invoke('battlenet_login');
        $('bnetAuthState').textContent = 'ВХОД ВЫПОЛНЕН: ' + ((res && res.account) || '');
        showToast('BATTLE.NET: КУПЛЕНО ИГР ' + ((res && res.count) || 0), 4000);
        await reloadConfig();
        await refresh();
      } catch (e) {
        showToast('BATTLE.NET: ' + String(e), 8000);
      } finally {
        btn.textContent = old;
        btn.disabled = false;
        renderAuthStates();
      }
    });

    $('bnetLogoutBtn').addEventListener('click', async () => {
      try {
        const c = collectSettings();
        c.battlenet.account = '';
        await invoke('save_config', { config: c });
        await reloadConfig();
        await refresh();
      } catch (e) {
        showToast(String(e), 6000);
      }
    });

    /* ---------- профили пользователей ---------- */
    $('profileContent').addEventListener('click', async (e) => {
      if (e.target.closest('#profileRegisterBtn')) {
        const input = $('profileNickInput');
        const nick = input ? input.value.trim() : '';
        if (!nick) {
          showToast('ВВЕДИТЕ НИК', 3000);
          return;
        }
        try {
          const p = await invoke('profile_register', { nickname: nick });
          showToast('ПРОФИЛЬ СОЗДАН: ' + p.nickname, 3000);
          await loadProfiles();
        } catch (err) {
          showToast('ПРОФИЛЬ: ' + String(err), 6000);
        }
        return;
      }
      if (e.target.closest('#profileLogoutBtn')) {
        try {
          await invoke('profile_logout');
          await loadProfiles();
        } catch (err) {
          showToast(String(err), 5000);
        }
        return;
      }
      const pick = e.target.closest('[data-profile]');
      if (pick) {
        try {
          const p = await invoke('profile_switch', { id: pick.dataset.profile });
          showToast('ПРОФИЛЬ: ' + p.nickname, 2500);
          await loadProfiles();
        } catch (err) {
          showToast(String(err), 5000);
        }
      }
    });

    $('search').addEventListener('input', (e) => {
      state.search = e.target.value;
      renderGameList();
    });

    $('storeRow').addEventListener('click', (e) => {
      const node = e.target.closest('[data-store]');
      if (!node) return;
      state.storeFilter = node.dataset.store;
      renderStoreRow();
      renderStateRow();
      renderGameList();
    });

    $('stateRow').addEventListener('click', (e) => {
      const node = e.target.closest('[data-state]');
      if (!node) return;
      state.stateFilter = node.dataset.state;
      renderStateRow();
      renderGameList();
    });

    $('gameList').addEventListener('click', (e) => {
      const row = e.target.closest('[data-key]');
      if (!row) return;
      state.selectedKey = row.dataset.key;
      renderGameList();
      renderGamePage();
    });

    $('gameList').addEventListener('dblclick', (e) => {
      const row = e.target.closest('[data-key]');
      if (!row) return;
      state.selectedKey = row.dataset.key;
      renderGameList();
      renderGamePage();
      const g = selectedGame();
      if (g) {
        if (g.installed) runAction('launch', g);
        else requestInstall(g);
      }
    });

    $('gamePage').addEventListener('click', async (e) => {
      const eye = e.target.closest('[data-open-store]');
      if (eye) {
        const gEye = selectedGame();
        if (!gEye) return;
        const url = storePageUrl(gEye);
        if (!url) return;
        invoke('open_link', { url }).catch((err) => showToast('НЕ УДАЛОСЬ ОТКРЫТЬ СТРАНИЦУ: ' + String(err), 6000));
        return;
      }
      const fav = e.target.closest('[data-fav]');
      if (fav) {
        const gFav = selectedGame();
        if (gFav) toggleFav(gFav);
        return;
      }
      const ic = e.target.closest('[data-inst]');
      if (ic) {
        const gInst = selectedGame();
        if (!gInst) return;
        const cmd = ic.dataset.inst === 'pause' ? 'install_pause' : (ic.dataset.inst === 'resume' ? 'install_resume' : 'install_cancel');
        try {
          await invoke(cmd, { store: gInst.store, id: gInst.id });
          showToast(ic.dataset.inst === 'pause' ? 'ПАУЗА: ' + gInst.title : (ic.dataset.inst === 'resume' ? 'ПРОДОЛЖЕНО: ' + gInst.title : 'ОТМЕНА: ' + gInst.title), 3000);
          pollInstallStates();
        } catch (err) {
          showToast('НЕ ПОЛУЧИЛОСЬ: ' + String(err), 6000);
        }
        return;
      }
      const btn = e.target.closest('[data-act]');
      if (!btn) return;
      const g = selectedGame();
      if (!g) return;
      const act = btn.dataset.act;
      if (act === 'install') { requestInstall(g); return; }
      if (act === 'uninstall') {
        if (!confirm('Удалить игру «' + g.title + '»?')) return;
        try {
          const res = await invoke('uninstall_game', { store: g.store, id: g.id });
          showToast((res && res.note) || 'УДАЛЕНИЕ ЗАПУЩЕНО', 5000);
          pollInstallStates();
          if (g.store === 'steam') refresh();
        } catch (err) {
          showToast('УДАЛЕНИЕ: ' + String(err), 7000);
        }
        return;
      }
      if (act === 'verify') {
        try {
          const res = await invoke('verify_game', { store: g.store, id: g.id });
          showToast((res && res.note) || 'ПРОВЕРКА ЗАПУЩЕНА', 5000);
          pollInstallStates();
        } catch (err) {
          showToast('ПРОВЕРКА: ' + String(err), 7000);
        }
        return;
      }
      runAction(act, g);
    });

    if ($('sortSel')) $('sortSel').addEventListener('change', (e) => {
      state.sortMode = e.target.value || 'default';
      try { localStorage.setItem('812gl-sort', state.sortMode); } catch (err) { /* нет хранилища */ }
      renderGameList();
    });

    // Модалка компонентов: выбор строк и языков, подтверждение, отмена.
    $('compList').addEventListener('click', (e) => {
      const comp = e.target.closest('[data-comp]');
      if (comp) {
        const id = comp.dataset.comp;
        state.compSelected[id] = !state.compSelected[id];
        renderComponentsModal();
        return;
      }
      const lang = e.target.closest('[data-lang]');
      if (lang) {
        const id = lang.dataset.lang;
        state.compLangSel[id] = !state.compLangSel[id];
        renderComponentsModal();
      }
    });
    $('compCancel').addEventListener('click', closeComponentsModal);
    $('compModal').addEventListener('click', (e) => { if (e.target === $('compModal')) closeComponentsModal(); });
    $('compConfirm').addEventListener('click', () => {
      const g = state.compGame;
      if (!g) return;
      const key = g.store + ':' + g.id;
      const chosen = state.compComps.filter((c) => !c.required && state.compSelected[c.id]).map((c) => c.id);
      state.compChoice[key] = chosen;
      let chosenLangs = null;
      if (state.compLangs.length) {
        chosenLangs = state.compLangs.filter((l) => state.compLangSel[l.id]).map((l) => l.id);
        state.compLangChoice[key] = chosenLangs;
      }
      closeComponentsModal();
      runAction('install', g, chosen, chosenLangs === null ? undefined : chosenLangs);
    });

    $('aboutSystemBtn').addEventListener('click', openSystemModal);
    $('aboutLauncherBtn').addEventListener('click', openLauncherModal);
    $('sysCloseBtn').addEventListener('click', closeSystemModal);
    $('sysRefreshBtn').addEventListener('click', loadSystemInfo);
    $('sysCopyBtn').addEventListener('click', copySystemInfo);
    $('sysModal').addEventListener('click', (e) => { if (e.target === $('sysModal')) closeSystemModal(); });
    $('aboutModal').addEventListener('click', (e) => { if (e.target === $('aboutModal')) closeLauncherModal(); });
    $('sysModal').querySelectorAll('[data-close]').forEach((b) => b.addEventListener('click', closeSystemModal));
    $('aboutModal').querySelectorAll('[data-close]').forEach((b) => b.addEventListener('click', closeLauncherModal));
    $('aboutTabs').addEventListener('click', (e) => {
      const tab = e.target.closest('[data-about-tab]');
      if (tab) selectAboutTab(tab.dataset.aboutTab);
    });

    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !$('sysModal').hidden) { closeSystemModal(); return; }
      if (e.key === 'Escape' && !$('aboutModal').hidden) { closeLauncherModal(); return; }
      if (e.key === 'Escape' && !$('compModal').hidden) { closeComponentsModal(); return; }
      if (e.key === 'Escape' && state.view === 'settings') switchView('library');
      if (e.key === 'F5') { e.preventDefault(); refresh(); }
    });
  }

  /* ------------------------------------------------------------------ старт */
  /* ------------------------------------------------------------------ пиксельный выпадающий список */
  /* Нативный <select> открывается системным GTK-меню, которое не подчиняется теме лаунчера;
     поэтому поверх него строится собственный список на кнопках. Значение по-прежнему читается из select. */
  function closeAllMenus(except) {
    for (const s of document.querySelectorAll('select')) {
      if (s._pixelSelect && s._pixelSelect.wrap !== except) {
        s._pixelSelect.menu.hidden = true;
        s._pixelSelect.wrap.classList.remove('open');
      }
    }
  }
  function enhanceSelect(sel) {
    if (!sel || sel._pixelSelect) return;
    const wrap = document.createElement('div');
    wrap.className = 'pselect';
    sel.parentNode.insertBefore(wrap, sel);
    wrap.appendChild(sel);
    sel.classList.add('native-select-hidden');
    sel.tabIndex = -1;
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'pixel-input pixel-select pselect-btn';
    btn.setAttribute('aria-haspopup', 'listbox');
    btn.innerHTML = '<span class="pselect-label"></span>';
    const menu = document.createElement('div');
    menu.className = 'pselect-menu';
    menu.setAttribute('role', 'listbox');
    menu.hidden = true;
    wrap.appendChild(btn);
    wrap.appendChild(menu);
    const prefix = sel.dataset.labelPrefix || '';
    const sync = () => {
      const cur = sel.options[sel.selectedIndex];
      btn.querySelector('.pselect-label').textContent = prefix + (cur ? cur.textContent : '');
      btn.title = sel.title || '';
    };
    const close = () => { menu.hidden = true; wrap.classList.remove('open'); };
    const open = () => {
      menu.innerHTML = '';
      for (const o of sel.options) {
        const b = document.createElement('button');
        b.type = 'button';
        b.className = 'pselect-opt' + (o.selected ? ' active' : '');
        b.setAttribute('role', 'option');
        b.textContent = o.textContent;
        b.disabled = o.disabled;
        b.addEventListener('click', () => {
          sel.value = o.value;
          sel.dispatchEvent(new Event('change', { bubbles: true }));
          sync();
          close();
        });
        menu.appendChild(b);
      }
      closeAllMenus(wrap);
      menu.hidden = false;
      wrap.classList.add('open');
      sync();
    };
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      if (menu.hidden) open(); else close();
    });
    sel.addEventListener('change', sync);
    sel._pixelSelect = { wrap, btn, menu, sync };
    sync();
  }
  function syncSelect(sel) {
    if (sel && sel._pixelSelect) sel._pixelSelect.sync();
  }
  document.addEventListener('click', () => closeAllMenus(null));
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape') closeAllMenus(null); });

  /* ------------------------------------------------------------------ обновления лаунчера */
  function renderUpdate(check) {
    state.update = check;
    const st = $('updateState');
    const box = $('updateBox');
    if (!st || !box) return;
    if (!check) {
      box.hidden = true;
      return;
    }
    st.textContent = 'ТЕКУЩАЯ ВЕРСИЯ: ' + check.current_version;
    st.className = 'auth-state ' + (check.available ? 'on' : 'off');
    if (!check.available) {
      st.textContent += ' · ПОСЛЕДНЯЯ ВЕРСИЯ';
      box.hidden = true;
      return;
    }
    box.hidden = false;
    $('updateTitle').textContent = 'ДОСТУПНО ОБНОВЛЕНИЕ: ' + check.latest_version;
    const notes = [];
    if (check.pub_date) notes.push('ДАТА: ' + check.pub_date);
    notes.push(check.notes || 'ИСПРАВЛЕНИЯ И УЛУЧШЕНИЯ.');
    $('updateNotes').textContent = notes.join('\n');
    const btn = $('updateInstallBtn');
    if (check.asset) {
      btn.hidden = false;
      btn.disabled = false;
      btn.textContent = 'СКАЧАТЬ И УСТАНОВИТЬ';
      $('updateProgressText').textContent = '';
    } else {
      btn.hidden = true;
      $('updateProgressBox').hidden = true;
      $('updateProgressText').textContent = 'ДЛЯ ВАШЕЙ СИСТЕМЫ В ЭТОМ РЕЛИЗЕ НЕТ ФАЙЛА ОБНОВЛЕНИЯ';
    }
  }

  async function checkForUpdates(silent) {
    const btn = $('updateCheckBtn');
    const st = $('updateState');
    if (!silent && btn) { btn.disabled = true; btn.textContent = 'ПРОВЕРКА...'; }
    try {
      const res = await invoke('check_update');
      renderUpdate(res);
      if (!silent) {
        showToast(res.available ? 'ДОСТУПНО ОБНОВЛЕНИЕ: ' + res.latest_version : 'УСТАНОВЛЕНА ПОСЛЕДНЯЯ ВЕРСИЯ', 3500);
      } else if (res.available) {
        showToast('ДОСТУПНО ОБНОВЛЕНИЕ ЛАУНЧЕРА: ' + res.latest_version, 5000);
      }
    } catch (e) {
      if (!silent && st) {
        st.className = 'auth-state off';
        st.textContent = 'НЕ УДАЛОСЬ ПРОВЕРИТЬ ОБНОВЛЕНИЯ';
        showToast('НЕ УДАЛОСЬ ПРОВЕРИТЬ ОБНОВЛЕНИЯ: ' + String(e), 6000);
      }
    } finally {
      if (btn) { btn.disabled = false; btn.textContent = 'ПРОВЕРИТЬ ОБНОВЛЕНИЯ'; }
    }
  }

  async function pollUpdateProgress() {
    try {
      const p = await invoke('update_progress');
      if (!p) return;
      const box = $('updateProgressBox');
      if (box) box.hidden = false;
      const bar = $('updateBar');
      if (bar) bar.style.width = Math.max(0, Math.min(100, p.percent || 0)) + '%';
      let text = p.message || 'ПОДГОТОВКА...';
      if (p.total_mb > 0) text += ' · ' + p.downloaded_mb.toFixed(1) + ' / ' + p.total_mb.toFixed(1) + ' МБ';
      const pt = $('updateProgressText');
      if (pt) pt.textContent = text;
    } catch (e) { /* прогресс не критичен */ }
  }

  async function installUpdateClick() {
    if (!state.update || !state.update.asset) return;
    if (!confirm('СКАЧАТЬ И УСТАНОВИТЬ ОБНОВЛЕНИЕ ' + state.update.latest_version + '? ЛАУНЧЕР ПЕРЕЗАПУСТИТСЯ.')) return;
    const btn = $('updateInstallBtn');
    btn.disabled = true;
    btn.textContent = 'ЗАГРУЗКА...';
    $('updateProgressBox').hidden = false;
    $('updateBar').style.width = '0%';
    $('updateProgressText').textContent = 'ПОДГОТОВКА...';
    clearInterval(state.updatePolling);
    state.updatePolling = setInterval(pollUpdateProgress, 350);
    try {
      const msg = await invoke('install_update');
      clearInterval(state.updatePolling);
      state.updatePolling = null;
      showToast(msg, 6000);
      setStatus(msg);
    } catch (e) {
      clearInterval(state.updatePolling);
      state.updatePolling = null;
      btn.disabled = false;
      btn.textContent = 'СКАЧАТЬ И УСТАНОВИТЬ';
      $('updateProgressText').textContent = 'ОШИБКА: ' + String(e);
      showToast('ОШИБКА ОБНОВЛЕНИЯ: ' + String(e), 7000);
    }
  }

  async function initUpdates() {
    const btn = $('updateCheckBtn');
    if (btn) btn.addEventListener('click', () => checkForUpdates(false));
    const inst = $('updateInstallBtn');
    if (inst) inst.addEventListener('click', installUpdateClick);
    try {
      const ver = await invoke('app_version');
      const st = $('updateState');
      if (st) st.textContent = 'ТЕКУЩАЯ ВЕРСИЯ: ' + ver;
    } catch (e) { /* версию покажем после проверки */ }
    setTimeout(() => checkForUpdates(true), 1200);
  }

  async function loadLauncherVersion() {
    try {
      const v = await invoke('app_version');
      if (v) {
        state.launcherVersion = String(v);
        const el = $('launcherVersion');
        if (el) el.textContent = 'v' + state.launcherVersion;
      }
    } catch (e) {
      const el = $('launcherVersion');
      if (el) el.textContent = 'v?';
    }
  }

  async function init() {
    state.favorites = loadFavs();
    try { state.sortMode = localStorage.getItem('812gl-sort') || 'default'; } catch (e) { state.sortMode = 'default'; }
    try { state.lastSync = Number(localStorage.getItem('812gl-lastsync')) || 0; } catch (e) { state.lastSync = 0; }
    bindEvents();
    if ($('sortSel')) { enhanceSelect($('sortSel')); $('sortSel').value = state.sortMode; syncSelect($('sortSel')); }
    if ($('proton_tool')) enhanceSelect($('proton_tool'));
    try {
      state.config = await invoke('get_config');
    } catch (e) {
      state.config = { steam: {}, epic: {}, battlenet: {}, proton: {} };
      setStatus('КОНФИГ: ' + String(e));
    }
    await loadLauncherVersion();
    await loadProtonTools();
    await loadProfiles();
    fillSettings();
    await refresh();
    pollInstallStates();
    initUpdates();
    try {
      const st = await invoke('startup_status');
      if (st && (st.offline || st.phase === 'offline' || st.phase === 'error')) {
        showToast('АВТОНОМНЫЙ РЕЖИМ: НЕТ СЕТИ ИЛИ ОБНОВЛЕНИЕ НЕДОСТУПНО', 6500);
      }
    } catch (e) { /* статус запуска не критичен */ }
  }

  init();
})();
