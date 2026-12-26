# UC-ANTITHEFT-003: Desactivar el modo antirrobo de un device

Especificación: `docs/specifications/anti-theft-mode/functional.md`. Cambio sensible (adyacente al SOS): requiere revisión humana.

## Actor

Persona del panel, tras el login interactivo del edge.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta y tiene una activación vigente.

## Flujo principal

1. La persona pide `POST /anti-theft/{device}/deactivate` en el panel.
2. El server comprueba que el device existe y tiene una activación vigente.
3. El server cierra la activación: `ended_at` la hora de la petición, `end_reason` `DEACTIVATED`, y añade un evento
   `DEACTIVATED` de `panel` con esa hora. El `ends_at` no cambia.
4. El server responde `200 OK` con la activación cerrada.

## Flujos alternativos

- **A1. Activar después** (UC-ANTITHEFT-001 A2): crea una activación nueva; la cerrada no se reabre.
- **A2. Cierre único**: una activación tiene como mucho un evento de cierre y ninguno después de él.
- **A3. Cuerpo o cabecera de huella** (paso 1): se ignoran.

## Flujos de error

- **E1. Sin activación vigente** (paso 2): `409 Conflict` con un texto que dice que no hay activación vigente; no crea
  ni cambia nada.
- **E2. Device inexistente** (paso 2): `404 Not Found`; no crea nada.
- **E3. Listener equivocado** (paso 1): llega al device API; `404 Not Found` con o sin huella; no cambia nada.
- **E4. Fallo de la base de datos** (pasos 2 y 3): `503 Service Unavailable`; nunca un cierre sin su evento, ni al
  revés.

## Postcondiciones

- Éxito: el device no tiene activación vigente; el device ve `active` `false` (UC-ANTITHEFT-006).
- Error: nada se ha creado ni cambiado.

## Requisitos cubiertos

FR-ANTITHEFT-007, FR-ANTITHEFT-008, FR-ANTITHEFT-013, FR-ANTITHEFT-021, FR-ANTITHEFT-023, FR-ANTITHEFT-024,
FR-ANTITHEFT-026.
