# UC-WS-002: Forzar actualización con el device conectado

Especificación: `docs/specifications/command-websocket/functional.md`. Amplía UC-COMMAND-001.

## Actores

- Persona del panel, tras el login interactivo del edge: fuerza la actualización.
- Device, a través del locator: recibe el comando por la conexión de comandos.

## Precondiciones

- El server está en marcha con sus dos listeners: device API y panel.
- El device está dado de alta con una huella de ejemplo, no está revocado y tiene la conexión de
  comandos abierta (UC-WS-001).

## Flujo principal

1. La persona del panel fuerza la actualización del device: `POST /locations/{device}/refresh` en el
   panel.
2. El server crea el comando `REQUEST_LOCATION` en `pending` (`201 Created`), o toma el pendiente que ya
   existe (`200 OK`), como en UC-COMMAND-001.
3. El server comprueba de nuevo que la huella registrada del device es la de la apertura de la conexión
   y que el device no está revocado.
4. El server envía el comando por la conexión, en un mensaje de texto con el objeto JSON del comando y
   `status` `sent`, en menos de 1 segundo desde que se crea. El comando pasa a `sent`.
5. El server responde a la persona del panel con el código de UC-COMMAND-001 (`201` o `200`) y el
   comando con `status` `sent`.
6. El device recibe `REQUEST_LOCATION` por la conexión.

## Flujos alternativos

- **A1. Device no conectado** (paso 3): el device no tiene la conexión abierta. El comando no se envía,
  sigue en `pending` y la respuesta lo devuelve con `status` `pending`, como en UC-COMMAND-001. Se
  enviará en la siguiente conexión (UC-WS-001) o consulta HTTP.
- **A2. La conexión se cierra durante el envío** (paso 4): el envío falla, el comando sigue en
  `pending` y la respuesta lo devuelve con `status` `pending`.
- **A3. Otro device conectado** (paso 4): por la conexión de un device solo se envían sus comandos;
  el comando de este device no llega a la conexión de otro.
- **A4. Comando ya entregado por HTTP**: un comando que el device recibió por `GET /commands/{device}`
  no se envía por la conexión, y uno enviado por la conexión no aparece en una consulta HTTP posterior.

## Flujos de error

- **E1. Device revocado o huella cambiada** (paso 3): el server cierra la conexión sin enviar el
  comando. El comando sigue en `pending` y la respuesta lo devuelve con `status` `pending`.
- **E2. Fallo de la base de datos al enviar** (paso 4): el comando no se envía y sigue en `pending`;
  la respuesta lo devuelve con `status` `pending`.
- **E3. Device inexistente o fallo al crear** (paso 2): responde como en UC-COMMAND-001 (`404` o `503`)
  y no se envía nada.

## Postcondiciones

- Éxito: el device ha recibido el comando una sola vez y el comando está en `sent`.
- Sin envío: el comando está en `pending` y se entregará en la siguiente conexión o consulta HTTP.

## Requisitos cubiertos

FR-WS-006, FR-WS-008, FR-WS-009, FR-WS-010, FR-WS-011, FR-WS-012, FR-WS-013, FR-WS-021, FR-WS-025,
FR-WS-026.
