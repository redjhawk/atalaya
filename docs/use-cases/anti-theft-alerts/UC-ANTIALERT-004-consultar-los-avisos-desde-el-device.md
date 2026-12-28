# UC-ANTIALERT-004: El device consulta sus avisos

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Device (a través del locator), identificado por la huella de su certificado en el device API.

## Precondiciones

- El device está dado de alta y su huella es válida.

## Flujo principal

1. El device pide `GET /anti-theft-alerts/{device}` con su huella.
2. El server responde `200 OK` con `device_name`, `activation_id`, `active`, `ends_at`, `numbers` y `pending`.
3. `pending` lista, por `at`, los eventos con al menos un destinatario para los que el device todavía no ha enviado
   ningún resultado aceptado, cada uno con `activation_id`, `type` y `at`.

## Flujos alternativos

- **A1. Sin activación vigente** (paso 2): `activation_id` `null`, `active` `false` y `ends_at` `null`, como
  `GET /anti-theft-status/{device}`.
- **A2. Evento sin destinatarios** (paso 3): nunca está en `pending`.
- **A3. Tras el primer resultado** (paso 3): el evento deja de estar en `pending`.

## Flujos de error

- **E1. Sin cabecera de huella o con huella no válida**: `401 Unauthorized`, igual que `POST /telemetry/{device}`.
- **E2. Listener equivocado**: en el panel la ruta da `404` (UC-ANTIALERT-006).

## Postcondiciones

- Nada ha cambiado, tampoco el último contacto.

## Requisitos cubiertos

FR-ANTIALERT-029, FR-ANTIALERT-030, FR-ANTIALERT-031.
