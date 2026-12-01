# UC-OFFQUEUE-001: Encolar y enviar un reporte con red

Especificación: `docs/specifications/locator-offline-queue/functional.md`.

## Actor

Locator, sin intervención de nadie. El server recibe el lote (contrato de #13).

## Precondiciones

- El locator tiene configurada la dirección del device API y el device tiene red.
- El server tiene dado de alta el id del device y acepta su identidad.
- La cola offline está vacía.

## Flujo principal

1. Un fix one-shot produce un reporte con fix y muestra (UC-ONESHOT-001).
2. Si es la primera vez que lo necesita, el locator genera el id del device `<uuid>-<nombre normalizado>` a partir del
   nombre del aparato (p. ej. «Móvil de Prueba» da `<uuid>-m-vil-de-prueba`) y lo guarda en su almacenamiento
   privado; si ya existe, usa el guardado (FR-OFFQUEUE-023, FR-OFFQUEUE-024, FR-OFFQUEUE-025).
3. El reporte entra en la cola offline: el fix y la muestra, con los mismos valores del reporte y un ID de cliente
   nuevo cada uno, sin SSID ni otro identificador de red (FR-OFFQUEUE-001, FR-OFFQUEUE-002, FR-OFFQUEUE-005,
   FR-OFFQUEUE-006). La cola tiene 2 elementos.
4. Como hay red, el locator intenta enviar en ese momento, sin esperar a ningún reintento en curso (FR-OFFQUEUE-026).
5. Antes de armar el lote descarta lo que tenga más de 24 horas (FR-OFFQUEUE-019); aquí no hay nada.
6. El locator envía `POST /telemetry/{device}` al device API configurado, con el id del device en la ruta y un lote
   con el fix (`id`, `lat`, `lon`, `acc`, `ts`, `prov`) y la muestra (`id`, `ts`, `battery`, `network`)
   (FR-OFFQUEUE-009, FR-OFFQUEUE-028).
7. El server responde `200` con los dos ID de cliente en `fixes` y `samples`.
8. El locator borra de la cola el fix y la muestra confirmados (FR-OFFQUEUE-012) y guarda la hora del reloj al recibir
   la respuesta como último lote confirmado (FR-OFFQUEUE-029). La cola queda vacía.

## Flujos alternativos

- **A1. Reporte sin fix**: en el paso 3 entra solo la muestra (1 elemento); el lote lleva solo esa muestra
  (FR-OFFQUEUE-001, FR-OFFQUEUE-009).
- **A2. Confirmación parcial**: en el paso 7 el `200` no incluye uno de los ID de cliente enviados. El locator borra
  solo lo incluido; lo demás sigue en la cola y se envía en un intento posterior (FR-OFFQUEUE-012).
- **A3. Nombre del aparato largo o sin caracteres válidos**: en el paso 2 el nombre se recorta para que el id no pase
  de 64 caracteres, sin guion final; si queda vacío, el id es solo el UUID (FR-OFFQUEUE-024, FR-OFFQUEUE-025).
- **A4. El nombre del aparato cambia después**: el locator sigue usando el id guardado (FR-OFFQUEUE-023).
- **A5. Sin dirección del device API configurada** (device sin #28 y #29): el paso 3 ocurre igual, pero el locator no
  intenta ningún envío; el reporte espera en la cola, sujeto a los descartes (FR-OFFQUEUE-028, UC-OFFQUEUE-004).

## Flujos de error

- **E1. Lote rechazado con `400`**: en el paso 7 el server responde `400`. El locator borra de la cola entero ese lote
  y no lo reenvía; el resto de la cola no cambia y el último lote confirmado tampoco (FR-OFFQUEUE-015,
  FR-OFFQUEUE-029).
- **E2. Sin respuesta, `401`, `503` u otra respuesta que no es `200` ni `400`**: nada se borra; sigue UC-OFFQUEUE-003.

## Postcondiciones

- La cola está vacía (salvo A2, A5 y E2) y el server tiene el fix y la muestra en su histórico.
- El último lote confirmado tiene la hora de la respuesta `200` (salvo A5, E1 y E2).
- El id del device está guardado y no cambia.

## Requisitos cubiertos

FR-OFFQUEUE-001, FR-OFFQUEUE-002, FR-OFFQUEUE-005, FR-OFFQUEUE-006, FR-OFFQUEUE-009, FR-OFFQUEUE-012, FR-OFFQUEUE-015,
FR-OFFQUEUE-019, FR-OFFQUEUE-023, FR-OFFQUEUE-024, FR-OFFQUEUE-025, FR-OFFQUEUE-026, FR-OFFQUEUE-028, FR-OFFQUEUE-029.
