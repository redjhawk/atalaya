# UC-LOCKPANEL-007: Consultar el último comando de bloqueo en `lock-state`

Especificación: `docs/specifications/lock-panel/functional.md`.

## Actor

Persona del panel (a través de la página de bloqueo o de la API del panel). El device interviene con su ack.

## Precondiciones

- El device está dado de alta.

## Flujo principal

1. Un `LOCK` o `UNLOCK` del device pasa de `pending` a `sent` y el device lo confirma con un ack `ok` o `error` (por
   HTTP o por la conexión de comandos).
2. El server pasa el comando de `sent` a `ok` o `error` y guarda la hora del server de ese instante como hora del ack.
3. La persona pide `GET /policies/{device}/lock-state`.
4. El server responde, además de `state`, `origin`, `since` y `desired`, `last_command` con exactamente `id`, `type`,
   `reason`, `status`, `created_at` y `acked_at` del `LOCK`/`UNLOCK` más reciente por `created_at` y, a igualdad, por
   `id`, sea cual sea su `reason` y su estado. Los tiempos son milisegundos Unix, reloj del server.

## Flujos alternativos

- **A1. Comando sin ack** (paso 4): con `status` `pending` o `sent`, `acked_at` es `null`.
- **A2. Sin comandos** (paso 4): device recién dado de alta, o dado de alta otra vez tras suprimirlo: `last_command` es
  `null`.
- **A3. Otros comandos** (paso 4): `REQUEST_LOCATION` y `RELOAD_LOCK_SCHEDULES` nunca son el último comando de bloqueo;
  un comando anulado no existe y no cuenta.
- **A4. Confirmado antes de guardar la hora** (paso 4): `acked_at` `null` aunque `status` sea `ok` o `error`.

## Flujos de error

- **E1. Ack repetido o rechazado** (paso 2): no cambia la hora del ack guardada.
- **E2. Device inexistente** y fallos: como en UC-LOCK-008.

## Postcondiciones

- La consulta no modifica nada; la hora del ack solo se guarda en el paso 2.

## Requisitos cubiertos

FR-LOCKPANEL-027, FR-LOCKPANEL-028, FR-LOCKPANEL-029, FR-LOCKPANEL-030.
