# UC-LOCK-003: El device obtiene sus franjas

Especificación: `docs/specifications/lock-schedules/functional.md`.

## Actor

Device, a través del locator, identificado por la huella que reenvía el edge (ADR 0003).

## Precondiciones

- El device está dado de alta con una huella vigente.

## Flujo principal

1. El device pide `GET /lock-schedules/{device}` en el device API, con su cabecera de huella.
2. El server comprueba que la huella es exactamente la registrada para el `{device}` de la ruta.
3. El server responde `200 OK` con el mismo conjunto que daría `GET /policies/{device}/lock-schedules` en ese momento.

## Flujos alternativos

- **A1. Tras `RELOAD_LOCK_SCHEDULES`** (paso 1): el device recibe el aviso de que sus franjas cambiaron y las vuelve
  a pedir (UC-LOCK-006).

## Flujos de error

- **E1. Sin identidad válida** (paso 2): sin cabecera, con una huella desconocida, con la huella de otro device, a un
  `{device}` inexistente o a un device revocado, responde `401 Unauthorized`; la respuesta es idéntica en los cinco
  casos e idéntica a la de `POST /telemetry/{device}`.
- **E2. Listener equivocado** (paso 1): la petición llega al panel. Responde `404 Not Found`, con o sin cabecera.

## Postcondiciones

- Éxito: el device tiene las franjas de su propio `{device}`, nunca las de otro. El último contacto no cambia.

## Requisitos cubiertos

FR-LOCK-010, FR-LOCK-011, FR-LOCK-012, FR-LOCK-022.
