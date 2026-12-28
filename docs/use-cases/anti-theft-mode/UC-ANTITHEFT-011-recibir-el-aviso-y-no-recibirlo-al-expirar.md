# UC-ANTITHEFT-011: Recibir el aviso del modo antirrobo y no recibirlo al expirar

Especificación: `docs/specifications/anti-theft-mode/functional.md` (sección «Aviso al device», #146). Equivalente a
UC-CALLPOLICY-003.

## Actor

Device, a través del locator, identificado por la huella que reenvía el edge.

## Precondiciones

- El server está en marcha con sus dos listeners y el device está dado de alta.
- Existe un `ANTI_THEFT_CHANGED` para el device (UC-ANTITHEFT-010).

## Flujo principal

1. Con la conexión de comandos abierta, el server envía el comando por ella en menos de 1 segundo y lo pasa a `sent`
   (FR-ANTITHEFT-048, FR-WS-008).
2. El locator consulta `GET /anti-theft-status/{device}` (UC-ANTITHEFT-006) y confirma el comando con un ack por la
   conexión (FR-COMMAND-015 a FR-COMMAND-019).
3. El comando pasa a `ok` (o `error` si el locator no pudo consultar).

## Flujos alternativos

- **A1. Sin conexión abierta**: el comando queda `pending`. Se entrega al abrir la conexión (FR-WS-007) o en
  `GET /commands/{device}` (FR-COMMAND-010), y se confirma con un ack por la conexión o por HTTP (FR-ANTITHEFT-048).
- **A2. Contenido mínimo**: el comando tiene los cuatro campos de cualquier comando y ninguno más
  (FR-ANTITHEFT-048).

## Flujos de error

- **E1. Expiración**: cuando la activación expira al llegar su fin (UC-ANTITHEFT-004), también la registrada al arrancar
  el server, no se crea ningún comando; el locator sale por su reloj (FR-ANTITHEFT-047, FR-ATTRACK-002).
- **E2. Consultas que no avisan**: las consultas del panel y la consulta del device no crean comandos
  (FR-ANTITHEFT-047).

## Postcondiciones

- El device tiene el aviso entregado y su estado de ack, o espera en `pending` hasta que abra la conexión o consulte.

## Requisitos cubiertos

FR-ANTITHEFT-047, FR-ANTITHEFT-048.
