# UC-DELETE-004 Rechazar al device suprimido

Especificación: `docs/specifications/device-deletion/functional.md`.

## Actor

Device, a través del locator. Operador, que comprueba el efecto.

## Precondiciones

- `phone-1` tiene una conexión de comandos abierta.
- El operador lo suprime (UC-DELETE-001).

## Flujo principal

1. El server completa la supresión y cierra la conexión de comandos abierta de `phone-1`.
2. El device envía `POST /telemetry/phone-1` con su huella anterior.
3. El server lo rechaza igual que a un device sin alta (UC-TELEMETRY-001) y no guarda nada.
4. Lo mismo ocurre con `GET /commands/phone-1`, `POST /commands/phone-1/ack` y con una nueva conexión de comandos,
   con la huella anterior o con cualquier otra.
5. En el panel, `GET /status/phone-1`, `GET /locations/phone-1`, sus paradas y `POST /locations/phone-1/refresh`
   responden `404`, y `/map/phone-1` muestra el mensaje de device inexistente.

## Flujos alternativos

- **A1 Sin conexión abierta**: no hay nada que cerrar.

## Flujos de error

- **E1 Certificado aún válido en Cloudflare**: el edge sigue aceptando el certificado, pero el server lo rechaza. El
  operador lo revoca allí a mano con `docs/OPERATIONS.md`.

## Postcondiciones

- Ninguna petición del device se acepta ni guarda datos. Sus datos no existen.

## Requisitos cubiertos

FR-DELETE-016, FR-DELETE-017, FR-DELETE-018.
