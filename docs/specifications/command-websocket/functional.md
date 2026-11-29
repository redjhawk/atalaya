# Conexión de comandos por WebSocket

Origen: issue #17 (padre #2). Depende de #16 (cola de comandos,
`docs/specifications/command-queue/functional.md`) y, a través de él, de #12 (alta de devices y
comprobación de huella, `docs/specifications/device-enrolment/functional.md` y
`docs/specifications/telemetry-intake/functional.md`). Ninguno está fusionado en `main` todavía; los
`FR-COMMAND`, `FR-ENROL` y `FR-TELEMETRY` citados son los de esas ramas. Decisión de identidad:
`docs/adr/0003-device-mtls-behind-cloudflare.md`.

## Propósito

El device mantiene abierta una **conexión de comandos**, un WebSocket en `GET /ws/{device}` del device
API, y recibe por ella sus comandos en cuanto existen, sin esperar a consultar por HTTP. Si el device
no está conectado, el comando queda pendiente y se le envía en cuanto se conecta. El device puede
confirmar cada comando con un ack por la misma conexión.

## Actores

- **Device** (a través del locator): abre la conexión de comandos, recibe comandos y envía acks.
- **Persona del panel**: fuerza una actualización (`POST /locations/{device}/refresh`, #16), que crea
  el comando que viaja por la conexión.

## Alcance

- `GET /ws/{device}` en el device API: apertura de la conexión de comandos, autenticada por huella.
- Envío de comandos pendientes por la conexión: al abrirla y al crearse un comando nuevo.
- Ack por la conexión.
- Respuesta de `POST /locations/{device}/refresh` cuando el device está conectado.
- Documentación de la conexión en `server/README.md`.

## Exclusiones

- Reenvío de comandos ya enviados: un comando en `sent` no se vuelve a enviar nunca, tampoco al
  reconectar. Un comando enviado por una conexión que ya estaba muerta sin que el server lo supiera se
  pierde; la persona del panel puede forzar otra actualización.
- Respuesta del server a un ack recibido por la conexión: no la hay. El ack por HTTP
  (`POST /commands/{device}/ack`) sigue dando el resultado explícito.
- Otros tipos de comando distintos de `REQUEST_LOCATION`.
- Telemetría, fixes o cualquier otro mensaje del device por la conexión, aparte del ack.
- Indicador permanente en el panel de si el device está conectado.
- Último contacto: abrir la conexión, recibir mensajes o acks por ella no lo cambia.
- Conexión de comandos para el panel o el navegador.

## Mensajes

Todos los mensajes de la aplicación son mensajes de texto WebSocket con un objeto JSON.

- **Server → device**: un comando por mensaje, con los cuatro campos del objeto comando de #16 y
  `status` `sent`:

  ```json
  { "id": 7, "type": "REQUEST_LOCATION", "status": "sent", "created_at": 1700000000000 }
  ```

- **Device → server**: un ack por mensaje, con el mismo cuerpo y las mismas reglas que
  `POST /commands/{device}/ack` (#16):

  ```json
  { "id": 7, "status": "ok" }
  ```

## Apertura e identidad

- **FR-WS-001**: Una petición de apertura de WebSocket a `GET /ws/{device}` cuya cabecera de huella es
  exactamente la huella registrada para el `{device}` de la ruta abre la conexión de comandos.
- **FR-WS-002**: Se rechaza con `401 Unauthorized`, sin abrir la conexión, la petición a
  `GET /ws/{device}` sin cabecera de huella, con una huella que no es la de ningún device, con la
  huella de otro device, a un `{device}` que no existe o a un device revocado. La respuesta es idéntica
  en los cinco casos e idéntica a la de `POST /telemetry/{device}` en los mismos casos.
- **FR-WS-003**: La identidad se comprueba antes que la apertura: una petición que no supera la
  comprobación recibe `401` aunque no sea una petición de apertura de WebSocket válida.
- **FR-WS-004**: Una petición a `GET /ws/{device}` con la identidad correcta que no es una petición de
  apertura de WebSocket (p. ej. un `GET` sin cabeceras de upgrade) recibe `400 Bad Request` y no abre
  nada.
- **FR-WS-005**: Una petición rechazada no cambia el estado de ningún comando.
- **FR-WS-006**: Mientras la conexión está abierta, el server comprueba de nuevo la huella registrada
  del device antes de enviar cada comando y antes de aplicar cada ack. Si el device se ha revocado o su
  huella ya no es la de la apertura, el server cierra la conexión sin enviar el comando ni aplicar el
  ack; el comando que iba a enviar sigue en `pending`.

## Envío de comandos

- **FR-WS-007**: Al abrirse la conexión, el server envía por ella todos los comandos del device en
  estado `pending`, uno por mensaje, ordenados por `created_at` y, a igualdad, por `id`, ascendentes.
  Cada uno pasa a `sent` al enviarse.
- **FR-WS-008**: Con la conexión abierta, un comando nuevo del device se le envía por ella de inmediato,
  en menos de 1 segundo desde que se crea, y pasa a `sent`.
- **FR-WS-009**: Cada comando se envía al device como mucho una vez, sumando la conexión de comandos y
  `GET /commands/{device}`: un comando enviado por la conexión no aparece en una consulta HTTP
  posterior, y uno entregado por HTTP no se envía por la conexión.
- **FR-WS-010**: Por la conexión de un device solo se envían comandos de ese device.
- **FR-WS-011**: Si el envío de un comando falla porque la conexión se ha cerrado, el comando sigue en
  `pending` y se envía en la siguiente conexión o consulta HTTP.

## Forzar actualización con el device conectado

Amplía FR-COMMAND-004 y FR-COMMAND-005 (#16); los códigos de respuesta no cambian.

- **FR-WS-012**: Si el device tiene la conexión abierta al forzar una actualización, el comando creado
  (`201`) o el pendiente existente (`200`) se le envía por la conexión antes de responder, y la
  respuesta devuelve el comando con `status` `sent`.
- **FR-WS-013**: Si el device no tiene la conexión abierta, o el envío falla, la respuesta devuelve el
  comando con `status` `pending`, como en #16.

## Ack por la conexión

- **FR-WS-014**: Un ack válido recibido por la conexión para un comando de ese device en estado `sent`
  lo deja en el estado indicado (`ok` o `error`), con el mismo efecto que el ack por HTTP.
- **FR-WS-015**: Un ack recibido por la conexión que el ack por HTTP rechazaría (cuerpo inválido,
  comando inexistente o de otro device, comando en `pending`, estado distinto del estado final que ya
  tiene) no cambia ningún comando. La conexión sigue abierta y el server no envía nada en respuesta.
- **FR-WS-016**: Un ack repetido con el mismo estado final no cambia nada y la conexión sigue abierta.
- **FR-WS-017**: Cualquier otro mensaje del device (texto que no es un ack, mensaje binario) se ignora:
  no cambia ningún comando y la conexión sigue abierta.
- **FR-WS-018**: Un comando enviado por la conexión puede confirmarse también por
  `POST /commands/{device}/ack`, y uno entregado por HTTP puede confirmarse por la conexión.

## Conexión viva y desconexión

- **FR-WS-019**: El server envía un ping WebSocket por la conexión al menos cada 30 segundos.
- **FR-WS-020**: Si el server no recibe nada del device (ni pong ni otro mensaje) durante 60 segundos,
  cierra la conexión y deja de considerar al device conectado.
- **FR-WS-021**: Cuando la conexión se cierra, por el device o por el server, el device deja de estar
  conectado: los comandos nuevos quedan en `pending` hasta la siguiente conexión o consulta HTTP.
- **FR-WS-022**: Un device tiene como mucho una conexión de comandos. Una apertura nueva aceptada
  cierra la conexión anterior del mismo device; los comandos se envían solo por la nueva.
- **FR-WS-023**: El server se detiene (Ctrl-C o `SIGTERM`) en menos de 5 segundos aunque haya una
  conexión de comandos abierta, y la cierra al detenerse. Los comandos en `pending` siguen en
  `pending`.

## Listeners

- **FR-WS-024**: `GET /ws/{device}` solo existe en el device API: en el panel recibe `404 Not Found`,
  con o sin cabecera de huella y con o sin cabeceras de upgrade, y no abre nada.

## Errores del server

- **FR-WS-025**: Si la base de datos falla al abrir la conexión, la apertura se rechaza con
  `503 Service Unavailable`. Si falla al enviar un comando, ese comando no se envía y sigue en
  `pending`: un comando no queda en `sent` sin haberse enviado.

## Documentación

- **FR-WS-026**: `server/README.md` documenta `GET /ws/{device}` (listener, identidad, códigos de
  rechazo con su causa), los mensajes en los dos sentidos, el orden de envío, los tiempos de ping y
  cierre, que una conexión nueva sustituye a la anterior y que un ack por la conexión no tiene
  respuesta, con valores de ejemplo evidentes.

## Criterios de aceptación

1. Con la huella registrada, `GET /ws/{device}` abre la conexión; sin cabecera, con huella desconocida,
   con la de otro device, a un device inexistente o revocado, recibe `401` idéntico al de telemetría y
   no abre nada.
2. Con el device conectado, forzar una actualización responde con el comando en `sent` y el device
   recibe `REQUEST_LOCATION` por la conexión en menos de 1 segundo.
3. Con el device desconectado, forzar una actualización responde con el comando en `pending`; al abrir
   la conexión, el device lo recibe en `sent`, y una consulta HTTP posterior no lo devuelve.
4. Un ack `ok` o `error` enviado por la conexión deja el comando en ese estado; un ack inválido no
   cambia nada y la conexión sigue abierta.
5. Una conexión nueva del mismo device cierra la anterior; tras revocar el device, el siguiente comando
   no se envía, la conexión se cierra y el comando queda en `pending`.
6. `GET /ws/{device}` recibe `404` en el panel.
7. `server/README.md` documenta la conexión y sus mensajes.
8. Los tests usan huellas e ids de ejemplo evidentes; el repo no contiene huellas ni ubicaciones reales.
