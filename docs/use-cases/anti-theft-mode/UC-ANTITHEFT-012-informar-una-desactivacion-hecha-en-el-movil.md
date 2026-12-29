# UC-ANTITHEFT-012: Informar una desactivación hecha en el móvil

Especificación: `docs/specifications/anti-theft-mode/functional.md` (sección «Informes del device», #228, parte de #140).
Cambio sensible: requiere revisión humana. El server nunca recibe ni comprueba la credencial: la comprueba Android en el
móvil (siguiente use case de #140).

## Actor

Device, a través del locator, con su huella. En las pruebas, un device simulado.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta con su huella y tiene una activación (con su `id`, que ve en
  `GET /anti-theft-alerts/{device}`) con `started_at` 9:30 y `ends_at` posterior a las 10:00.
- La persona superó la credencial en el móvil a las 10:00, hora del device.

## Flujo principal

1. El device pide `POST /anti-theft-status/{device}/deactivate` en el device API, con su huella y el cuerpo
   `{"activation_id": <id>, "at": <10:00 en ms>}`.
2. El server comprueba la identidad y el cuerpo, y que `activation_id` es una activación de ese device.
3. El server ajusta la hora del informe: la deja igual porque está entre `started_at` y la hora de recepción
   (FR-ANTITHEFT-057).
4. La hora es anterior al límite de la activación (su `ends_at`, al ser vigente): el server añade un evento
   `DEACTIVATED` de `device` a las 10:00 y la cierra: `ended_at` 10:00, `end_reason` `DEACTIVATED`, `ended_by`
   `device`; `ends_at` no cambia (FR-ANTITHEFT-058).
5. El server responde `200 OK` con `{"active": false, "ends_at": null}` (FR-ANTITHEFT-053).
6. El informe llega a las 10:00 o más tarde (p. ej. tras estar sin datos): cuenta la hora del móvil, no la de llegada.

## Flujos alternativos

- **A1. Hora anterior a la activación**: el `at` es anterior a `started_at`; se registra con `started_at`, así que el
  `ended_at` nunca queda antes del inicio (FR-ANTITHEFT-057).
- **A2. Hora futura**: el `at` es posterior a la recepción; se registra con la hora de recepción. Ningún `ended_at`
  supera la recepción ni el `ends_at` (FR-ANTITHEFT-057).
- **A3. Repetir el informe**: el segundo informe tiene la hora del cierre; `200` con el mismo estado, sin evento
  nuevo ni comando (FR-ANTITHEFT-059, FR-ANTITHEFT-061).
- **A4. Otra desactivación anterior de la misma activación**: se aplica y pasa a ser el cierre; la anterior sigue en
  `events` (FR-ANTITHEFT-061).
- **A5. La activación ya no es vigente**: el informe se aplica igual si su hora es anterior al cierre
  (véase UC-ANTITHEFT-013).
- **A6. Informe de una activación anterior**: si el device ya tiene otra activación vigente, el informe solo cambia la
  de su `activation_id`; la respuesta dice `active` `true` con el fin de la nueva (FR-ANTITHEFT-060).

## Flujos de error

Véase UC-ANTITHEFT-015.

## Postcondiciones

- La activación referida queda cerrada a la hora ajustada, con `ended_by` `device`, y el device ve `active` `false`
  salvo que tenga otra vigente.
- El panel ve el cierre en `history`; renovar y desactivar desde el panel responden `409` si no hay otra vigente
  (FR-ANTITHEFT-065).
- El último contacto del device no cambia (FR-ANTITHEFT-066).

## Requisitos cubiertos

FR-ANTITHEFT-052, FR-ANTITHEFT-053, FR-ANTITHEFT-057, FR-ANTITHEFT-058, FR-ANTITHEFT-059, FR-ANTITHEFT-060,
FR-ANTITHEFT-061, FR-ANTITHEFT-065, FR-ANTITHEFT-066.
