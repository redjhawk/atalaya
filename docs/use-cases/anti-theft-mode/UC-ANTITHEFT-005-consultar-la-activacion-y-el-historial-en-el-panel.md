# UC-ANTITHEFT-005: Consultar la activación vigente y el historial en el panel

Especificación: `docs/specifications/anti-theft-mode/functional.md`.

## Actor

Persona del panel, tras el login interactivo del edge.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta.

## Flujo principal

1. La persona pide `GET /anti-theft/{device}` en el panel.
2. El server comprueba que el device existe.
3. El server responde `200 OK` con `{"activation": <activación vigente>}`, o `{"activation": null}` si no hay ninguna
   vigente.
4. La persona pide `GET /anti-theft/{device}/history`.
5. El server responde `200 OK` con `{"activations": [...]}`: todas las del device, vigente y cerradas, de la más
   reciente a la más antigua por `started_at`, cada una con todos sus eventos en orden.

## Flujos alternativos

- **A1. Device sin activaciones**: `{"activation": null}` y `{"activations": []}`.
- **A2. Coherencia**: tras activar, renovar o desactivar, la activación en `history` (y en `GET /anti-theft/{device}`
  si es vigente) es igual a la devuelta por esa acción.
- **A3. Cabecera de huella** (pasos 1 y 4): no se tiene en cuenta; las consultas no cambian nada.
- **A4. Fin ya pasado sin registrar** (paso 3): no se muestra como vigente.

## Flujos de error

- **E1. Device inexistente** (paso 2): `404 Not Found`.
- **E2. Listener equivocado**: llega al device API; `404 Not Found` con o sin huella.
- **E3. Fallo de la base de datos**: `503 Service Unavailable`.

## Postcondiciones

- Nada ha cambiado.

## Requisitos cubiertos

FR-ANTITHEFT-014, FR-ANTITHEFT-015, FR-ANTITHEFT-016, FR-ANTITHEFT-021, FR-ANTITHEFT-024, FR-ANTITHEFT-026.
