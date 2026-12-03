# UC-TRKSTATUS-003: Ver el estado del rastreo en el mapa

Especificación: `docs/specifications/tracking-status/functional.md` (issue #86; bloque de estado:
`docs/specifications/device-status/functional.md`).

## Actor

Persona del panel, en un navegador, tras el login interactivo del edge.

## Precondiciones

- El server está en marcha con el panel (puerto 8081) accesible.
- El device de ejemplo `dev-ejemplo-1` está dado de alta.
- Su última muestra trae `"tracking": { "state": "still", "since": <ms> }`, donde `<ms>` es las 10:05 en la zona horaria
  del navegador.

## Flujo principal

1. La persona del panel abre la página del mapa de `dev-ejemplo-1` (`GET /map/dev-ejemplo-1`).
2. La página carga el estado del device (UC-TRKSTATUS-002) como en UC-STATUS-001.
3. Junto a la batería y la red, el bloque de estado muestra la línea «Rastreo: parado desde 10:05», con `since` en la
   hora local del navegador, horas de 00 a 23 y minutos con dos cifras (FR-TRKSTATUS-007).
4. La persona cambia el día seleccionado en el mapa. La traza cambia; la línea «Rastreo» sigue igual
   (FR-TRKSTATUS-009).

## Flujos alternativos

- **A1. En movimiento**: la última muestra trae `moving`; la línea dice «Rastreo: en movimiento» (FR-TRKSTATUS-007).
- **A2. Rastreo reducido**: la última muestra trae `reduced`; la línea dice «Rastreo: reducido (batería baja)»
  (FR-TRKSTATUS-007).
- **A3. Sin permiso de ubicación**: la última muestra trae `no_permission`; la línea dice «Rastreo: sin permiso de
  ubicación» (FR-TRKSTATUS-007).
- **A4. Hora de una cifra**: `since` es las 09:30 hora local; la línea dice «Rastreo: parado desde 09:30»
  (FR-TRKSTATUS-007).
- **A5. Locator antiguo**: la última muestra no trae `tracking`, aunque una anterior sí lo trajera. El bloque muestra
  batería, red y última vez visto, y ninguna línea «Rastreo» (FR-TRKSTATUS-008).
- **A6. Sin muestra o nunca ha reportado**: el bloque muestra los mensajes de UC-STATUS-001 A7 y A8, sin línea
  «Rastreo» (FR-TRKSTATUS-008).
- **A7. Cambia el estado con la página abierta**: el device envía una muestra con otro estado. La línea no cambia hasta
  que la persona recarga la página (FR-TRKSTATUS-009).
- **A8. Mientras carga**: el bloque indica que se está cargando y no muestra línea «Rastreo» (FR-TRKSTATUS-008).

## Flujos de error

- **E1. Falla la carga del estado**: el bloque muestra el mensaje de error de UC-STATUS-001 E1 y ninguna línea
  «Rastreo» (FR-TRKSTATUS-008).

## Postcondiciones

- La persona del panel sabe si el device está en movimiento, quieto y desde cuándo, en rastreo reducido o sin permiso de
  ubicación, según su última muestra, o no ve línea si esa muestra no lo informó.
- Ningún dato del server cambia.

## Requisitos cubiertos

FR-TRKSTATUS-007, FR-TRKSTATUS-008, FR-TRKSTATUS-009.
