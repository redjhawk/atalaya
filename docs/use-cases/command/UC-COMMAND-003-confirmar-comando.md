# UC-COMMAND-003: El device confirma un comando con un ack

Especificación: `docs/specifications/command-queue/functional.md`.

## Actor

Device, a través del locator, identificado por la huella que reenvía el edge.

## Precondiciones

- El server está en marcha con sus dos listeners: device API y panel.
- El device está dado de alta con una huella y no está revocado.
- El device ha recibido un comando en una consulta (UC-COMMAND-002): el comando está en `sent`.

## Flujo principal

1. El device envía el ack: `POST /commands/{device}/ack` en el device API, con su huella en la
   cabecera y el cuerpo `{"id": 7, "status": "ok"}` (o `"error"`).
2. El server comprueba que la huella de la cabecera es exactamente la registrada para el `{device}` de
   la ruta.
3. El server valida el cuerpo: JSON con `id` entero mayor o igual que 1 y `status` `ok` o `error`. Los
   demás campos se ignoran.
4. El server busca el comando `id` entre los del device de la ruta.
5. El comando está en `sent`: el server lo pasa al estado indicado.
6. El server responde `200 OK` con el comando ya actualizado.

## Flujos alternativos

- **A1. Ack repetido** (paso 5): el comando ya está en `ok` o `error` y el ack trae ese mismo `status`.
  Responde `200 OK` con el comando, sin cambios. Así un reintento del device no falla.

## Flujos de error

- **E1. Identidad no válida** (paso 2): falta la cabecera de huella, la huella no es la de ningún
  device, es la de otro device, el `{device}` no existe o está revocado. Responde `401 Unauthorized`,
  idéntico en los cinco casos e idéntico al de `POST /telemetry/{device}`, aunque el cuerpo sea
  inválido o el comando no exista. Ningún comando cambia.
- **E2. Cuerpo inválido** (paso 3): no es JSON, falta `id` o `status`, el `id` no es un entero mayor o
  igual que 1 (p. ej. `"7"`, `7.5`, `0`) o el `status` no es `ok` ni `error`. Responde
  `400 Bad Request` y ningún comando cambia.
- **E3. Comando desconocido** (paso 4): el `id` no existe o pertenece a otro device. Responde
  `404 Not Found`, idéntico en los dos casos, y ningún comando cambia.
- **E4. Conflicto de estado** (paso 5): el comando está aún en `pending`, o ya está en `ok` o `error`
  y el ack trae el otro estado. Responde `409 Conflict` y el comando no cambia.
- **E5. Listener equivocado** (paso 1): la petición llega al panel. Responde `404 Not Found`, con o sin
  cabecera de huella, y ningún comando cambia.
- **E6. Fallo de la base de datos** (pasos 2 a 5): responde `503 Service Unavailable` y el comando no
  cambia a medias.

## Postcondiciones

- Éxito: el comando está en el estado final del ack (`ok` o `error`). El último contacto del device no
  cambia.
- Error: ningún comando ha cambiado de estado.

## Requisitos cubiertos

FR-COMMAND-001, FR-COMMAND-002, FR-COMMAND-003, FR-COMMAND-015, FR-COMMAND-016, FR-COMMAND-017,
FR-COMMAND-018, FR-COMMAND-019, FR-COMMAND-021, FR-COMMAND-022, FR-COMMAND-023.
