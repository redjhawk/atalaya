# Recepción de ráfagas de captura

Origen: issue #155 (padre #141, modo antirrobo). Alcance: `SCOPE.md`, «Modo antirrobo» (ráfagas de captura puntual,
registradas). Identidad del device: ADR 0003 y `docs/specifications/telemetry-intake/functional.md`.

## Propósito

El device sube al server cada **ráfaga** del modo antirrobo: su fecha y hora, su ubicación y sus tres **archivos de la
ráfaga** (foto frontal, foto trasera y audio de 30 s). El server la registra asociada al device identificado por su
huella. La ubicación llega primero, en una petición pequeña, para que quede registrada aunque los archivos tarden o
no lleguen; cada archivo llega después en su propia petición.

## Actores

- **Device** (a través del locator): registra la ráfaga y sube sus archivos por el device API, identificado por su
  huella.

## Alcance

- `POST /bursts/{device}`: registra una ráfaga con su ID, su fecha y hora y su fix.
- `PUT /bursts/{device}/{burst}/{file}`: sube un archivo de una ráfaga ya registrada.
- Borrado de las ráfagas y sus archivos en la supresión del device.
- Documentación de las dos rutas en `server/README.md`.

## Exclusiones

- Activar, renovar o desactivar el modo antirrobo, los avisos a los números de aviso y el historial del modo en el
  panel (ver, seleccionar o descargar capturas): son otras partes de #141. En este cambio el server acepta una ráfaga
  del device sin comprobar el estado del modo antirrobo, y ninguna ruta del panel la muestra. Desde #156 el panel
  lista las ráfagas y sirve sus archivos (`burst-panel`, `FR-BURSTPANEL`).
- Cómo y cuándo captura el locator la ráfaga, y su reenvío: es del cambio del locator.
- Retención y purga de las ráfagas: la purga de fixes y muestras (`FR-RETENTION`) no las toca; se conservan hasta la
  supresión del device. Desde #157 la purga borra las ráfagas con más de 30 días y sus archivos (`burst-retention`,
  `FR-BURSTRET`).
- Comprobar el contenido de los archivos (que sea de verdad una imagen o un audio, o que el audio dure 30 s).
- La captura del entorno del SOS.

## Petición de registro

`POST /bursts/{device}`, cuerpo JSON:

```json
{
  "id": "burst-0001",
  "ts": 1700000000000,
  "fix": { "lat": 40.0, "lon": -3.0, "acc": 12.5, "ts": 1700000000000, "prov": "gps" }
}
```

Los valores del ejemplo son ficticios.

| Campo | Regla |
| --- | --- |
| `id` | ID de la ráfaga: de 1 a 64 caracteres, solo letras ASCII `A-Z` `a-z`, dígitos `0-9`, `-` y `_`. Obligatorio. |
| `ts` | Entero mayor que 0: milisegundos desde la época Unix, fecha y hora de la ráfaga en el device. Obligatorio. |
| `fix` | Objeto con `lat`, `lon`, `acc`, `ts` y `prov`, con las reglas de un fix del lote (`telemetry-batch`), sin `id`. Obligatorio. |

Los campos desconocidos, en el cuerpo y en `fix`, se ignoran y no se guardan. Un cuerpo de más de 64 KiB es inválido.

## Petición de archivo

`PUT /bursts/{device}/{burst}/{file}`: `{burst}` es el ID de la ráfaga; el cuerpo son los bytes del archivo, sin
codificar.

| `{file}` | Archivo | `Content-Type` obligatorio |
| --- | --- | --- |
| `front_photo` | foto frontal | `image/jpeg` |
| `back_photo` | foto trasera | `image/jpeg` |
| `audio` | audio de 30 s | `audio/mp4` |

El cuerpo tiene de 1 byte a 10 MiB (10 485 760 bytes).

## Respuesta de éxito

Las dos rutas responden `200 OK` con el estado de la ráfaga:

```json
{ "id": "burst-0001", "files": ["front_photo", "audio"] }
```

`files` lista los archivos de la ráfaga ya recibidos, siempre en el orden `front_photo`, `back_photo`, `audio`, sin
repetir ninguno.

## Identidad del device

- **FR-BURST-001**: Se rechaza con `401 Unauthorized` la petición a `POST /bursts/{device}` o a
  `PUT /bursts/{device}/{burst}/{file}` sin cabecera de huella, con una huella que no es la de ningún device, con la
  huella de otro device, a un `{device}` que no existe o a un device revocado. La respuesta es idéntica en los cinco
  casos e idéntica a la de `POST /telemetry/{device}` en los mismos casos, y no registra ninguna ráfaga ni ningún
  archivo.
- **FR-BURST-002**: La identidad se comprueba antes que cualquier otra cosa: una petición que no la supera recibe `401`
  aunque su cuerpo, su `{burst}`, su `{file}` o su `Content-Type` sean inválidos.

## Registro de la ráfaga

- **FR-BURST-003**: Una petición `POST /bursts/{device}` con la identidad correcta y un cuerpo válido registra la
  ráfaga para ese device con su `id`, su `ts`, su fix tal como llegaron y el momento en que el server recibió la
  petición, y responde `200` con `{"id": "<id>", "files": []}`.
- **FR-BURST-004**: Una ráfaga queda registrada con su fix aunque no llegue nunca ninguno de sus archivos.
- **FR-BURST-005**: Registrar de nuevo un `id` ya registrado para el mismo device no cambia la ráfaga: conserva el
  `ts`, el fix y el momento de recepción de la primera vez, aunque lleguen otros valores, y responde `200` con su
  estado actual (los archivos ya recibidos incluidos).
- **FR-BURST-006**: Los ID de ráfaga de un device son independientes de los de otro y distinguen mayúsculas de
  minúsculas: dos devices con el mismo `id`, o `burst-a` y `BURST-A` del mismo device, son ráfagas distintas.
- **FR-BURST-007**: El fix de una ráfaga no es un fix de la traza: no aparece en el mapa ni en la consulta de fixes
  del panel, ni cambia la última posición.

## Archivos de la ráfaga

- **FR-BURST-008**: Una petición `PUT /bursts/{device}/{burst}/{file}` con la identidad correcta, a una ráfaga
  registrada de ese device, con un `{file}` válido, su `Content-Type` y un cuerpo de 1 byte a 10 MiB, guarda el
  archivo en esa ráfaga con exactamente los bytes recibidos y responde `200` con el estado de la ráfaga, que ya lo
  incluye en `files`.
- **FR-BURST-009**: Los tres archivos se pueden subir en cualquier orden; tras subir los tres, `files` es
  `["front_photo", "back_photo", "audio"]`.
- **FR-BURST-010**: Subir de nuevo un archivo ya recibido de la ráfaga no lo cambia: se conservan los bytes de la
  primera vez, aunque lleguen otros, y responde `200` con el estado actual.
- **FR-BURST-011**: Un archivo solo se guarda en la ráfaga de su ruta: ninguna otra ráfaga del device ni de otro
  device cambia.
- **FR-BURST-012**: Se rechaza con `404 Not Found`, sin guardar nada, la subida de un archivo a un `{burst}` que no
  está registrado para ese device (también si lo está para otro device) o con un `{file}` que no es `front_photo`,
  `back_photo` ni `audio`.

## Entradas inválidas

- **FR-BURST-013**: Se rechaza con `400 Bad Request` y un mensaje de texto que nombra el primer problema, sin
  registrar nada, la petición `POST /bursts/{device}` con la identidad correcta cuyo cuerpo no es JSON, es mayor de
  64 KiB, no trae `id`, `ts` o `fix`, o incumple alguna regla de la petición de registro (`fix` incluido).
- **FR-BURST-014**: Se rechaza con `415 Unsupported Media Type`, sin guardar nada, la subida de un archivo a una
  ráfaga registrada sin `Content-Type` o con uno distinto del de su `{file}`.
- **FR-BURST-015**: Se rechaza con `400 Bad Request`, sin guardar nada, la subida de un archivo con cuerpo vacío, y
  con `413 Payload Too Large`, sin guardar nada, la de un cuerpo de más de 10 MiB.
- **FR-BURST-016**: Una petición rechazada, por cualquier motivo, deja la ráfaga y sus archivos como estaban.

## Último contacto

- **FR-BURST-017**: Una petición aceptada (`200`) de cualquiera de las dos rutas fija el último contacto del device en
  el momento en que el server la recibió; una rechazada no lo cambia.

## Supresión

- **FR-BURST-018**: La supresión de un device borra también sus ráfagas y sus archivos, en la misma transacción que el
  resto de sus datos (amplía `FR-DELETE`).

## Listeners

- **FR-BURST-019**: `POST /bursts/{device}` y `PUT /bursts/{device}/{burst}/{file}` solo existen en el device API: en
  el panel reciben `404 Not Found`, con o sin cabecera de huella, y no registran nada.

## Errores del server

- **FR-BURST-020**: Si el server no logra guardar la ráfaga o el archivo, responde `503 Service Unavailable` y no
  guarda nada de esa petición: la ráfaga y sus archivos quedan como estaban y el device puede repetir la petición.

## Documentación

- **FR-BURST-021**: `server/README.md` documenta las dos rutas (listener, identidad, orden: primero el registro y luego
  los archivos, cuerpo y sus reglas, nombres de archivo con su `Content-Type`, límites, respuesta de éxito, que
  repetir una petición aceptada no cambia nada, y cada código de error con su causa y si conviene repetir la petición:
  `401` y `503` sí; `400`, `413` y `415` no; `404` tras registrar la ráfaga), con valores de ejemplo evidentes.

## Flujos

- **Éxito**: el device registra la ráfaga con su fix (`200`, `files` vacío) y sube la foto frontal, la trasera y el
  audio; cada subida responde `200` con un archivo más en `files`.
- **Sin red a mitad**: la ráfaga queda registrada con los archivos que llegaron; el device repite después el registro
  (sin cambios) y sube los que faltan.
- **Respuesta perdida**: el device repite la petición; el server no cambia nada y responde con el estado actual.
- **Archivo antes del registro**: `404`; el device registra la ráfaga y repite la subida.
- **Device sin alta o huella ajena**: `401`, nada registrado.

## Criterios de aceptación

1. Con la huella registrada, registrar una ráfaga responde `200` con `files` vacío y la ráfaga queda guardada con su
   `ts`, su fix y el momento de recepción.
2. Subir la foto frontal, la trasera y el audio responde `200` cada vez, con `files` creciendo hasta
   `["front_photo", "back_photo", "audio"]`, y los tres archivos guardados tienen exactamente los bytes enviados.
3. Repetir el registro con otro fix, o una subida con otros bytes, no cambia lo guardado y responde el estado actual.
4. Sin cabecera, con huella desconocida, con la de otro device, a un device inexistente o revocado: `401` idéntico al
   de telemetría, y no se registra ninguna ráfaga ni ningún archivo.
5. Subir un archivo a una ráfaga no registrada, o de otro device, o con un nombre de archivo desconocido: `404`.
6. Un registro con `fix.lat` 91, sin `fix` o con un cuerpo no JSON: `400`; un archivo con `Content-Type` equivocado:
   `415`; vacío: `400`; de más de 10 MiB: `413`. Nada se guarda.
7. El fix de la ráfaga no aparece en los fixes del mapa.
8. La supresión del device borra sus ráfagas y archivos.
9. Las dos rutas reciben `404` en el panel.
10. Los tests usan huellas, ids, coordenadas y archivos de ejemplo evidentes (bytes de relleno, no fotos ni audios
    reales); el repo no contiene datos reales.
