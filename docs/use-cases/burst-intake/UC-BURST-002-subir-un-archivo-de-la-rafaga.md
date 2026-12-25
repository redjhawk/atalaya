# UC-BURST-002: Subir un archivo de la ráfaga

Especificación: `docs/specifications/burst-intake/functional.md`.

## Actor

Device (a través del locator), identificado por la huella de su certificado de cliente (ADR 0003).

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta con una huella vigente.
- El device registró antes la ráfaga (UC-BURST-001). Los archivos de ejemplo son bytes de relleno.

## Flujo principal

1. El device envía `PUT /bursts/{device}/{burst}/{file}` en el device API con su cabecera de huella, el `Content-Type`
   de su archivo (`image/jpeg` para `front_photo` y `back_photo`, `audio/mp4` para `audio`) y los bytes como cuerpo.
2. El server comprueba la identidad (UC-BURST-003).
3. El server comprueba que la ráfaga `{burst}` está registrada para ese device y que `{file}` es uno de los tres
   nombres.
4. El server comprueba el `Content-Type` y que el cuerpo tiene de 1 byte a 10 MiB.
5. El server guarda el archivo en la ráfaga con exactamente los bytes recibidos y fija el último contacto del device.
6. El server responde `200 OK` con `{"id": "<burst>", "files": [...]}`, que ya incluye el archivo, en el orden
   `front_photo`, `back_photo`, `audio`.

## Flujos alternativos

- **A1. Cualquier orden** (paso 5): los tres archivos se suben en cualquier orden; tras los tres, `files` es
  `["front_photo", "back_photo", "audio"]`.
- **A2. Subida repetida** (paso 5): el archivo ya estaba recibido. Se conservan los bytes de la primera vez y responde
  `200` con el estado actual.
- **A3. Otras ráfagas** (paso 5): el archivo solo se guarda en la ráfaga de la ruta; ninguna otra ráfaga cambia.
- **A4. Tras perder la red a mitad**: el device repite el registro (UC-BURST-001 A2) y sube los archivos que faltan.

## Flujos de error

- **E1. Ráfaga no registrada o `{file}` desconocido** (paso 3): `404 Not Found`, también si la ráfaga es de otro
  device. El device registra la ráfaga y repite la subida.
- **E2. `Content-Type` ausente o distinto** (paso 4): `415 Unsupported Media Type`.
- **E3. Cuerpo vacío** (paso 4): `400 Bad Request`.
- **E4. Cuerpo de más de 10 MiB** (paso 4): `413 Payload Too Large`.
- **E5. Fallo de la base de datos** (pasos 5 y 6): `503 Service Unavailable`; no se guarda nada y el device puede
  repetir la petición.

## Postcondiciones

- Éxito: el archivo está en la ráfaga con los bytes enviados y el último contacto del device es el de la recepción.
- Error: la ráfaga y sus archivos quedan como estaban y el último contacto no cambia.

## Requisitos cubiertos

FR-BURST-008, FR-BURST-009, FR-BURST-010, FR-BURST-011, FR-BURST-012, FR-BURST-014, FR-BURST-015, FR-BURST-016,
FR-BURST-017, FR-BURST-020.
