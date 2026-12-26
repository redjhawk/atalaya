# Issue #150 [#122] Desactivar el modo antirrobo con un botón en la pantalla del locator

Part of #122

**Outcome**
La persona que lleva el device puede activar y desactivar el modo desde un botón en la pantalla del locator; el cambio llega al server y queda registrado como hecho desde el móvil. La clave/PIN de Android queda para #140.

**Acceptance**
- El botón desactiva la activación vigente y el rastreo y las ráfagas cesan.
- El evento se registra con origen «device».
- Con el modo inactivo, el botón puede activarlo.

**Notes**
Cambio de locator; requiere revisión humana por su relación con el SOS.

## Blocked by

- #145

## Comments by trusted authors

