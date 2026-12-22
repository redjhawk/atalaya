# UC-LOCK-002: Rechazar un conjunto de franjas inválido

Especificación: `docs/specifications/lock-schedules/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- El device está dado de alta y tiene un conjunto de franjas guardado (puede ser vacío).

## Flujo principal

1. La persona envía `PUT /policies/{device}/lock-schedules` con un cuerpo inválido, p. ej. una franja de `22:00` a
   `22:00` o con el día `monday`.
2. El server valida el cuerpo: JSON, hasta 64 KiB, objeto con la lista `schedules`, hasta 50 franjas, y por franja
   `days` (no vacío, valores `mon`…`sun`, sin repetidos), `start` y `end` (`HH:MM`, de `00:00` a `23:59`, distintos) y
   `enabled` booleano.
3. El server responde `400 Bad Request` con un texto que nombra el primer problema encontrado.
4. No guarda ninguna franja, tampoco las válidas del mismo cuerpo; no crea ningún comando ni termina la orden manual
   en vigor.

## Flujos alternativos

- **A1. Varios problemas** (paso 2): se nombra el primero encontrado; el resultado es el mismo.
- **A2. Valores fuera de formato** (paso 2): `"7:00"`, `"24:00"`, `"22:60"`, `"22:00:00"`, `2200`, `"MON"`, `1`,
  `"true"` para `enabled`: todos dan `400`.

## Flujos de error

- **E1. Device inexistente** (paso 2): responde `404 Not Found`, que tiene prioridad sobre el cuerpo inválido.

## Postcondiciones

- El conjunto anterior sigue entero; no hay comandos nuevos (tampoco `RELOAD_LOCK_SCHEDULES`) ni cambia la orden manual.

## Requisitos cubiertos

FR-LOCK-005, FR-LOCK-006, FR-LOCK-007, FR-LOCK-054.
