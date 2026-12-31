'use strict';

// The anti-theft mode page of a device (#151): its state and the actions
// activate, renew and deactivate; its alert numbers (a form sent whole);
// the alerts of the most recent activation; and its alarm (#199). State,
// alerts and alarm are refreshed every 10 s while the tab is visible; the
// form is never touched by a refresh. Built with DOM nodes and textContent only.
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

  function renderState(body) {
    showAlarmButtons(body.activation !== null);
    show('state', body.activation === null
      ? 'Inactivo'
      : 'Activo hasta ' + formatTime(body.activation.ends_at));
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
    if (done) await Promise.all([loadState(), loadAlerts(), loadAlarm()]);
    show('action-status', message);
    acting = false;
    for (const id of ACTIONS) byId(id).disabled = false;
  }

  // Alarm (#199): the current alarm, and sound and stop while the mode is
  // active.

  const STOP_REASON_TEXT = {
    panel: 'desde el panel',
    timeout: 'a los 15 minutos',
    pin: 'con el PIN en el móvil',
    mode_ended: 'por fin del modo',
    expired_undelivered: 'caducada sin entregar',
  };
  const ALARM_BUTTONS = ['alarm-sound', 'alarm-stop'];
  let alarmActing = false;

  /** The lines that describe `alarm` at `nowMs`: its state, then the stop request. */
  function alarmText(alarm, nowMs) {
    if (alarm === null) return ['Sin alarma', ''];
    let state;
    switch (alarm.status) {
      case 'pending':
        state = 'Pendiente: esperando a que el device la reciba';
        break;
      case 'ringing':
        state = alarm.ends_at > nowMs
          ? 'Sonando, quedan ' + Math.ceil((alarm.ends_at - nowMs) / 60000) + ' min'
          : 'Sonando: debía pararse a las ' + formatTime(alarm.ends_at);
        break;
      case 'stopped':
        state = 'Parada: ' + (STOP_REASON_TEXT[alarm.stop_reason] ?? alarm.stop_reason) +
          ' · ' + formatTime(alarm.ended_at);
        break;
      case 'error':
        state = 'Error: el device no pudo hacerla sonar';
        break;
      default:
        state = String(alarm.status);
    }
    const active = alarm.status === 'pending' || alarm.status === 'ringing';
    const stop = alarm.stop_request && alarm.stop_request.status;
    let extra = '';
    if (active && (stop === 'pending' || stop === 'sent')) {
      extra = 'Parada pedida, esperando al device';
    } else if (stop === 'error') {
      extra = 'El device no pudo pararla';
    }
    return [state, extra];
  }

  function isAlarm(alarm) {
    return alarm === null || (alarm && typeof alarm === 'object' &&
      typeof alarm.status === 'string');
  }

  function renderAlarm(alarm) {
    const [state, extra] = alarmText(alarm, Date.now());
    show('alarm-state', state);
    show('alarm-stop-state', extra);
  }

  function showAlarmButtons(active) {
    for (const id of ALARM_BUTTONS) byId(id).hidden = !active;
  }

  /** Loads the current alarm; returns whether it was shown. The block is
   * shown only after its first load, so its first view is never empty. */
  async function loadAlarm() {
    const result = await read(base + '/alarm');
    if (unknown) return false;
    if (result.kind === 'unknown') {
      setUnknown();
      return false;
    }
    byId('alarm').hidden = false;
    if (result.kind === 'ok' && result.body && isAlarm(result.body.alarm)) {
      renderAlarm(result.body.alarm);
      if (!alarmActing) show('alarm-status', '');
      return true;
    }
    show('alarm-status', 'No se pudo cargar la alarma');
    return false;
  }

  async function actAlarm(action, failure) {
    if (alarmActing) return;
    alarmActing = true;
    for (const id of ALARM_BUTTONS) byId(id).disabled = true;
    show('alarm-status', '');
    let message = failure;
    try {
      const response = await fetch(base + '/alarm/' + action, { method: 'POST' });
      if (response.status === 200 || response.status === 201) {
        const alarm = await response.json();
        if (isAlarm(alarm) && alarm !== null) {
          renderAlarm(alarm);
          message = '';
        }
      } else if (response.status === 409) {
        message = (await response.text()).trim();
      } else if (response.status === 404) {
        setUnknown();
      }
    } catch {
      // The failure message is already set.
    }
    show('alarm-status', message);
    alarmActing = false;
    for (const id of ALARM_BUTTONS) byId(id).disabled = false;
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

  // Refresh: every 10 s while the tab is visible, state and alerts only.

  let timer = null;
  let refreshing = false;

  async function refresh() {
    if (refreshing || unknown || document.visibilityState !== 'visible') return;
    refreshing = true;
    // A failed alarm load says so in its own block only.
    const [state, alerts] = await Promise.all([loadState(), loadAlerts(), loadAlarm()]);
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
  byId('alarm-sound').addEventListener('click', () => actAlarm('sound', 'No se pudo hacer sonar'));
  byId('alarm-stop').addEventListener('click', () => actAlarm('stop', 'No se pudo parar'));

  // The alarm is shown once the state has set its buttons.
  const stateThenAlarm = loadState().then(loadAlarm);
  Promise.all([stateThenAlarm, loadNumbers(), loadAlerts()]).then(() => {
    if (unknown) return;
    byId('loading').hidden = true;
    timer = setInterval(refresh, REFRESH_EVERY);
  });
})();
