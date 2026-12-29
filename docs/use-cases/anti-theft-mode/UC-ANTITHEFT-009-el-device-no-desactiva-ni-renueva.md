# UC-ANTITHEFT-009: El device no renueva el modo antirrobo

Especificación: `docs/specifications/anti-theft-mode/functional.md` (FR-ANTITHEFT-026 y FR-ANTITHEFT-040).
> **Cambio (#228):** el device ya no recibe `404` al desactivar: desde #228 informa de las desactivaciones hechas en el
> móvil (FR-ANTITHEFT-034 retirado; véase UC-ANTITHEFT-012). Sigue sin poder renovar. Cambio sensible: requiere
> revisión humana.

## Actor

Device, a través del locator, con su huella.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta con su huella y tiene una activación vigente (activada por el device o por el panel).

## Flujo principal

1. El device pide `POST /anti-theft-status/{device}/renew` en el device API, con su huella.
2. El server responde `404 Not Found`: la ruta no existe.
3. La activación sigue vigente, con el mismo `ends_at` y sin eventos nuevos; `GET /anti-theft-status/{device}` sigue
   dando `active` `true`.

## Flujos alternativos

- **A1. Sin cabecera de huella**: la misma respuesta `404`.
- **A2. Rutas del panel en el device API**: `POST /anti-theft/{device}/activate`, `/renew`, `/deactivate`,
  `GET /anti-theft/{device}` y `history` reciben `404` con o sin huella (FR-ANTITHEFT-026).
- **A3. Desactivar con el panel**: la persona del panel desactiva; el evento `DEACTIVATED` es de `panel`.

## Flujos de error

No hay: el rechazo es el resultado esperado.

## Postcondiciones

- Ninguna activación se ha renovado por una petición del device.
- Ningún evento `RENEWED` tiene `by` `device`; los `DEACTIVATED` de `device` solo los crean los informes de
  UC-ANTITHEFT-012.

## Requisitos cubiertos

FR-ANTITHEFT-026, FR-ANTITHEFT-040.
