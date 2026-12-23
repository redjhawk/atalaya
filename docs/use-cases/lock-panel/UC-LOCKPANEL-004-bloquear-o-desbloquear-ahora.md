# UC-LOCKPANEL-004: Bloquear o desbloquear ahora

Especificación: `docs/specifications/lock-panel/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- La página de bloqueo de un device que existe está abierta.

## Flujo principal

1. La persona pulsa «Bloquear ahora» (`LOCK`) o «Desbloquear ahora» (`UNLOCK`); actúa sin confirmación previa.
2. Hasta recibir la respuesta, los dos botones no se pueden pulsar y la página indica que está enviando la orden.
3. La página pide el bloqueo manual (`POST /policies/{device}/lock|unlock`, UC-LOCK-004).
4. La respuesta trae el comando en `sent`: la página indica que la orden se envió al device y espera su confirmación.
5. La página vuelve a cargar el estado de bloqueo (UC-LOCKPANEL-005).
6. Los dos botones se pueden pulsar de nuevo.

## Flujos alternativos

- **A1. Device desconectado** (paso 4): el comando viene en `pending`; la página indica que el device no está conectado
  y que la orden se le enviará cuando se conecte.
- **A2. Comando pendiente ya existente** (paso 4): se muestra igual que si lo creara la petición.
- **A3. Pulsación nueva** (paso 6): el indicador anterior se sustituye.

## Flujos de error

- **E1. La petición falla** (paso 4; device inexistente, error del server o de red): la página indica que no se pudo
  enviar la orden; el estado mostrado no cambia. Los botones se pueden pulsar de nuevo.

## Postcondiciones

- Con éxito, existe un `LOCK`/`UNLOCK` manual en `sent` o `pending`; el estado deseado mostrado cambia y el estado de
  bloqueo no, hasta el ack `ok`.

## Requisitos cubiertos

FR-LOCKPANEL-011, FR-LOCKPANEL-012, FR-LOCKPANEL-013, FR-LOCKPANEL-014, FR-LOCKPANEL-015, FR-LOCKPANEL-016.
