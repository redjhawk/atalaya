# Feature path: activar el modo antirrobo desde el device (issue #150)

Datos de partida: el device de prueba, dado de alta con su huella de ejemplo al arrancar el server, sin activación
vigente del modo antirrobo. Valores ficticios. El device actúa por el device API con su huella; la persona del panel
actúa y consulta por el panel.

El botón del locator (`locator-anti-theft-button`) no tiene superficie que el verificador pueda manejar: lo cubren los
tests de JVM (FR-LOCANTITHEFT-013) y la lista de comprobación manual de `apps/locator/README.md`. Este recorrido
comprueba la petición que el botón envía y su registro en el server.

## 1. Activar desde el device

1. El device pide su estado del modo antirrobo. Observa `active` `false` y `ends_at` `null`.
2. El device activa el modo antirrobo. Observa una respuesta de creación con `active` `true` y un `ends_at`.
3. Activa otra vez. Observa una respuesta de éxito (no de creación) con `active` `true` y el mismo `ends_at`.
4. La persona del panel pide la activación vigente. Observa una activación con ese mismo `ends_at`, 1 hora después de
   `started_at`, y un único evento `ACTIVATED` de `device`.
5. El device pide desactivar por el device API. Observa que la ruta no existe; vuelve a pedir su estado y sigue viendo
   `active` `true` con el mismo `ends_at`.

## 2. El panel desactiva lo que activó el device

1. La persona del panel desactiva el modo antirrobo. Observa la activación cerrada con `end_reason` `DEACTIVATED`.
2. El device pide su estado. Observa `active` `false`.
3. La persona del panel pide el historial. Observa esa activación con `ACTIVATED` de `device` y `DEACTIVATED` de
   `panel`, en ese orden.

## 3. Identidad y listener

1. Sin cabecera de huella, se pide activar por el device API. Se observa un rechazo por falta de identidad; la persona
   del panel pide la activación vigente y sigue viendo `null`.
2. Por el panel se pide activar en la ruta del device. Se observa que la ruta no existe.
