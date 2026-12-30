'use strict';

(() => {
  const STATUS_TEXT = {
    loading: 'Cargando fixes…',
    fixes: '',
    empty: 'No hay fixes este día.',
    'unknown-device': 'El device no existe.',
    error: 'No se han podido cargar los fixes.',
  };

  const STOP_STYLE = {
    radius: 12,
    color: '#c0392b',
    weight: 3,
    fillColor: '#f39c12',
    fillOpacity: 0.35,
    className: 'stop-marker',
  };
  const POINT_STYLE = {
    radius: 5,
    color: '#1f4e8c',
    weight: 2,
    fillColor: '#ffffff',
    fillOpacity: 1,
    className: 'fix-point',
  };

  const byId =(id) => document.getElementById(id);
  const statusEl = byId('status');
  const lastEl = byId('last');
  const dayEl = byId('day');

  const deviceId = decodeURIComponent(location.pathname.slice('/map/'.length));
  byId('device').textContent = deviceId;
  byId('call-policy').href = '/call-policy/' + encodeURIComponent(deviceId);
  byId('lock-link').href = '/lock/' + encodeURIComponent(deviceId);
  byId('anti-theft-link').href = '/anti-theft-mode/' + encodeURIComponent(deviceId);

  // No fade: a closed popup leaves the page at once, so a day load never
  // shows the text of the previous day.
  const map = L.map('map', { fadeAnimation: false }).setView([0, 0], 2);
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
  /** The fixes of the selected day the page shows, ordered by `ts`. */
  let track = [];
  // The stops of the day shown, kept so a live poll can redraw them with the trace.
  let dayStops = [];
  /** How the selected day's display ended, or null while loading. */
  let dayState = null;
  let pollTimer = null;
  let polling = false;
  const POLL_EVERY = 30000;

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

  /** Local `HH:MM:SS` of a Unix ms time. */
  function formatTime(ms) {
    const time = new Date(ms);
    return pad(time.getHours()) + ':' + pad(time.getMinutes()) + ':' + pad(time.getSeconds());
  }

  /** Local `HH:MM` of a Unix ms time, seconds dropped. */
  function formatHourMinute(ms) {
    const time = new Date(ms);
    return pad(time.getHours()) + ':' + pad(time.getMinutes());
  }

  function isStop(stop) {
    return (
      stop !== null &&
      typeof stop === 'object' &&
      ['from', 'to', 'lat', 'lon'].every((key) => Number.isFinite(stop[key]))
    );
  }

  /** A popup content builder that never parses `text` as HTML. */
  function popupText(text) {
    return () => {
      const span = document.createElement('span');
      span.textContent = text;
      return span;
    };
  }

  function fixText(fix) {
    return formatTime(fix.ts) + ' · ±' + Math.round(fix.acc) + ' m';
  }

  function draw(fixes, stops) {
    const points = fixes.map((fix) => [fix.lat, fix.lon]);
    const last = fixes[fixes.length - 1];
    const circle = L.circle([last.lat, last.lon], { radius: last.acc }).addTo(layers);
    if (points.length >= 2) {
      L.polyline(points).addTo(layers);
    }
    for (const stop of stops) {
      L.circleMarker([stop.lat, stop.lon], STOP_STYLE)
        .bindPopup(
          popupText('parado de ' + formatHourMinute(stop.from) + ' a ' + formatHourMinute(stop.to)),
        )
        .addTo(layers);
    }
    for (const fix of fixes) {
      L.circleMarker([fix.lat, fix.lon], { ...POINT_STYLE, atalayaTs: fix.ts })
        .bindPopup(popupText(fixText(fix)))
        .addTo(layers);
    }
    L.marker([last.lat, last.lon]).bindPopup(popupText(fixText(last))).addTo(layers);
    const bounds = L.latLngBounds(points).extend(circle.getBounds());
    // No animation: a live redraw refits at once, so the frame is never left
    // half-way when the next poll redraws.
    map.fitBounds(bounds, { padding: [24, 24], maxZoom: 18, animate: false });

    byId('last-time').textContent = formatTime(last.ts);
    byId('last-acc').textContent = Math.round(last.acc) + ' m';
    lastEl.hidden = false;
  }

  async function fetchFixes(from, to, init) {
    const url =
      '/locations/' + encodeURIComponent(deviceId) + '?from=' + from + '&to=' + to;
    const response = await fetch(url, init);
    if (response.status === 404) return { state: 'unknown-device' };
    if (response.status !== 200) return { state: 'error' };
    const body = await response.json();
    if (!body || !Array.isArray(body.fixes) || !body.fixes.every(isFix)) {
      return { state: 'error' };
    }
    return { state: body.fixes.length === 0 ? 'empty' : 'fixes', fixes: body.fixes };
  }

  /** The stops of the range, or null on any status or body but a valid 200. */
  async function fetchStops(from, to) {
    const url =
      '/locations/' + encodeURIComponent(deviceId) + '/stops?from=' + from + '&to=' + to;
    const response = await fetch(url);
    if (response.status !== 200) return null;
    const body = await response.json();
    if (!body || !Array.isArray(body.stops) || !body.stops.every(isStop)) return null;
    return body.stops;
  }

  /**
   * Loads and draws the selected day. Resolves to the state it ended in, or
   * null when a newer load superseded it.
   */
  async function load() {
    seq += 1;
    const mine = seq;
    clearTimeout(pollTimer);
    pollTimer = null;
    dayState = null;
    layers.clearLayers();
    map.closePopup();
    lastEl.hidden = true;
    setState('loading');

    const from = new Date(day.y, day.m - 1, day.d).getTime();
    const to = new Date(day.y, day.m - 1, day.d + 1).getTime();
    const [fixes, stops] = await Promise.all([
      fetchFixes(from, to).catch(() => ({ state: 'error' })),
      fetchStops(from, to).catch(() => null),
    ]);
    if (mine !== seq) return null;
    let state = fixes.state;
    if ((state === 'fixes' || state === 'empty') && stops === null) state = 'error';
    if (state === 'fixes') draw(fixes.fixes, stops);
    setState(state);
    showRefresh(state);
    track = state === 'fixes' ? fixes.fixes : [];
    dayStops = state === 'fixes' || state === 'empty' ? stops : [];
    dayState = state;
    armPoll();
    return state;
  }

  // Live map: while today is shown and the tab is visible, asks every 30 s for
  // the fixes after the last one shown and adds them.

  function sameDay(a, b) {
    return a.y === b.y && a.m === b.m && a.d === b.d;
  }

  function isLive() {
    return (
      document.visibilityState === 'visible' &&
      dayState !== null &&
      dayState !== 'unknown-device' &&
      sameDay(day, fromDate(new Date()))
    );
  }

  function armPoll() {
    clearTimeout(pollTimer);
    pollTimer = null;
    if (isLive() && !polling) pollTimer = setTimeout(onPollTimer, POLL_EVERY);
  }

  function onPollTimer() {
    pollTimer = null;
    poll();
  }

  async function poll() {
    if (polling || !isLive()) return;
    polling = true;
    const mine = seq;
    const from = track.length
      ? track[track.length - 1].ts + 1
      : new Date(day.y, day.m - 1, day.d).getTime();
    const to = new Date(day.y, day.m - 1, day.d + 1).getTime();
    let result;
    try {
      result = await fetchFixes(from, to, { cache: 'no-store' });
    } catch {
      result = null;
    }
    polling = false;
    if (mine !== seq) {
      if (pollTimer === null) armPoll();
      return;
    }
    applyPoll(result);
    armPoll();
  }

  /** Shows a poll's answer; a failed poll changes nothing. */
  function applyPoll(result) {
    if (result && result.state === 'fixes') {
      track = track.concat(result.fixes);
      layers.clearLayers();
      draw(track, dayStops);
      dayState = 'fixes';
      setState('fixes');
      showRefresh('fixes');
    } else if (result && result.state === 'empty' && dayState === 'error') {
      dayState = 'empty';
      setState('empty');
      showRefresh('empty');
    }
  }

  document.addEventListener('visibilitychange', () => {
    clearTimeout(pollTimer);
    pollTimer = null;
    if (document.visibilityState === 'visible') poll();
  });

  function select(next) {
    day = next;
    dayEl.value = dayValue(day);
    return load();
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

  // «Actualizar ahora»: asks the device for a fresh fix, says whether the
  // request reached it, and waits for the new fix while the page is open.

  const REFRESH_TEXT = {
    idle: '',
    sending: 'Enviando la petición…',
    sent: 'Petición enviada al device. Esperando el fix nuevo…',
    pending:
      'El device no está conectado: la petición queda pendiente y se le enviará cuando se ' +
      'conecte. Esperando el fix nuevo…',
    failed: 'No se ha podido pedir la actualización.',
  };
  const CHECK_EVERY = 2000;

  const refreshEl = byId('refresh');
  const refreshStatusEl = byId('refresh-status');
  /** The wait for the new fix: null, or the earliest server time a new fix can have. */
  let wait = null;
  let waitToken = 0;
  let checkTimer = null;

  /** A day load that answered 200 shows the button; a 404 hides it. */
  function showRefresh(state) {
    if (state === 'fixes' || state === 'empty') refreshEl.hidden = false;
    if (state === 'unknown-device') refreshEl.hidden = true;
  }

  function setRefreshState(state, text = REFRESH_TEXT[state]) {
    refreshStatusEl.dataset.state = state;
    refreshStatusEl.textContent = text;
    refreshStatusEl.hidden = state === 'idle';
  }

  function stopWaiting() {
    clearTimeout(checkTimer);
    checkTimer = null;
    wait = null;
  }

  function startWaiting(since) {
    waitToken += 1;
    wait = { since, token: waitToken };
    scheduleCheck(waitToken);
  }

  function scheduleCheck(token) {
    checkTimer = setTimeout(() => check(token), CHECK_EVERY);
  }

  /** The command of a refresh response, or null when the body is unexpected. */
  function refreshCommand(body) {
    const valid =
      body !== null &&
      typeof body === 'object' &&
      (body.status === 'sent' || body.status === 'pending') &&
      Number.isInteger(body.created_at);
    return valid ? body : null;
  }

  async function requestRefresh() {
    const url = '/locations/' + encodeURIComponent(deviceId) + '/refresh';
    const response = await fetch(url, { method: 'POST' });
    if (response.status !== 200 && response.status !== 201) return null;
    return refreshCommand(await response.json());
  }

  /**
   * The earliest server time a new fix can have, read at the press: just after
   * the fix the server received last, or 0 when there is none or the read fails.
   */
  async function pressBaseline() {
    try {
      const fix = await fetchLatest();
      return fix ? fix.received_at + 1 : 0;
    } catch {
      return 0;
    }
  }

  async function refresh() {
    stopWaiting();
    refreshEl.disabled = true;
    setRefreshState('sending');
    const baseline = await pressBaseline();
    let command;
    try {
      command = await requestRefresh();
    } catch {
      command = null;
    }
    if (command) {
      setRefreshState(command.status);
      // An already pending command keeps its older created_at, so the
      // baseline keeps fixes received before this press out.
      startWaiting(Math.max(command.created_at, baseline));
    } else {
      setRefreshState('failed');
    }
    refreshEl.disabled = false;
  }

  /** The fix the server received last, or null when the check fails. */
  async function fetchLatest() {
    const url = '/locations/' + encodeURIComponent(deviceId) + '/latest';
    const response = await fetch(url, { cache: 'no-store' });
    if (response.status !== 200) return null;
    const body = await response.json();
    const fix = body && body.fix;
    return isFix(fix) && Number.isInteger(fix.received_at) ? fix : null;
  }

  /** One check for the new fix; on one, shows today and stops waiting. */
  async function check(token) {
    if (!wait || wait.token !== token) return;
    let fix;
    try {
      fix = await fetchLatest();
    } catch {
      fix = null;
    }
    if (fix && wait && wait.token === token && fix.received_at >= wait.since) {
      const state = await select(fromDate(new Date()));
      if (wait && wait.token === token && state === 'fixes') {
        stopWaiting();
        setRefreshState('arrived', 'Fix nuevo recibido a las ' + formatTime(fix.ts) + '.');
        return;
      }
    }
    if (wait && wait.token === token) scheduleCheck(token);
  }

  refreshEl.addEventListener('click', refresh);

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
  const TRACKING_TEXT = {
    moving: 'en movimiento',
    reduced: 'reducido (batería baja)',
    no_permission: 'sin permiso de ubicación',
    anti_theft: 'antirrobo',
  };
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

  /** Local `HH:MM` of a Unix ms time. */
  function formatClock(ms) {
    const time = new Date(ms);
    return pad(time.getHours()) + ':' + pad(time.getMinutes());
  }

  /** The «Rastreo: …» line of a sample's tracking state, or null when there is none to show. */
  function trackingLine(tracking) {
    if (!tracking || typeof tracking !== 'object') return null;
    if (tracking.state === 'still') {
      return Number.isFinite(tracking.since) ? 'Rastreo: parado desde ' + formatClock(tracking.since) : null;
    }
    return Object.hasOwn(TRACKING_TEXT, tracking.state) ? 'Rastreo: ' + TRACKING_TEXT[tracking.state] : null;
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
    const line = state === 'ok' ? trackingLine(body.sample.tracking) : null;
    const trackingEl = byId('tracking');
    trackingEl.textContent = line ?? '';
    trackingEl.hidden = line === null;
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
