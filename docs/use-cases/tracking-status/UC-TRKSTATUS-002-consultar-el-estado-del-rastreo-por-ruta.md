# UC-TRKSTATUS-002: Consultar el estado del rastreo por `GET /status/{device}`

Especificación: `docs/specifications/tracking-status/functional.md` (issue #86; ruta:
`docs/specifications/device-status/functional.md`).

## Actor

Persona del panel, a través de su navegador (la página del mapa hace la petición por ella, o la abre directamente).

## Precondiciones

- El server está en marcha con el panel (puerto 8081).
- El device de ejemplo `dev-ejemplo-1` está dado de alta.
- La última muestra de `dev-ejemplo-1` (definición de `FR-STATUS`) es `sample-0003` de UC-TRKSTATUS-001: `ts`
  `1700000900000`, batería 12 sin cargar, red `mobile` sin señal y `"tracking": { "state": "reduced" }`. El último
  contacto es `1700000960000`.

## Flujo principal

1. El navegador pide `GET /status/dev-ejemplo-1` al panel.
2. El server responde `200 OK` con:

   ```json
   {
     "last_contact": 1700000960000,
     "sample": {
       "ts": 1700000900000,
       "battery": { "level": 12, "charging": false },
       "network": { "type": "mobile" },
       "tracking": { "state": "reduced" }
     }
   }
   ```

   `sample.tracking` trae exactamente los campos y valores que envió el device; el resto de la respuesta es la de
   UC-STATUS-002 (FR-TRKSTATUS-005).
3. Ningún dato del server cambia.

## Flujos alternativos

- **A1. Quieto**: la última muestra trajo `"tracking": { "state": "still", "since": 1700000300000 }`. `sample.tracking`
  es exactamente ese objeto, con `state` y `since` (FR-TRKSTATUS-005).
- **A2. En movimiento o sin permiso**: la última muestra trajo `moving` o `no_permission`. `sample.tracking` solo trae
  `state` con ese valor, sin `since` (FR-TRKSTATUS-005).
- **A3. Última muestra sin estado** (locator antiguo): `sample` no tiene el campo `tracking`; el resto es igual
  (FR-TRKSTATUS-005).
- **A4. Una muestra anterior trajo estado y la última no**: una muestra anterior trajo `reduced` y la última, más
  reciente, no trae `tracking`. `sample` no tiene el campo `tracking`: el estado de la muestra anterior no se usa
  (FR-TRKSTATUS-006).
- **A5. Sin muestra o sin contacto**: el device solo envió fixes o nunca reportó. `sample` es `null`, como en
  UC-STATUS-002 A1 y A2.

## Flujos de error

- **E1. Device inexistente, base de datos caída o ruta pedida en el device API**: igual que UC-STATUS-002 E1 a E3
  (`404`, `503`, `404`).

## Postcondiciones

- El navegador tiene el estado del rastreo de la última muestra del device, o sabe que esa muestra no lo trajo.
- Ningún dato del server cambia.

## Requisitos cubiertos

FR-TRKSTATUS-005, FR-TRKSTATUS-006.
