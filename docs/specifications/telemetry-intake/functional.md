# Recepción de fixes autenticada por huella

Origen: issue #12. Decisión de identidad: `docs/adr/0003-device-mtls-behind-cloudflare.md`. Cuerpo y
respuesta de éxito modificados por la issue #13: `docs/specifications/telemetry-batch/functional.md`.

## Propósito

El device envía telemetría al server y el server la guarda solo si la petición viene del device que
dice ser: la **huella** que el edge reenvía en la cabecera debe ser la registrada para el `{device}`
de la ruta. Cualquier otra petición se rechaza sin guardar nada.

## Actores

- **Device** (a través del locator): envía la telemetría por el device API.
- **Edge** (Cloudflare): valida el certificado de cliente y reenvía su huella en la cabecera
  configurada en `ATALAYA_FINGERPRINT_HEADER` (por defecto `x-client-cert-sha256`).

## Alcance

- `POST /telemetry/{device}` en el device API, con un **lote** de fixes y muestras
  (`telemetry-batch`).
- Actualización del último contacto del device.

## Exclusiones

- El formato del cuerpo, sus reglas, la respuesta de éxito y la deduplicación: ver
  `telemetry-batch`.
- Consulta de fixes, mapa, comandos, WebSocket y SOS.

## Petición

Cuerpo JSON con un lote, definido en `docs/specifications/telemetry-batch/functional.md`. El cuerpo
de un solo fix en `location` de #12 ya no se acepta (FR-TELEMETRY-BATCH-015).

## Comportamiento

- **FR-TELEMETRY-001**: Una petición cuya cabecera de huella es exactamente la huella registrada para
  el `{device}` de la ruta y cuyo cuerpo trae un lote válido se acepta; lo que se guarda y lo que se
  responde lo fijan FR-TELEMETRY-BATCH-001 y FR-TELEMETRY-BATCH-002 (desde #13, `200` con los `id`
  del lote en lugar de `201`).
- **FR-TELEMETRY-002**: Una petición aceptada fija el último contacto del device en el momento en que
  el server la recibió.
- **FR-TELEMETRY-003**: Se rechaza con `401 Unauthorized` la petición:
  - sin cabecera de huella,
  - con una huella que no es la de ningún device,
  - con la huella de otro device,
  - a un `{device}` que no existe,
  - a un device revocado.

  Las cinco respuestas son idénticas (mismo estado y mismo cuerpo), para no revelar qué devices ni qué
  huellas existen.
- **FR-TELEMETRY-004**: La identidad se comprueba antes que el cuerpo: una petición que no supera la
  comprobación de huella recibe `401` aunque su cuerpo sea inválido.
- **FR-TELEMETRY-005**: Una petición con la huella correcta y un cuerpo inválido se rechaza con
  `400 Bad Request` y el mensaje de FR-TELEMETRY-BATCH-007.
- **FR-TELEMETRY-006**: Una petición rechazada, por cualquier motivo, no guarda ningún fix ni ninguna
  muestra y no cambia el último contacto de ningún device.
- **FR-TELEMETRY-007**: La comprobación usa la huella registrada en el momento de la petición: una
  sustitución o revocación hecha con el server en marcha se aplica a la siguiente petición.
- **FR-TELEMETRY-008**: La cabecera de huella solo se tiene en cuenta en el device API. En el panel no
  existe `POST /telemetry/{device}`: la petición recibe `404 Not Found`, con o sin cabecera de huella,
  y no guarda nada.

## Criterios de aceptación

1. Un lote válido con la huella registrada del device se acepta, sus fixes y muestras quedan
   guardados, y el último contacto del device pasa a ser el momento de la recepción.
2. Sin cabecera, con huella desconocida, con la huella de otro device, a un device inexistente o a un
   device revocado: `401` idéntico, nada guardado y último contacto sin cambios.
3. Con la huella correcta y un cuerpo inválido (`telemetry-batch`): `400`, nada guardado y último
   contacto sin cambios.
4. La misma petición válida enviada al panel, con la cabecera de huella registrada, recibe `404` y no
   guarda nada.
5. Los tests usan huellas de ejemplo evidentes y coordenadas ficticias; el repo no contiene huellas ni
   ubicaciones reales.
