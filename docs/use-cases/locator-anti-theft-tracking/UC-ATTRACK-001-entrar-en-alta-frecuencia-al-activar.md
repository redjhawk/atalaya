# UC-ATTRACK-001: Entrar en rastreo de alta frecuencia al activar el modo antirrobo

Especificación: `docs/specifications/locator-anti-theft-tracking/functional.md` (issue #146, parte de #122). Aviso del
server: UC-ANTITHEFT-008 y UC-ANTITHEFT-009.

## Actor

Persona del panel (activa el modo). Locator, sin intervención de nadie más.

## Precondiciones

- El locator tiene permiso de ubicación y está en rastreo normal, en movimiento, con la conexión de comandos abierta.
- La batería está en 72 % sin cargar y hay red.
- No hay activación conocida.

## Flujo principal

1. La persona del panel activa el modo antirrobo del device (UC-ANTITHEFT-001). El server crea `ANTI_THEFT_CHANGED` y lo
   envía por la conexión de comandos.
2. El locator recibe el comando y pide `GET /anti-theft-status/{device}` sin esperar (FR-ATTRACK-025).
3. El server responde `200` con `{"active": true, "ends_at": <fin>}` y el `ends_at` es posterior al reloj del locator.
4. El locator guarda el estado conocido y responde con el ack `ok` del `id` del comando por la conexión
   (FR-ATTRACK-026).
5. Sin esperar a ninguna lectura ni cambio de actividad, el locator pasa a rastreo de alta frecuencia: una única
   petición de alta precisión, intervalo de 30 s, 0 m y sin esperar ubicación precisa; la petición anterior termina
   antes o al abrirse esta (FR-ATTRACK-001, FR-ATTRACK-008).
6. Como mucho 1 min después, el locator produce una muestra con `"tracking": { "state": "anti_theft" }` y la envía por
   la cola offline (FR-ATTRACK-030, FR-TRKSTATUS-022).
7. La primera lectura se guarda como punto, entra en la cola y se envía al guardarla; con el device conectado llega al
   server como mucho 60 s después de la activación (FR-ATTRACK-027, FR-ATTRACK-012).
8. La persona del panel ve el punto en el mapa de hoy y el estado «Rastreo: antirrobo» (FR-ATTRACK-013,
   FR-TRKSTATUS-025).

## Flujos alternativos

- **A1. Sin conexión de comandos abierta**: el comando queda `pending` y el locator lo recibe en `GET /commands/{device}`
  o al abrir la conexión; en ambos casos consulta el estado (FR-ATTRACK-025). La cota de 60 s no aplica sin conexión.
- **A2. Aviso repetido**: un `ANTI_THEFT_CHANGED` con el mismo `id` no provoca otra consulta; se responde con el mismo
  ack (FR-ATTRACK-026).
- **A3. `ends_at` ya pasado**: un estado `active` `true` con `ends_at` igual o anterior al reloj del locator no hace
  entrar en alta frecuencia (FR-ATTRACK-005).
- **A4. Batería por debajo del 5 % sin cargar**: no entra en alta frecuencia; sigue UC-ATTRACK-007.

## Flujos de error

- **E1. La consulta falla** (paso 2): sigue UC-ATTRACK-005.

## Postcondiciones

- El locator está en rastreo de alta frecuencia con una única petición de ubicación activa del rastreo.
- La notificación del servicio no ha cambiado (UC-ATTRACK-009).

## Requisitos cubiertos

FR-ATTRACK-001, FR-ATTRACK-005, FR-ATTRACK-008, FR-ATTRACK-012, FR-ATTRACK-013, FR-ATTRACK-025, FR-ATTRACK-026,
FR-ATTRACK-027, FR-ATTRACK-030.
