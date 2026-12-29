# UC-ANTITHEFT-014: Informar un intento de desactivación no superado

Especificación: `docs/specifications/anti-theft-mode/functional.md` (FR-ANTITHEFT-062, FR-ANTITHEFT-063, #228, parte
de #140). Cambio sensible: requiere revisión humana.

## Actor

Device, a través del locator, con su huella. En las pruebas, un device simulado.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta con su huella y tiene una activación vigente.
- Alguien intentó desactivar el modo en el móvil y no superó la credencial de Android (el server no la recibe).

## Flujo principal

1. El device pide `POST /anti-theft-status/{device}/failed-deactivation` con su huella y
   `{"activation_id": <id>, "at": <hora del intento en ms>}`.
2. El server comprueba la identidad, el cuerpo y que la activación es de ese device, y ajusta la hora
   (FR-ANTITHEFT-057).
3. La hora ajustada es anterior al límite: el server añade un evento `DEACTIVATION_FAILED` de `device` con esa hora.
   No cambia `started_at`, `ends_at`, `ended_at`, `end_reason` ni `ended_by` (FR-ANTITHEFT-062).
4. El server responde `200 OK` con `{"active": true, "ends_at": <mismo fin>}`.
5. No crea ningún comando, no tiene destinatarios ni aviso (FR-ANTITHEFT-064). Si el informe llega tarde, cuenta la
   hora del intento.

## Flujos alternativos

- **A1. Repetir el informe**: otro intento de la misma activación con la misma hora no añade nada; `200` con el mismo
  estado (FR-ANTITHEFT-063).
- **A2. Dos intentos con horas distintas**: son dos eventos `DEACTIVATION_FAILED` (FR-ANTITHEFT-063).
- **A3. Hora igual o posterior al límite**: la activación ya estaba cerrada antes del intento; no se registra nada y
  responde `200` (FR-ANTITHEFT-063).
- **A4. Hora imposible**: anterior a `started_at` o futura; se registra con la hora ajustada (FR-ANTITHEFT-057).
- **A5. Activación cerrada, intento anterior al cierre**: se registra el evento sin cambiar el cierre.

## Flujos de error

Véase UC-ANTITHEFT-015.

## Postcondiciones

- El modo sigue como estaba: una activación vigente sigue vigente y el device ve `active` `true` con el mismo fin.
- `history` del panel muestra el `DEACTIVATION_FAILED` con su hora; no aparece en `GET /anti-theft/{device}/alerts` ni
  en `pending` del device (FR-ANTITHEFT-064, FR-ANTITHEFT-065).
- El último contacto del device no cambia (FR-ANTITHEFT-066).

## Requisitos cubiertos

FR-ANTITHEFT-052, FR-ANTITHEFT-053, FR-ANTITHEFT-057, FR-ANTITHEFT-062, FR-ANTITHEFT-063, FR-ANTITHEFT-064,
FR-ANTITHEFT-065, FR-ANTITHEFT-066.
