# Issue #150 [#122] Activar el modo antirrobo con un botón en la pantalla del locator

Part of #122

**Outcome**
La persona que lleva el device puede activar el modo antirrobo desde un botón en la pantalla del locator; el cambio llega al server y queda registrado como hecho desde el móvil.

**Acceptance**
- Con el modo inactivo, el botón lo activa con un toque, sin confirmación ni credencial.
- El evento se registra con origen «device».
- Con el modo activo, el locator lo muestra activo y no ofrece desactivarlo.
- Sin conexión, el botón dice que no se ha podido activar y no deja nada pendiente.

**Out of scope**
- Desactivar desde el móvil: llega con #140, ya con la credencial de Android. Hasta entonces se desactiva solo desde el panel. No se entrega ningún botón de desactivar sin credencial.
- El rastreo de alta frecuencia (#146) y las ráfagas (#147).

**Notes**
Cambio de locator y server; requiere revisión humana por su relación con el SOS.

## Blocked by

- #145


## Comments by trusted authors

### redjhawk at 2026-12-27T22:23:06Z

Respuesta del propietario (2026-12-27): c). El cuerpo de esta issue ha cambiado; vuelve a leerlo.

- Esta issue solo **activa** el modo desde el móvil. Todo lo de desactivar sale de aquí y llega con #140, ya con la credencial de Android: no entregues ningún botón ni ruta para desactivar desde el device.
- El criterio sobre rastreo y ráfagas ya no aplica.
- De lo ya especificado se mantiene: la petición sale al momento, sin diálogo de confirmación; sin conexión, el botón falla, lo dice y no deja nada pendiente; el device no puede renovar; el botón está en la pantalla de estado del locator.


### redjhawk at 2026-12-28T07:48:31Z

Conflicto del PR #231 resuelto (4c672e9): `main` está integrado en la rama y el PR vuelve a poder fusionarse, con los checks en verde. #224 y #150 usaban los mismos identificadores; los de #150 son ahora `FR-ANTITHEFT-043` (antes 032) y `TS-ANTITHEFT-022` (antes 017). Continúa desde `split`.


