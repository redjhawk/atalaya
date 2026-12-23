'use strict';

// The lock page of a device (#130): its lock schedules (list and editor),
// the manual lock order, the confirmed and desired lock state, the policy
// status and the last lock command, refreshed every 10 s while visible.
// Built with DOM nodes and textContent only.
(() => {
  const REFRESH_EVERY = 10000;
  const DAYS = [
    ['mon', 'lun'],
    ['tue', 'mar'],
    ['wed', 'mié'],
    ['thu', 'jue'],
    ['fri', 'vie'],
    ['sat', 'sáb'],
    ['sun', 'dom'],
  ];
  const DAY_IDS = DAYS.map(([id]) => id);
  const DAY_LABEL = Object.fromEntries(DAYS);
  const STATE_TEXT = { LOCKED: 'Bloqueado', NORMAL: 'Normal' };
  const ORIGIN_TEXT = { SCHEDULE: 'por franja', MANUAL: 'manual' };
  const KIND_TEXT = { LOCK: 'Bloquear', UNLOCK: 'Desbloquear' };
  const REASON_TEXT = { schedule: 'por franja', manual: 'manual' };
  const STATUS_TEXT = { pending: 'pendiente', sent: 'enviado', ok: 'ok', error: 'error' };

  const byId = (id) => document.getElementById(id);
  const deviceId = decodeURIComponent(location.pathname.split('/').pop());
  const base = '/policies/' + encodeURIComponent(deviceId);
  byId('device').textContent = deviceId;
  byId('map-link').href = '/map/' + encodeURIComponent(deviceId);

  const pad = (n) => String(n).padStart(2, '0');

  /** `dd/mm/aaaa hh:mm` in the browser's time zone. */
  function formatTime(ms) {
    const date = new Date(ms);
    return pad(date.getDate()) + '/' + pad(date.getMonth() + 1) + '/' + date.getFullYear() +
      ' ' + pad(date.getHours()) + ':' + pad(date.getMinutes());
  }

  function show(id, text) {
    const el = byId(id);
    el.textContent = text;
    el.hidden = text === '';
  }

  // Unknown device: only the message is left, and nothing more is asked.

  let unknown = false;

  function setUnknown() {
    unknown = true;
    clearTimeout(timer);
    timer = null;
    byId('content').hidden = true;
    byId('unknown').hidden = false;
  }

  // Schedules: the saved list, and the draft the editor changes.

  let saved = [];
  let draft = [];
  let saving = false;

  function isSchedule(item) {
    return (
      item !== null &&
      typeof item === 'object' &&
      Array.isArray(item.days) &&
      item.days.every((day) => DAY_IDS.includes(day)) &&
      typeof item.start === 'string' &&
      typeof item.end === 'string' &&
      typeof item.enabled === 'boolean'
    );
  }

  function scheduleSet(body) {
    const list = body && body.schedules;
    return Array.isArray(list) && list.every(isSchedule) ? list : null;
  }

  const copy = (list) => list.map((item) => ({ ...item, days: [...item.days] }));
  const weekOrder = (days) => DAY_IDS.filter((day) => days.includes(day));

  function savedItem(schedule) {
    const li = document.createElement('li');
    let text = weekOrder(schedule.days).map((day) => DAY_LABEL[day]).join(', ') +
      ' · ' + schedule.start + ' – ' + schedule.end;
    if (schedule.start > schedule.end) text += ' (día siguiente)';
    text += ' · ' + (schedule.enabled ? 'habilitada' : 'deshabilitada');
    li.textContent = text;
    return li;
  }

  function renderSaved() {
    const list = byId('schedule-list');
    list.replaceChildren(...saved.map(savedItem));
    list.hidden = saved.length === 0;
    byId('no-schedules').hidden = saved.length !== 0;
  }

  function checkbox(checked, onChange) {
    const input = document.createElement('input');
    input.type = 'checkbox';
    input.checked = checked;
    input.addEventListener('change', () => onChange(input.checked));
    return input;
  }

  function labelled(text, input) {
    const label = document.createElement('label');
    label.append(input, ' ', text);
    return label;
  }

  function timeInput(schedule, field, text) {
    const input = document.createElement('input');
    input.type = 'time';
    input.value = schedule[field];
    input.dataset.field = field;
    input.setAttribute('aria-label', text);
    const update = () => {
      schedule[field] = input.value;
    };
    input.addEventListener('input', update);
    input.addEventListener('change', update);
    return input;
  }

  function editorRow(schedule, index) {
    const row = document.createElement('div');
    row.className = 'schedule';
    const days = document.createElement('div');
    days.className = 'days';
    for (const [day, text] of DAYS) {
      const box = checkbox(schedule.days.includes(day), (checked) => {
        schedule.days = checked
          ? weekOrder([...schedule.days, day])
          : schedule.days.filter((known) => known !== day);
      });
      box.dataset.day = day;
      days.append(labelled(text, box));
    }
    const hours = document.createElement('div');
    hours.className = 'hours';
    hours.append(timeInput(schedule, 'start', 'Inicio'), ' – ', timeInput(schedule, 'end', 'Fin'));
    const enabled = checkbox(schedule.enabled, (checked) => {
      schedule.enabled = checked;
    });
    enabled.dataset.field = 'enabled';
    const remove = document.createElement('button');
    remove.type = 'button';
    remove.textContent = 'Quitar';
    remove.addEventListener('click', () => {
      draft.splice(index, 1);
      renderEditor();
    });
    row.append(days, hours, labelled('habilitada', enabled), remove);
    return row;
  }

  function renderEditor() {
    byId('editor-rows').replaceChildren(...draft.map(editorRow));
  }

  function showSchedules(list) {
    saved = copy(list);
    draft = copy(list);
    renderSaved();
    renderEditor();
  }

  async function loadSchedules() {
    let list = null;
    try {
      const response = await fetch(base + '/lock-schedules', { cache: 'no-store' });
      if (response.status === 404) {
        setUnknown();
        return;
      }
      if (response.status === 200) list = scheduleSet(await response.json());
    } catch {
      list = null;
    }
    if (list === null) {
      show('schedules-status', 'No se pudieron cargar las franjas.');
      return;
    }
    show('schedules-status', '');
    showSchedules(list);
    byId('editor').hidden = false;
  }

  async function save() {
    if (saving) return;
    saving = true;
    const button = byId('save-schedules');
    button.disabled = true;
    show('save-status', 'Guardando…');
    const body = {
      schedules: draft.map((item) => ({ ...item, days: weekOrder(item.days) })),
    };
    let message = 'No se pudieron guardar las franjas.';
    let stored = false;
    try {
      const response = await fetch(base + '/lock-schedules', {
        method: 'PUT',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(body),
      });
      if (response.status === 200) {
        const list = scheduleSet(await response.json());
        if (list !== null) {
          showSchedules(list);
          message = 'Franjas guardadas';
          stored = true;
        }
      } else if (response.status === 400) {
        message = 'No se guardaron las franjas: ' + (await response.text());
      }
    } catch {
      // The failure message is already set.
    }
    show('save-status', message);
    saving = false;
    button.disabled = false;
    if (stored) loadState(false);
  }

  function addSchedule() {
    draft.push({ days: [], start: '22:00', end: '07:00', enabled: true });
    renderEditor();
  }

  // Manual lock order.

  let ordering = false;

  async function order(kind) {
    if (ordering) return;
    ordering = true;
    const buttons = [byId('lock-now'), byId('unlock-now')];
    for (const button of buttons) button.disabled = true;
    show('order-status', 'Enviando la orden…');
    let message = 'No se pudo enviar la orden.';
    let sent = false;
    try {
      const response = await fetch(base + '/' + kind, { method: 'POST' });
      if (response.status === 200 || response.status === 201) {
        const command = await response.json();
        message = command && command.status === 'sent'
          ? 'Orden enviada al device; espera su confirmación.'
          : 'El device no está conectado; la orden se le enviará cuando se conecte.';
        sent = true;
      }
    } catch {
      // The failure message is already set.
    }
    show('order-status', message);
    ordering = false;
    for (const button of buttons) button.disabled = false;
    if (sent) loadState(false);
  }

  // Lock state, policy and last command.

  let stateSeq = 0;
  let appliedSeq = 0;
  let rendered = false;

  function isState(body) {
    return (
      body !== null &&
      typeof body === 'object' &&
      Object.hasOwn(STATE_TEXT, body.state) &&
      Object.hasOwn(STATE_TEXT, body.desired) &&
      (body.last_command === null || isCommand(body.last_command))
    );
  }

  function isCommand(command) {
    return (
      typeof command === 'object' &&
      Object.hasOwn(KIND_TEXT, command.type) &&
      Object.hasOwn(REASON_TEXT, command.reason) &&
      Object.hasOwn(STATUS_TEXT, command.status) &&
      Number.isFinite(command.created_at) &&
      (command.acked_at === null || Number.isFinite(command.acked_at))
    );
  }

  function stateText(body) {
    const state = 'Estado: ' + STATE_TEXT[body.state];
    if (body.origin == null || body.since == null) {
      return state + '. El device aún no ha confirmado ningún bloqueo.';
    }
    return state + ' · ' + (ORIGIN_TEXT[body.origin] ?? body.origin) +
      ' · desde ' + formatTime(body.since);
  }

  function policyText(body) {
    if (body.state === body.desired) return 'Política: aplicada';
    if (body.last_command && body.last_command.status === 'error') {
      return 'Política: no aplicada (el device respondió con error)';
    }
    return 'Política: pendiente';
  }

  function commandText(command) {
    if (command === null) return 'Sin comandos de bloqueo';
    let text = 'Último comando: ' + KIND_TEXT[command.type] + ' · ' +
      REASON_TEXT[command.reason] + ' · ' + STATUS_TEXT[command.status] +
      ' · creado ' + formatTime(command.created_at);
    if (command.acked_at !== null) {
      text += ' · ack ' + formatTime(command.acked_at) + ' (' + STATUS_TEXT[command.status] + ')';
    } else if (command.status === 'pending' || command.status === 'sent') {
      text += ' · Sin ack todavía';
    }
    return text;
  }

  function renderState(body) {
    byId('state').textContent = stateText(body);
    byId('desired').textContent = 'Estado deseado: ' + STATE_TEXT[body.desired];
    byId('policy').textContent = policyText(body);
    byId('last-command').textContent = commandText(body.last_command);
    byId('state-view').hidden = false;
    rendered = true;
  }

  async function fetchState() {
    const response = await fetch(base + '/lock-state', { cache: 'no-store' });
    if (response.status === 404) return { kind: 'unknown' };
    if (response.status !== 200) return { kind: 'error' };
    const body = await response.json();
    return isState(body) ? { kind: 'state', body } : { kind: 'error' };
  }

  /** Loads and shows the state; a response older than the last shown is dropped. */
  async function loadState(isRefresh) {
    stateSeq += 1;
    const mine = stateSeq;
    let result;
    try {
      result = await fetchState();
    } catch {
      result = { kind: 'error' };
    }
    if (mine < appliedSeq || unknown) return;
    appliedSeq = mine;
    if (result.kind === 'unknown') {
      setUnknown();
    } else if (result.kind === 'state') {
      renderState(result.body);
      show('state-status', '');
      show('refresh-status', '');
    } else {
      if (!rendered) show('state-status', 'No se pudo cargar el estado.');
      if (isRefresh) show('refresh-status', 'No se pudo actualizar el estado.');
    }
  }

  // Refresh: every 10 s while the tab is visible, state only.

  let timer = null;
  let refreshing = false;

  function arm() {
    clearTimeout(timer);
    timer = null;
    if (document.visibilityState === 'visible' && !unknown && !refreshing) {
      timer = setTimeout(onTimer, REFRESH_EVERY);
    }
  }

  function onTimer() {
    timer = null;
    refresh();
  }

  async function refresh() {
    if (refreshing || unknown || document.visibilityState !== 'visible') return;
    refreshing = true;
    await loadState(true);
    refreshing = false;
    arm();
  }

  document.addEventListener('visibilitychange', () => {
    clearTimeout(timer);
    timer = null;
    if (document.visibilityState === 'visible') refresh();
  });

  byId('add-schedule').addEventListener('click', addSchedule);
  byId('save-schedules').addEventListener('click', save);
  byId('lock-now').addEventListener('click', () => order('lock'));
  byId('unlock-now').addEventListener('click', () => order('unlock'));

  loadSchedules();
  loadState(false).then(arm);
})();
