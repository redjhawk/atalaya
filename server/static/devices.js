'use strict';

// The list of devices (#65): each one links to its map. Built with DOM
// nodes and textContent only, so no name or id is ever parsed as HTML.
(() => {
  const STATUS_TEXT = {
    loading: 'Cargando devices…',
    list: '',
    empty: 'No hay devices dados de alta.',
    error: 'No se han podido cargar los devices.',
  };

  const statusEl = document.getElementById('list-status');
  const listEl = document.getElementById('devices');
  const deleteErrorEl = document.getElementById('delete-error');
  const DELETE_ERROR = 'No se ha podido suprimir el device.';

  function setState(state) {
    statusEl.dataset.state = state;
    statusEl.textContent = STATUS_TEXT[state];
    statusEl.hidden = state === 'list';
    listEl.hidden = state !== 'list';
  }

  const pad = (n) => String(n).padStart(2, '0');

  /** `dd/mm/aaaa hh:mm` in the browser's time zone. */
  function formatTime(ms) {
    const date = new Date(ms);
    return pad(date.getDate()) + '/' + pad(date.getMonth() + 1) + '/' + date.getFullYear() +
      ' ' + pad(date.getHours()) + ':' + pad(date.getMinutes());
  }

  function item(device) {
    const li = document.createElement('li');
    li.className = 'device';
    li.dataset.id = device.id;
    if (device.revoked) li.dataset.revoked = '';
    const link = document.createElement('a');
    link.href = '/map/' + encodeURIComponent(device.id);
    link.className = 'name';
    link.textContent = device.name;
    li.append(link);
    const lock = document.createElement('a');
    lock.href = '/lock/' + encodeURIComponent(device.id);
    lock.className = 'lock';
    lock.textContent = 'Bloqueo';
    li.append(' ', lock);
    const antiTheft = document.createElement('a');
    antiTheft.href = '/anti-theft-mode/' + encodeURIComponent(device.id);
    antiTheft.className = 'anti-theft';
    antiTheft.textContent = 'Modo antirrobo';
    li.append(' ', antiTheft);
    const id = document.createElement('span');
    id.className = 'id';
    id.textContent = device.id;
    li.append(' ', id);
    if (device.revoked) {
      const revoked = document.createElement('span');
      revoked.className = 'revoked';
      revoked.textContent = 'Revocado';
      li.append(' ', revoked);
    }
    const contact = document.createElement('span');
    contact.className = 'contact';
    contact.textContent = device.last_contact == null
      ? 'Sin contacto todavía'
      : 'Último contacto: ' + formatTime(device.last_contact);
    li.append(' ', contact);
    if (device.deletable === true) {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'delete';
      button.textContent = 'Suprimir';
      button.addEventListener('click', () => remove(device, button));
      li.append(' ', button);
    }
    return li;
  }

  function showDeleteError(shown) {
    deleteErrorEl.textContent = shown ? DELETE_ERROR : '';
    deleteErrorEl.hidden = !shown;
  }

  /** Asks for confirmation, deletes the device, then reloads the list. */
  function remove(device, button) {
    const question = 'Se suprimirá el device «' + device.name + '» con todos sus datos. ' +
      'No se puede deshacer. El servidor no revoca su certificado: revócalo en Cloudflare.';
    if (!window.confirm(question)) return;
    showDeleteError(false);
    button.disabled = true;
    fetch('/devices/' + encodeURIComponent(device.id) + '/delete', { method: 'POST' })
      .then((response) => response.status === 204)
      .catch(() => false)
      .then((deleted) => {
        if (!deleted) showDeleteError(true);
        load();
      });
  }

  function load() {
    fetch('/devices', { cache: 'no-store' })
      .then((response) => {
        if (!response.ok) throw new Error('status ' + response.status);
        return response.json();
      })
      .then((body) => {
        const devices = body && body.devices;
        if (!Array.isArray(devices)) throw new Error('unexpected body');
        listEl.replaceChildren(...devices.map(item));
        setState(devices.length ? 'list' : 'empty');
      })
      .catch(() => setState('error'));
  }

  load();
})();
