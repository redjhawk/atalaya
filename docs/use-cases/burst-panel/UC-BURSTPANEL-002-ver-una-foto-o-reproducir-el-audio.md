# UC-BURSTPANEL-002: Ver una foto o reproducir el audio de una ráfaga

Especificación: `docs/specifications/burst-panel/functional.md`.

## Actor

Persona del panel, tras el login interactivo del edge.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device tiene una ráfaga registrada (UC-BURST-001) con al menos un archivo subido (UC-BURST-002). Los archivos de
  ejemplo son bytes de relleno.

## Flujo principal

1. La persona del panel (o la página de capturas, UC-BURSTPANEL-004) envía
   `GET /anti-theft/{device}/bursts/{burst}/{file}` en el panel, con `{file}` `front_photo`, `back_photo` o `audio`.
2. El server comprueba que el device existe. La cabecera de huella no se tiene en cuenta.
3. El server comprueba que la ráfaga está registrada para ese device, que `{file}` es uno de los tres nombres y que la
   ráfaga ya recibió ese archivo.
4. El server responde `200 OK` con exactamente los bytes guardados (los de la primera subida), con `Content-Type`
   `image/jpeg` (fotos) o `audio/mp4` (audio), `Cache-Control: no-store` y `X-Content-Type-Options: nosniff`.

## Flujos alternativos

- **A1. Device revocado** (paso 2): se sirve igual que el de un device con huella.

## Flujos de error

- **E1. Device inexistente** (paso 2): `404 Not Found`.
- **E2. Ráfaga no registrada, ajena o archivo no recibido** (paso 3): `404 Not Found`, con la misma respuesta en los
  tres casos y si `{file}` no es uno de los tres nombres. La ráfaga de otro device con el mismo ID cuenta como no
  registrada.
- **E3. Fallo de la base de datos** (pasos 2 y 3): `503 Service Unavailable`.

## Postcondiciones

- Nada cambia en el server.

## Requisitos cubiertos

FR-BURSTPANEL-006, FR-BURSTPANEL-007, FR-BURSTPANEL-008, FR-BURSTPANEL-009, FR-BURSTPANEL-010.
