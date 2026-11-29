# UC-WS-001: El device abre la conexión de comandos

Especificación: `docs/specifications/command-websocket/functional.md`.

## Actor

Device, a través del locator, identificado por la huella que reenvía el edge.

## Precondiciones

- El server está en marcha con sus dos listeners: device API y panel.
- El device (p. ej. `device-ejemplo`) está dado de alta con una huella de ejemplo y no está revocado.
- El device puede tener comandos en `pending` (p. ej. un `REQUEST_LOCATION` creado al forzar una
  actualización mientras no estaba conectado, UC-COMMAND-001).

## Flujo principal

1. El device pide abrir un WebSocket: `GET /ws/{device}` en el device API, con su huella en la
   cabecera y las cabeceras de upgrade de WebSocket.
2. El server comprueba que la huella de la cabecera es exactamente la registrada para el `{device}` de
   la ruta, antes de mirar si la petición es de apertura de WebSocket.
3. El server comprueba que la petición es una apertura de WebSocket válida.
4. El server abre la conexión de comandos. Desde ese momento el device está conectado.
5. El server envía por la conexión todos los comandos `pending` del device, uno por mensaje de texto
   con el objeto JSON del comando (`id`, `type`, `status` `sent`, `created_at`), ordenados por
   `created_at` y, a igualdad, por `id`, ascendentes. Cada uno pasa a `sent` al enviarse.
6. La conexión queda abierta a la espera de comandos nuevos (UC-WS-002) y acks (UC-WS-003).

## Flujos alternativos

- **A1. Sin comandos pendientes** (paso 5): el server no envía nada; la conexión queda abierta.
- **A2. Ya había una conexión del mismo device** (paso 4): la apertura nueva cierra la anterior. Los
  comandos se envían solo por la nueva.
- **A3. Comandos ya entregados** (paso 5): los comandos en `sent`, `ok` o `error`, por la conexión o
  por `GET /commands/{device}`, no se envían. Un comando enviado en este paso no aparece en una
  consulta HTTP posterior.
- **A4. La conexión se cierra durante el envío** (paso 5): el comando cuyo envío falla sigue en
  `pending` y se envía en la siguiente conexión o consulta HTTP.

## Flujos de error

- **E1. Identidad no válida** (paso 2): falta la cabecera de huella, la huella no es la de ningún
  device, es la de otro device, el `{device}` no existe o está revocado. Responde `401 Unauthorized`,
  idéntico en los cinco casos e idéntico al de `POST /telemetry/{device}`, aunque la petición no sea
  una apertura de WebSocket válida. No abre nada y ningún comando cambia.
- **E2. No es una apertura de WebSocket** (paso 3): la identidad es correcta pero faltan las cabeceras
  de upgrade (p. ej. un `GET` simple). Responde `400 Bad Request`, no abre nada y ningún comando
  cambia.
- **E3. Listener equivocado** (paso 1): la petición llega al panel. Responde `404 Not Found`, con o sin
  cabecera de huella y con o sin cabeceras de upgrade, y no abre nada.
- **E4. Fallo de la base de datos al abrir** (pasos 2 a 4): responde `503 Service Unavailable` y no
  abre nada.
- **E5. Fallo de la base de datos al enviar** (paso 5): el comando afectado no se envía y sigue en
  `pending`; ningún comando queda en `sent` sin haberse enviado.

## Postcondiciones

- Éxito: el device tiene exactamente una conexión de comandos abierta y ningún comando en `pending`
  salvo los que no se pudieron enviar. Abrir la conexión no cambia el último contacto.
- Error: no hay conexión nueva y ningún comando ha cambiado de estado.

## Requisitos cubiertos

FR-WS-001, FR-WS-002, FR-WS-003, FR-WS-004, FR-WS-005, FR-WS-007, FR-WS-009, FR-WS-010, FR-WS-011,
FR-WS-022, FR-WS-024, FR-WS-025, FR-WS-026.
