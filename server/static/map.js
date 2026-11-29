'use strict';

(() => {
  const STATUS_TEXT = {
    loading: 'Cargando fixes…',
    fixes: '',
    empty: 'No hay fixes este día.',
    'unknown-device': 'El device no existe.',
    error: 'No se han podido cargar los fixes.',
  };

  const byId = (id) => document.getElementById(id);
  const statusEl = byId('status');
  const lastEl = byId('last');
  const dayEl = byId('day');

  const deviceId = decodeURIComponent(location.pathname.slice('/map/'.length));
  byId('device').textContent = deviceId;

  const map = L.map('map').setView([0, 0], 2);
  L.tileLayer('https://tile.openstreetmap.org/{z}/{x}/{y}.png', {
    maxZoom: 19,
    attribution:
      '&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a> contributors',
  }).addTo(map);
  const layers = L.layerGroup().addTo(map);
  window.atalayaMap = map;

  const pad = (n) => String(n).padStart(2, '0');

  /** The selected local day as { y, m, d } (m from 1). */
  let day = fromDate(new Date());
  let seq = 0;

  function fromDate(date) {
    return { y: date.getFullYear(), m: date.getMonth() + 1, d: date.getDate() };
  }

  function dayValue({ y, m, d }) {
    return String(y).padStart(4, '0') + '-' + pad(m) + '-' + pad(d);
  }

  /** `YYYY-MM-DD` to a day, or null when it is not a real date. */
  function parseDay(text) {
    const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(text);
    if (!match) return null;
    const [y, m, d] = match.slice(1).map(Number);
    const date = new Date(y, m - 1, d);
    if (date.getFullYear() !== y || date.getMonth() !== m - 1 || date.getDate() !== d) {
      return null;
    }
    return { y, m, d };
  }

  function setState(state) {
    statusEl.dataset.state = state;
    statusEl.textContent = STATUS_TEXT[state];
    statusEl.hidden = state === 'fixes';
  }

  function isFix(fix) {
    return (
      fix !== null &&
      typeof fix === 'object' &&
      ['lat', 'lon', 'acc', 'ts'].every((key) => Number.isFinite(fix[key]))
    );
  }

  function draw(fixes) {
    const points = fixes.map((fix) => [fix.lat, fix.lon]);
    const last = fixes[fixes.length - 1];
    L.marker([last.lat, last.lon]).addTo(layers);
    const circle = L.circle([last.lat, last.lon], { radius: last.acc }).addTo(layers);
    if (points.length >= 2) {
      L.polyline(points).addTo(layers);
    }
    const bounds = L.latLngBounds(points).extend(circle.getBounds());
    map.fitBounds(bounds, { padding: [24, 24], maxZoom: 18 });

    const time = new Date(last.ts);
    byId('last-time').textContent =
      pad(time.getHours()) + ':' + pad(time.getMinutes()) + ':' + pad(time.getSeconds());
    byId('last-acc').textContent = Math.round(last.acc) + ' m';
    lastEl.hidden = false;
  }

  async function fetchFixes(from, to) {
    const url =
      '/locations/' + encodeURIComponent(deviceId) + '?from=' + from + '&to=' + to;
    const response = await fetch(url);
    if (response.status === 404) return { state: 'unknown-device' };
    if (response.status !== 200) return { state: 'error' };
    const body = await response.json();
    if (!body || !Array.isArray(body.fixes) || !body.fixes.every(isFix)) {
      return { state: 'error' };
    }
    return { state: body.fixes.length === 0 ? 'empty' : 'fixes', fixes: body.fixes };
  }

  async function load() {
    seq += 1;
    const mine = seq;
    layers.clearLayers();
    lastEl.hidden = true;
    setState('loading');

    const from = new Date(day.y, day.m - 1, day.d).getTime();
    const to = new Date(day.y, day.m - 1, day.d + 1).getTime();
    let result;
    try {
      result = await fetchFixes(from, to);
    } catch {
      result = { state: 'error' };
    }
    if (mine !== seq) return;
    if (result.state === 'fixes') draw(result.fixes);
    setState(result.state);
  }

  function select(next) {
    day = next;
    dayEl.value = dayValue(day);
    load();
  }

  function shift(by) {
    select(fromDate(new Date(day.y, day.m - 1, day.d + by)));
  }

  dayEl.addEventListener('change', () => {
    const picked = parseDay(dayEl.value);
    if (picked) {
      select(picked);
    } else {
      dayEl.value = dayValue(day);
    }
  });
  byId('prev').addEventListener('click', () => shift(-1));
  byId('next').addEventListener('click', () => shift(1));

  select(day);

  // Device status: loaded once at page start, independent of the day shown.

  const DEVICE_STATUS_TEXT = {
    loading: 'Cargando estado…',
    ok: '',
    'no-samples': 'No hay datos de batería ni de red.',
    never: 'El device no ha reportado nunca.',
    error: 'No se ha podido cargar el estado.',
    'unknown-device': '',
  };
  const NETWORK_TEXT = { wifi: 'WiFi', mobile: 'Datos móviles', none: 'Sin red' };
  const MINUTE = 60000;
  const HOUR = 60 * MINUTE;
  const DAY = 24 * HOUR;

  const deviceStatusEl = byId('device-status');
  let deviceStatus = { state: 'loading', body: null };

  /** Elapsed time from `lastContact` to `now`, rounded down. */
  function formatLastSeen(lastContact, now) {
    const d = now - lastContact;
    if (d < MINUTE) return 'hace menos de 1 min';
    if (d < HOUR) return 'hace ' + Math.floor(d / MINUTE) + ' min';
    if (d < DAY) return 'hace ' + Math.floor(d / HOUR) + ' h';
    return 'hace ' + Math.floor(d / DAY) + ' d';
  }

  function isStatus(body) {
    if (!body || typeof body !== 'object') return false;
    if (body.last_contact !== null && !Number.isFinite(body.last_contact)) return false;
    const sample = body.sample;
    if (sample === null) return true;
    return (
      typeof sample === 'object' &&
      Number.isFinite(sample.ts) &&
      sample.battery !== null &&
      typeof sample.battery === 'object' &&
      Number.isFinite(sample.battery.level) &&
      typeof sample.battery.charging === 'boolean' &&
      sample.network !== null &&
      typeof sample.network === 'object' &&
      Object.hasOwn(NETWORK_TEXT, sample.network.type) &&
      (sample.network.signal === undefined || Number.isFinite(sample.network.signal))
    );
  }

  function stateOf(body) {
    if (body.last_contact === null) return 'never';
    return body.sample === null ? 'no-samples' : 'ok';
  }

  function renderLastSeen() {
    const { state, body } = deviceStatus;
    if (state !== 'ok' && state !== 'no-samples') return;
    byId('last-seen-text').textContent = formatLastSeen(body.last_contact, Date.now());
  }

  function renderSample(sample) {
    byId('battery-level').textContent = sample.battery.level + ' %';
    byId('battery-charging').textContent = sample.battery.charging ? 'cargando' : 'sin cargar';
    const { type, signal } = sample.network;
    byId('network-type').textContent = NETWORK_TEXT[type];
    const signalEl = byId('network-signal');
    signalEl.textContent = signal === undefined ? 'señal desconocida' : signal + ' dBm';
    signalEl.hidden = type === 'none';
  }

  function renderDeviceStatus() {
    const { state, body } = deviceStatus;
    const message = byId('device-status-message');
    deviceStatusEl.dataset.state = state;
    deviceStatusEl.hidden = state === 'unknown-device';
    message.textContent = DEVICE_STATUS_TEXT[state];
    message.hidden = state === 'ok' || state === 'unknown-device';
    if (state === 'ok') renderSample(body.sample);
    byId('battery').hidden = state !== 'ok';
    byId('network').hidden = state !== 'ok';
    byId('last-seen').hidden = state !== 'ok' && state !== 'no-samples';
    renderLastSeen();
  }

  async function fetchStatus() {
    const url = '/status/' + encodeURIComponent(deviceId);
    const response = await fetch(url, { cache: 'no-store' });
    if (response.status === 404) return { state: 'unknown-device', body: null };
    if (response.status !== 200) return { state: 'error', body: null };
    const body = await response.json();
    if (!isStatus(body)) return { state: 'error', body: null };
    return { state: stateOf(body), body };
  }

  async function loadStatus() {
    deviceStatus = { state: 'loading', body: null };
    renderDeviceStatus();
    try {
      deviceStatus = await fetchStatus();
    } catch {
      deviceStatus = { state: 'error', body: null };
    }
    renderDeviceStatus();
  }

  loadStatus();
  setInterval(renderLastSeen, 1000);
})();
