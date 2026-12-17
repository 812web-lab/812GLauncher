/* Внутриигровой оверлей: раз в 500 мс опрашивает оболочку (настройки + метрики) и рисует чипы. */
(function () {
  'use strict';
  const invoke = window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke;
  const root = document.getElementById('ovRoot');
  const chips = document.getElementById('ovChips');
  const LABELS = { fps: 'FPS', cpu: 'ЦП', cpu_temp: 'ТЕМП ЦП', ram: 'ОЗУ', gpu: 'ГП', gpu_temp: 'ТЕМП ГП', vram: 'VRAM' };

  function num(v, digits) {
    if (typeof v !== 'number' || !isFinite(v)) return '—';
    return digits ? v.toFixed(digits) : String(Math.round(v));
  }
  function gb(mb) {
    if (typeof mb !== 'number' || !isFinite(mb)) return '—';
    return (mb / 1024).toFixed(1);
  }
  function valueOf(key, m) {
    switch (key) {
      case 'fps': return num(m.fps, 0);
      case 'cpu': return (typeof m.cpu_percent === 'number') ? num(m.cpu_percent, 0) + '%' : '—';
      case 'cpu_temp': return (typeof m.cpu_temp_c === 'number') ? num(m.cpu_temp_c, 0) + '°C' : '—';
      case 'ram': return (typeof m.ram_used_mb === 'number' && typeof m.ram_total_mb === 'number')
        ? gb(m.ram_used_mb) + ' / ' + gb(m.ram_total_mb) + ' ГБ' : '—';
      case 'gpu': return (typeof m.gpu_percent === 'number') ? num(m.gpu_percent, 0) + '%' : '—';
      case 'gpu_temp': return (typeof m.gpu_temp_c === 'number') ? num(m.gpu_temp_c, 0) + '°C' : '—';
      case 'vram': return (typeof m.vram_used_mb === 'number' && typeof m.vram_total_mb === 'number')
        ? gb(m.vram_used_mb) + ' / ' + gb(m.vram_total_mb) + ' ГБ' : '—';
      default: return '—';
    }
  }

  let lastSig = '';
  const nodes = {};

  function rebuild(cfg) {
    const order = (Array.isArray(cfg.order) ? cfg.order : []).filter((k) => LABELS[k] && cfg[k] !== false);
    chips.innerHTML = '';
    for (const key of Object.keys(nodes)) delete nodes[key];
    for (const key of order) {
      const chip = document.createElement('div');
      chip.className = 'ov-chip';
      const k = document.createElement('span');
      k.className = 'ov-k';
      k.textContent = LABELS[key];
      const v = document.createElement('span');
      v.className = 'ov-v';
      v.textContent = '—';
      chip.appendChild(k);
      chip.appendChild(v);
      chips.appendChild(chip);
      nodes[key] = v;
    }
  }

  async function tick() {
    if (!invoke) { setTimeout(tick, 1000); return; }
    try {
      const res = await invoke('overlay_poll');
      if (res && res.config) {
        const cfg = res.config;
        const accent = res.accent || '#2BAD72';
        document.documentElement.style.setProperty('--ov-accent', accent);
        root.className = 'ov-root pos-' + (cfg.position || 'top-left') + ' ' + (cfg.orientation || 'horizontal');
        const order = (Array.isArray(cfg.order) ? cfg.order : []).filter((k) => LABELS[k] && cfg[k] !== false);
        const sig = order.join(',');
        if (sig !== lastSig) {
          rebuild(cfg);
          lastSig = sig;
        }
        const m = res.metrics || {};
        for (const key of order) {
          if (nodes[key]) nodes[key].textContent = valueOf(key, m);
        }
      }
    } catch (e) { /* окно могли скрыть — просто ждём следующий тик */ }
    setTimeout(tick, 500);
  }
  tick();
})();
