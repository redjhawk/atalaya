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
})();
