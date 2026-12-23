# UC-CALLPOLICY-001: El device consulta su política de llamadas

Especificación: `docs/specifications/call-policy/functional.md`.

## Actor

Device (a través del locator), identificado por su huella (ADR 0003).

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta con una huella vigente.
- El device tiene una política guardada o no tiene ninguna.

## Flujo principal

1. El device envía `GET /policies/{device}/call` en el device API con su cabecera de huella.
2. El server comprueba la identidad: la huella corresponde al `{device}` y no está revocada.
3. El server lee la política guardada del device.
4. El server responde `200 OK` con `{"mode": ..., "allowed_numbers": [...], "default_region": ...}`, con los números
   permitidos en el orden en que se guardaron.

## Flujos alternativos

- **A1. Sin política guardada** (paso 3): el server responde `200 OK` con la política por defecto
  `{"mode": "OFF", "allowed_numbers": [], "default_region": "ES"}`.
- **A2. Aislamiento** (paso 3): la política devuelta es solo la del `{device}`; la de otros devices no influye.

## Flujos de error

- **E1. Identidad no válida** (paso 2): sin cabecera, huella desconocida, huella de otro device, `{device}` inexistente
  o device revocado. Responde `401 Unauthorized`, idéntico en los cinco casos e idéntico al de
  `POST /telemetry/{device}`.
- **E2. Listener equivocado** (paso 1): `GET /policies/{device}/call` llega al panel. Responde `404 Not Found` o
  `405 Method Not Allowed` y no devuelve ninguna política.
- **E3. Fallo de la base de datos** (paso 3): responde `503 Service Unavailable`.

## Postcondiciones

- Éxito: el device conoce su política vigente; el último contacto del device no cambia.
- Error: no se ha devuelto ninguna política.

## Requisitos cubiertos

FR-CALLPOLICY-001, FR-CALLPOLICY-002, FR-CALLPOLICY-003, FR-CALLPOLICY-005, FR-CALLPOLICY-016,
FR-CALLPOLICY-017.
