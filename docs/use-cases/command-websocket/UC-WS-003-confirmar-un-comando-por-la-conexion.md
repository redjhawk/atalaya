# UC-WS-003: El device confirma un comando por la conexión

Especificación: `docs/specifications/command-websocket/functional.md`. Variante de UC-COMMAND-003 por
la conexión de comandos.

## Actor

Device, a través del locator, con la conexión de comandos abierta.

## Precondiciones

- El server está en marcha con sus dos listeners: device API y panel.
- El device está dado de alta, no está revocado y tiene la conexión de comandos abierta (UC-WS-001).
- El device ha recibido un comando, por la conexión o por `GET /commands/{device}`: el comando está en
  `sent`.

## Flujo principal

1. El device envía por la conexión un mensaje de texto con el ack, con el mismo cuerpo que
   `POST /commands/{device}/ack`: `{"id": 7, "status": "ok"}` (o `"error"`).
2. El server comprueba de nuevo que la huella registrada del device es la de la apertura y que el
   device no está revocado.
3. El server valida el ack con las mismas reglas que el ack por HTTP.
4. El comando es de ese device y está en `sent`: el server lo pasa al estado indicado.
5. El server no envía nada en respuesta; la conexión sigue abierta.

## Flujos alternativos

- **A1. Ack repetido** (paso 4): el comando ya está en ese mismo estado final. No cambia nada y la
  conexión sigue abierta.
- **A2. Ack por HTTP de un comando enviado por la conexión**: el device confirma por
  `POST /commands/{device}/ack` (UC-COMMAND-003) un comando que recibió por la conexión; el efecto es
  el mismo.

## Flujos de error

- **E1. Ack que el HTTP rechazaría** (pasos 3 y 4): cuerpo inválido, comando inexistente o de otro
  device, comando en `pending`, o estado distinto del estado final que ya tiene. Ningún comando
  cambia, la conexión sigue abierta y el server no envía nada.
- **E2. Otro mensaje** (paso 1): texto que no es un ack o un mensaje binario. Se ignora: ningún comando
  cambia y la conexión sigue abierta.
- **E3. Device revocado o huella cambiada** (paso 2): el server cierra la conexión sin aplicar el ack;
  el comando no cambia.

## Postcondiciones

- Éxito: el comando está en el estado final del ack (`ok` o `error`). El último contacto del device no
  cambia.
- Error: ningún comando ha cambiado de estado.

## Requisitos cubiertos

FR-WS-006, FR-WS-014, FR-WS-015, FR-WS-016, FR-WS-017, FR-WS-018, FR-WS-026.
