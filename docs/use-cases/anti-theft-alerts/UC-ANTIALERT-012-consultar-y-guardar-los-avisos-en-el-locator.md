# UC-ANTIALERT-012: El locator consulta y guarda sus avisos

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Locator (device).

## Precondiciones

- El locator está desplegado y su servicio de ubicación está en marcha o va a arrancar.

## Flujo principal

1. El locator consulta `GET /anti-theft-alerts/{device}` al arrancar el servicio de ubicación.
2. Con `200`, guarda de forma persistente el nombre del device, la activación vigente con su `ends_at` y la lista de
   números de aviso.
3. Cuando llega `RELOAD_ANTI_THEFT`, el locator consulta de nuevo y, tras un `200`, confirma el comando con un ack
   `ok`.
4. Tras reiniciar el locator o el device, lo guardado sigue ahí.

## Flujos alternativos

- **A1. Volver a tener datos tras un fallo de consulta** (paso 1): el locator consulta otra vez.

## Flujos de error

- **E1. La consulta falla** (paso 3): el ack del comando es `error`; lo guardado no cambia.

## Postcondiciones

- El locator puede avisar sin datos con lo último guardado.

## Requisitos cubiertos

FR-ANTIALERT-027, FR-ANTIALERT-036, FR-ANTIALERT-037.
