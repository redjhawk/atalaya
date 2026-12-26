# UC-ANTITHEFT-006: Consultar el estado del modo antirrobo desde el device

Especificación: `docs/specifications/anti-theft-mode/functional.md`. Decisión de identidad: `docs/adr/0003-device-mtls-behind-cloudflare.md`.

## Actor

Device, a través del locator, identificado por la huella que reenvía el edge.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta con su huella.

## Flujo principal

1. El device pide `GET /anti-theft-status/{device}` en el device API con su huella.
2. El server comprueba que la huella es exactamente la registrada para el `{device}` de la ruta.
3. El server responde `200 OK` con `{"active": true, "ends_at": <fin>}` si hay una activación vigente (el mismo
   `ends_at` que ve el panel en ese momento), o `{"active": false, "ends_at": null}` si no.

## Flujos alternativos

- **A1. Tras una renovación**: el device ve el nuevo `ends_at`.
- **A2. Tras una desactivación o desde el fin sin renovar**: el device ve `active` `false`.
- **A3. Contenido mínimo**: el objeto tiene exactamente `active` y `ends_at`; no recibe eventos, `by` ni activaciones
  cerradas, y nunca el estado de otro device.
- **A4. Último contacto**: la consulta no lo cambia.

## Flujos de error

- **E1. Identidad incorrecta** (paso 2): sin cabecera de huella, con una huella que no es la de ningún device, con la
  de otro device, a un `{device}` que no existe o a un device revocado: `401 Unauthorized`, idéntico en los cinco casos
  e idéntico al de `POST /telemetry/{device}`.
- **E2. Listener equivocado** (paso 1): llega al panel; `404 Not Found` con o sin cabecera de huella.
- **E3. Fallo de la base de datos**: `503 Service Unavailable`.

## Postcondiciones

- Nada ha cambiado.

## Requisitos cubiertos

FR-ANTITHEFT-017, FR-ANTITHEFT-018, FR-ANTITHEFT-019, FR-ANTITHEFT-020, FR-ANTITHEFT-024, FR-ANTITHEFT-027.
