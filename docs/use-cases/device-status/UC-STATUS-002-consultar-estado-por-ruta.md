# UC-STATUS-002: Consultar el estado de un device por ruta

Especificación: `docs/specifications/device-status/functional.md`.

## Actor

Persona del panel, a través de su navegador (la página del mapa hace la petición por ella, o la abre directamente).

## Precondiciones

- El server está en marcha con el panel (puerto 8081) y el device API (puerto 8080).
- Los devices de ejemplo `dev-ejemplo-1` y `dev-ejemplo-2` están dados de alta.
- El server aceptó la última petición de telemetría de `dev-ejemplo-1` en `1700000300000` y su muestra con el
  `ts` más alto es `1700000000000`: batería 72, sin cargar, red `mobile` con señal -90.

## Flujo principal

1. El navegador pide `GET /status/dev-ejemplo-1` al panel.
2. El server responde `200 OK` con exactamente estos campos y valores:

   ```json
   {
     "last_contact": 1700000300000,
     "sample": {
       "ts": 1700000000000,
       "battery": { "level": 72, "charging": false },
       "network": { "type": "mobile", "signal": -90 }
     }
   }
   ```

3. La respuesta solo contiene datos de `dev-ejemplo-1`, nunca de `dev-ejemplo-2`.
4. Ningún fix, muestra, device ni último contacto cambia.

## Flujos alternativos

- **A1. Device que nunca ha reportado**: `GET /status/dev-ejemplo-2` responde `200 OK` con
  `{"last_contact": null, "sample": null}`.
- **A2. Device que solo envió fixes**: la respuesta trae su `last_contact` y `"sample": null`.
- **A3. Muestra sin señal**: la última muestra no trajo `signal`; `network` solo contiene `type`.
- **A4. Varias muestras con el mismo `ts`**: `sample` es la última que guardó el server; una muestra reenviada con
  un `id` ya recibido no cuenta como nueva.
- **A5. Device revocado**: un device dado de alta y revocado responde igual que uno con huella, con sus datos.
- **A6. Petición con cabecera de huella**: la petición al panel lleva la cabecera de huella con un valor de ejemplo;
  la respuesta es la misma que sin ella.

## Flujos de error

- **E1. Device inexistente**: `GET /status/dev-no-existe` responde `404 Not Found`.
- **E2. Base de datos caída**: la base de datos falla; la ruta responde `503 Service Unavailable`.
- **E3. Ruta pedida en el device API**: `GET /status/dev-ejemplo-1` en el puerto 8080 responde `404 Not Found`,
  con o sin cabecera de huella.

## Postcondiciones

- El navegador tiene el último contacto y la última muestra del device, o sabe que no existen.
- Ningún dato del server cambia.

## Requisitos cubiertos

FR-STATUS-001, FR-STATUS-002, FR-STATUS-003, FR-STATUS-004, FR-STATUS-005, FR-STATUS-006, FR-STATUS-007,
FR-STATUS-008, FR-STATUS-022.
