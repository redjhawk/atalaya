'use strict';

(() => {
  const byId = id => document.getElementById(id);
  const deviceId = decodeURIComponent(location.pathname.slice('/call-policy/'.length));
  const encoded = encodeURIComponent(deviceId);
  const policyUrl = '/policies/' + encoded + '/call';
  const stateUrl = '/policies/' + encoded + '/call-state';
  const contactsUrl = '/contacts/' + encoded;

  const E164 = /^\+[1-9][0-9]{1,14}$/;
  const REGION = /^[A-Z]{2}$/;
  const MAX_NUMBERS = 1000;
  const STATE_TEXTS = {
    APPLIED: 'Aplicada',
    PENDING: 'Pendiente',
    ERROR: 'Error al aplicar',
    NONE: 'Sin cambios enviados',
  };
  const ACK_TEXTS = { ok: 'Correcto', error: 'Error' };

  /** Allowed numbers in order, without duplicates. */
  let allowed = [];
  /** The agenda photo: `{synced_at, contacts}`. */
  let photo = { synced_at: null, contacts: [] };
  let saving = false;

  byId('device').textContent = deviceId;
  byId('back').href = '/map/' + encoded;
  // Shown only once the back link points at this device's map.
  byId('header').hidden = false;

  const pad = n => String(n).padStart(2, '0');
  const formatDate = ms => {
    const d = new Date(ms);
    return pad(d.getDate()) + '/' + pad(d.getMonth() + 1) + '/' + d.getFullYear() + ' ' +
      pad(d.getHours()) + ':' + pad(d.getMinutes());
  };

  const setMessage = text => { byId('message').textContent = text; };
  const maxMessage = () => 'Se alcanzó el máximo de ' + MAX_NUMBERS + ' números permitidos.';

  const selectedMode = () => {
    const checked = document.querySelector('input[name=mode]:checked');
    return checked ? checked.value : 'OFF';
  };

  const renderModeNote = () => {
    byId('mode-note').hidden = selectedMode() === 'EXPLICIT_LIST';
  };

  const renderContacts = () => {
    const list = byId('contacts');
    list.replaceChildren(...photo.contacts.map(contact => {
      const item = document.createElement('li');
      const label = document.createElement('label');
      const box = document.createElement('input');
      box.type = 'checkbox';
      box.checked = allowed.includes(contact.number);
      box.addEventListener('change', () => {
        if (box.checked) {
          if (!allowed.includes(contact.number)) {
            if (allowed.length >= MAX_NUMBERS) {
              box.checked = false;
              setMessage(maxMessage());
              return;
            }
            allowed.push(contact.number);
          }
        } else {
          allowed = allowed.filter(n => n !== contact.number);
        }
        renderNumbers();
      });
      label.append(box, ' ' + contact.name + ' · ' + contact.number);
      item.append(label);
      return item;
    }));
    const note = byId('agenda-note');
    note.hidden = photo.contacts.length > 0;
    note.textContent = photo.synced_at === null
      ? 'El device no ha sincronizado su agenda.'
      : 'La agenda sincronizada está vacía.';
  };

  const renderOthers = () => {
    const inPhoto = new Set(photo.contacts.map(c => c.number));
    byId('others').replaceChildren(...allowed.filter(n => !inPhoto.has(n)).map(number => {
      const item = document.createElement('li');
      const remove = document.createElement('button');
      remove.type = 'button';
      remove.textContent = 'Quitar';
      remove.addEventListener('click', () => {
        allowed = allowed.filter(n => n !== number);
        renderNumbers();
      });
      item.append(number + ' ', remove);
      return item;
    }));
  };

  const renderNumbers = () => {
    renderContacts();
    renderOthers();
  };

  const renderPolicy = policy => {
    allowed = [...new Set(policy.allowed_numbers)];
    document.querySelectorAll('input[name=mode]').forEach(radio => {
      radio.checked = radio.value === policy.mode;
    });
    byId('region').value = policy.default_region;
    renderModeNote();
    renderNumbers();
  };

  const renderState = state => {
    byId('apply-state').textContent = STATE_TEXTS[state.state] || state.state;
    byId('last-ack').textContent = state.last_ack
      ? (ACK_TEXTS[state.last_ack.status] || state.last_ack.status) + ' · ' + formatDate(state.last_ack.at)
      : 'Ninguno';
  };

  const renderSynced = () => {
    const count = photo.contacts.length;
    byId('synced').textContent = photo.synced_at === null
      ? 'Nunca'
      : formatDate(photo.synced_at) + ' · ' + count + (count === 1 ? ' contacto' : ' contactos');
  };

  const read = url => fetch(url, { cache: 'no-store' }).then(
    response => response.ok
      ? response.json().then(body => ({ body }), () => ({ failed: true }))
      : { notFound: response.status === 404, failed: true },
    () => ({ failed: true }),
  );

  const load = async () => {
    const results = await Promise.all([read(policyUrl), read(contactsUrl), read(stateUrl)]);
    const status = byId('load-status');
    if (results.some(r => r.notFound)) {
      status.textContent = 'El device no existe.';
      return;
    }
    if (results.some(r => r.failed)) {
      status.textContent = 'Error al leer la política. Vuelve a cargar la página.';
      return;
    }
    const [policy, contacts, state] = results.map(r => r.body);
    photo = contacts;
    renderPolicy(policy);
    renderSynced();
    renderState(state);
    status.hidden = true;
    byId('policy').hidden = false;
    byId('state').hidden = false;
  };

  const addNumber = () => {
    const number = byId('number').value;
    if (!E164.test(number)) {
      setMessage('No es un número E.164 (p. ej. +15555550101).');
      return;
    }
    if (allowed.includes(number)) {
      setMessage('');
      return;
    }
    if (allowed.length >= MAX_NUMBERS) {
      setMessage(maxMessage());
      return;
    }
    allowed.push(number);
    byId('number').value = '';
    setMessage('');
    renderNumbers();
  };

  const refreshState = async () => {
    const result = await read(stateUrl);
    if (result.body) renderState(result.body);
  };

  const savePolicy = async () => {
    if (saving) return;
    const region = byId('region').value;
    if (!REGION.test(region)) {
      setMessage('La región por defecto no es válida: deben ser dos letras mayúsculas (p. ej. ES).');
      return;
    }
    saving = true;
    const button = byId('save');
    button.disabled = true;
    setMessage('');
    const body = { mode: selectedMode(), allowed_numbers: [...allowed], default_region: region };
    try {
      const response = await fetch(policyUrl, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(body),
      });
      if (!response.ok) throw new Error('status ' + response.status);
      renderPolicy(await response.json());
      setMessage('La política se guardó.');
      await refreshState();
    } catch (_) {
      setMessage('No se guardó la política. Vuelve a intentarlo.');
    } finally {
      saving = false;
      button.disabled = false;
    }
  };

  document.querySelectorAll('input[name=mode]').forEach(radio => {
    radio.addEventListener('change', renderModeNote);
  });
  byId('add').addEventListener('click', addNumber);
  byId('save').addEventListener('click', savePolicy);
  byId('policy').addEventListener('submit', event => event.preventDefault());

  load();
})();
