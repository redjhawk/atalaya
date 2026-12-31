'use strict';

// The anti-theft mode page of a device (#151): its state and the actions
// activate, renew and deactivate; its alert numbers (a form sent whole);
// the alerts of the most recent activation; and the device information
// (#204). State, alerts and information are refreshed every 10 s while the
// tab is visible; the form is never touched
// by a refresh. Built with DOM nodes and textContent only.
(() => {
  const REFRESH_EVERY = 10000;
  const MAX_NUMBERS = 5;
  const EVENT_TEXT = {
    ACTIVATED: 'Activado',
    RENEWED: 'Renovado',
    DEACTIVATED: 'Desactivado',
    EXPIRED: 'Terminado (1 hora sin renovar)',
  };
  const REASON_TEXT = {
    no_service: 'sin cobertura',
    radio_off: 'modo avión',
    no_permission: 'sin permiso',
    error: 'error',
  };
  const SMS_TEXT = {
    success: 'sent',
    done: 'enviado',
    failed: 'fallido',
    offline: 'no enviado: móvil sin datos',
  };
  const CALL_TEXT = {
    success: 'done',
    done: 'hecha',
    failed: 'fallida',
    offline: 'no hecha: móvil sin datos',
  };

  const byId = (id) => document.getElementById(id);
  const deviceId = decodeURIComponent(location.pathname.split('/').pop());
  const base = '/anti-theft/' + encodeURIComponent(deviceId);
  byId('device').textContent = deviceId;
  byId('map-link').href = '/map/' + encodeURIComponent(deviceId);

  const pad = (n) => String(n).padStart(2, '0');

  /** `HH:MM` today, `dd/mm/aaaa hh:mm` another day, in the browser's zone. */
  function formatTime(ms) {
    const date = new Date(ms);
    const today = new Date();
    const clock = pad(date.getHours()) + ':' + pad(date.getMinutes());
    if (date.toDateString() === today.toDateString()) return clock;
    return pad(date.getDate()) + '/' + pad(date.getMonth() + 1) + '/' + date.getFullYear() +
      ' ' + clock;
  }

  function show(id, text) {
    const el = byId(id);
    el.textContent = text;
    el.hidden = text === '';
  }

  /** GET of a JSON body: `{ kind: 'ok', body }`, `'unknown'` or `'error'`. */
  async function read(path) {
    try {
      const response = await fetch(path, { cache: 'no-store' });
      if (response.status === 404) return { kind: 'unknown' };
      if (response.status !== 200) return { kind: 'error' };
      return { kind: 'ok', body: await response.json() };
    } catch {
      return { kind: 'error' };
    }
  }

  // Unknown device: only the message is left, and nothing more is asked.

  let unknown = false;

  function setUnknown() {
    unknown = true;
    clearInterval(timer);
    byId('loading').hidden = true;
    byId('content').hidden = true;
    byId('not-found').hidden = false;
  }

  // State and actions.

  function isState(body) {
    if (!body || typeof body !== 'object' || !('activation' in body)) return false;
    return body.activation === null ||
      (typeof body.activation === 'object' && Number.isFinite(body.activation.ends_at));
  }

  let modeActive = false;

  function renderState(body) {
    modeActive = body.activation !== null;
    show('state', body.activation === null
      ? 'Inactivo'
      : 'Activo hasta ' + formatTime(body.activation.ends_at));
    renderDeviceInfo();
  }

  /** Loads the state; returns whether it was shown. */
  async function loadState() {
    const result = await read(base);
    if (unknown) return false;
    if (result.kind === 'unknown') {
      setUnknown();
      return false;
    }
    if (result.kind === 'ok' && isState(result.body)) {
      renderState(result.body);
      show('state-status', '');
      return true;
    }
    if (byId('state').hidden) show('state-status', 'No se pudo cargar el estado.');
    return false;
  }

  const ACTIONS = ['activate', 'renew', 'deactivate'];
  let acting = false;

  async function act(action) {
    if (acting) return;
    acting = true;
    for (const id of ACTIONS) byId(id).disabled = true;
    show('action-status', '');
    let message = 'No se pudo hacer la acción.';
    let done = false;
    try {
      const response = await fetch(base + '/' + action, { method: 'POST' });
      if (response.status === 200 || response.status === 201) {
        message = '';
        done = true;
      } else if (response.status === 409) {
        message = 'No hay activación vigente';
      } else if (response.status === 404) {
        setUnknown();
      }
    } catch {
      // The failure message is already set.
    }
    if (done) await Promise.all([loadState(), loadAlerts(), loadDeviceInfo()]);
    show('action-status', message);
    acting = false;
    for (const id of ACTIONS) byId(id).disabled = false;
  }

  // Alert numbers: the saved list, and the rows the form edits.

  let saved = null;
  let rows = [];
  let saving = false;

  function numberList(body) {
    const list = body && body.numbers;
    const valid = Array.isArray(list) && list.every((item) =>
      item && typeof item.name === 'string' && typeof item.number === 'string');
    return valid ? list.map(({ name, number }) => ({ name, number })) : null;
  }

  function renderNotice() {
    byId('no-numbers').hidden = !(saved !== null && saved.length === 0);
  }

  function field(row, name, label) {
    const input = document.createElement('input');
    input.type = name === 'number' ? 'tel' : 'text';
    input.value = row[name];
    input.dataset.field = name;
    input.setAttribute('aria-label', label);
    const update = () => {
      row[name] = input.value;
    };
    input.addEventListener('input', update);
    input.addEventListener('change', update);
    return input;
  }

  function button(text, disabled, onClick) {
    const el = document.createElement('button');
    el.type = 'button';
    el.textContent = text;
    el.disabled = disabled;
    el.addEventListener('click', onClick);
    return el;
  }

  function move(index, by) {
    const [row] = rows.splice(index, 1);
    rows.splice(index + by, 0, row);
    renderRows();
  }

  function rowElement(row, index) {
    const el = document.createElement('div');
    el.className = 'number-row';
    el.append(
      field(row, 'name', 'Nombre'),
      field(row, 'number', 'Número'),
      button('Subir', index === 0, () => move(index, -1)),
      button('Bajar', index === rows.length - 1, () => move(index, 1)),
      button('Quitar', false, () => {
        rows.splice(index, 1);
        renderRows();
      }),
    );
    return el;
  }

  function renderRows() {
    byId('number-list').replaceChildren(...rows.map(rowElement));
    byId('add-number').disabled = rows.length >= MAX_NUMBERS;
  }

  function showNumbers(list) {
    saved = list;
    rows = list.map((item) => ({ ...item }));
    renderNotice();
    renderRows();
  }

  async function loadNumbers() {
    const result = await read(base + '/alert-numbers');
    if (unknown) return;
    if (result.kind === 'unknown') {
      setUnknown();
      return;
    }
    const list = result.kind === 'ok' ? numberList(result.body) : null;
    if (list === null) {
      show('numbers-status', 'No se pudieron cargar los números.');
      return;
    }
    show('numbers-status', '');
    showNumbers(list);
    byId('editor').hidden = false;
  }

  async function save() {
    if (saving) return;
    saving = true;
    const saveButton = byId('save-numbers');
    saveButton.disabled = true;
    show('save-status', '');
    const body = { numbers: rows.map(({ name, number }) => ({ name, number })) };
    let message = 'No se pudieron guardar los números.';
    try {
      const response = await fetch(base + '/alert-numbers', {
        method: 'PUT',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(body),
      });
      if (response.status === 200) {
        const list = numberList(await response.json());
        if (list !== null) {
          showNumbers(list);
          message = 'Números guardados';
        }
      } else if (response.status === 400) {
        message = 'No se guardaron los números: ' + (await response.text()).trim();
      }
    } catch {
      // The failure message is already set.
    }
    show('save-status', message);
    saving = false;
    saveButton.disabled = false;
  }

  function addNumber() {
    if (rows.length >= MAX_NUMBERS) return;
    rows.push({ name: '', number: '' });
    renderRows();
  }

  // Alerts of the most recent activation.

  function statusText(status, texts) {
    if (!status || typeof status !== 'object') return '';
    switch (status.status) {
      case texts.success:
        return texts.done + ' ' + formatTime(status.at);
      case 'pending':
        return 'pendiente';
      case 'failed':
        return texts.failed + ': ' + (REASON_TEXT[status.reason] ?? status.reason);
      case 'not_sent_offline':
        return texts.offline;
      default:
        return status.status;
    }
  }

  function recipientItem(recipient) {
    const li = document.createElement('li');
    li.textContent = recipient.name + ' · ' + recipient.number +
      ' · SMS: ' + statusText(recipient.sms, SMS_TEXT) +
      ' · Llamada: ' + statusText(recipient.call, CALL_TEXT);
    return li;
  }

  function eventElement(event) {
    const article = document.createElement('article');
    const title = document.createElement('h3');
    title.textContent = (EVENT_TEXT[event.type] ?? event.type) + ' · ' + formatTime(event.at);
    article.append(title);
    const recipients = Array.isArray(event.recipients) ? event.recipients : [];
    if (recipients.length === 0) {
      const none = document.createElement('p');
      none.textContent = 'Sin destinatarios';
      article.append(none);
    } else {
      const list = document.createElement('ul');
      list.className = 'recipients';
      list.append(...recipients.map(recipientItem));
      article.append(list);
    }
    return article;
  }

  function isAlerts(body) {
    return body && typeof body === 'object' && Array.isArray(body.events);
  }

  function renderAlerts(body) {
    const container = byId('alerts');
    if (body.activation_id === null) {
      const none = document.createElement('p');
      none.textContent = 'Sin activaciones del modo antirrobo';
      container.replaceChildren(none);
    } else {
      container.replaceChildren(...body.events.map(eventElement));
    }
    container.hidden = false;
  }

  /** Loads the alerts; returns whether they were shown. */
  async function loadAlerts() {
    const result = await read(base + '/alerts');
    if (unknown) return false;
    if (result.kind === 'unknown') {
      setUnknown();
      return false;
    }
    if (result.kind === 'ok' && isAlerts(result.body)) {
      renderAlerts(result.body);
      show('alerts-status', '');
      return true;
    }
    if (byId('alerts').hidden) show('alerts-status', 'No se pudieron cargar los avisos.');
    return false;
  }

  // Device information: the current request, the last reply and «Pedir
  // información», shown only while the mode is active.

  const REQUEST_TEXT = {
    pending: 'Información: pendiente',
    answered: 'Información: recibida',
    error: 'Información: el device no pudo darla',
  };
  const NETWORK_TEXT = { wifi: 'wifi', mobile: 'datos móviles' };
  const NOT_AVAILABLE = 'no disponible';

  /** The text of a request's state; `null` when none was made. */
  function requestText(request) {
    if (request === null) return 'Información: sin pedir';
    return REQUEST_TEXT[request.status] ?? 'Información: ' + request.status;
  }

  /** `dd/mm/aaaa` and `hh:mm:ss` of `ms` in the browser's zone. */
  function dateAndTime(ms) {
    const date = new Date(ms);
    return {
      day: pad(date.getDate()) + '/' + pad(date.getMonth() + 1) + '/' + date.getFullYear(),
      time: pad(date.getHours()) + ':' + pad(date.getMinutes()) + ':' + pad(date.getSeconds()),
    };
  }

  const datum = (value, text = (v) => String(v)) =>
    value === null || value === undefined ? NOT_AVAILABLE : text(value);

  const yesNo = (value) => (value ? 'sí' : 'no');

  /** The lines of the last reply; one line when none was received. */
  function replyLines(reply) {
    if (reply === null) return ['Sin información recibida'];
    const battery = reply.battery ?? {};
    const network = reply.network ?? {};
    const sim = reply.sim ?? {};
    const { day, time } = dateAndTime(reply.received_at);
    return [
      'Recibida el ' + day + ' a las ' + time,
      'Batería: ' + datum(battery.level, (v) => v + ' %'),
      'Cargando: ' + datum(battery.charging, yesNo),
      'Red: ' + datum(network.type, (v) => NETWORK_TEXT[v] ?? v),
      'Tipo de red: ' + datum(network.generation),
      'Operador: ' + datum(reply.operator),
      'SIM: ' + datum(sim.inserted, (v) => (v ? 'insertada' : 'no insertada')),
      'ICCID: ' + datum(sim.iccid),
      'Número: ' + datum(sim.number),
      'IMEI: ' + datum(reply.imei),
    ];
  }

  let deviceInfo = null;
  let asking = false;

  function renderDeviceInfo() {
    byId('device-info-request').hidden = !modeActive;
    if (deviceInfo === null) return;
    show('device-info-state', requestText(deviceInfo.request));
    const list = byId('device-info-reply');
    list.replaceChildren(...replyLines(deviceInfo.reply).map((line) => {
      const li = document.createElement('li');
      li.textContent = line;
      return li;
    }));
    list.hidden = false;
  }

  function isDeviceInfo(body) {
    return body && typeof body === 'object' && 'request' in body && 'reply' in body;
  }

  /** Loads the device information; returns whether it was shown. */
  async function loadDeviceInfo() {
    const result = await read(base + '/device-info');
    if (unknown) return false;
    if (result.kind === 'unknown') {
      setUnknown();
      return false;
    }
    if (result.kind === 'ok' && isDeviceInfo(result.body)) {
      deviceInfo = { request: result.body.request, reply: result.body.reply };
      renderDeviceInfo();
      show('device-info-status', '');
      return true;
    }
    show('device-info-status', 'No se pudo cargar la información del device');
    return false;
  }

  async function askDeviceInfo() {
    if (asking) return;
    asking = true;
    const askButton = byId('device-info-request');
    const focused = document.activeElement === askButton;
    askButton.disabled = true;
    show('device-info-ask-status', '');
    let message = 'No se pudo pedir la información';
    try {
      const response = await fetch(base + '/device-info/request', { method: 'POST' });
      if (response.status === 200 || response.status === 201) {
        const request = await response.json();
        deviceInfo = { request, reply: deviceInfo === null ? null : deviceInfo.reply };
        renderDeviceInfo();
        message = '';
      } else if (response.status === 409) {
        message = (await response.text()).trim();
      } else if (response.status === 404) {
        setUnknown();
        message = '';
      }
    } catch {
      // The failure message is already set.
    }
    show('device-info-ask-status', message);
    asking = false;
    askButton.disabled = false;
    if (focused && !askButton.hidden) askButton.focus();
  }

  // Refresh: every 10 s while the tab is visible; the form is never touched.

  let timer = null;
  let refreshing = false;

  async function refresh() {
    if (refreshing || unknown || document.visibilityState !== 'visible') return;
    refreshing = true;
    const [state, alerts] = await Promise.all([loadState(), loadAlerts(), loadDeviceInfo()]);
    refreshing = false;
    if (unknown) return;
    show('refresh-status', state && alerts ? '' : 'No se pudo actualizar la página.');
  }

  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible') refresh();
  });

  for (const id of ACTIONS) byId(id).addEventListener('click', () => act(id));
  byId('add-number').addEventListener('click', addNumber);
  byId('save-numbers').addEventListener('click', save);
  byId('device-info-request').addEventListener('click', askDeviceInfo);

  Promise.all([loadState(), loadNumbers(), loadAlerts(), loadDeviceInfo()]).then(() => {
    if (unknown) return;
    byId('loading').hidden = true;
    timer = setInterval(refresh, REFRESH_EVERY);
  });
})();
