# UC-TELEMETRY-BATCH-001: Enviar un lote de fixes y muestras

Especificación: `docs/specifications/telemetry-batch/functional.md` (identidad: `docs/specifications/telemetry-intake/functional.md`).

## Actor

**Device**, a través del locator, por el device API, tras mTLS en el edge.

## Requisitos cubiertos

FR-TELEMETRY-BATCH-001, FR-TELEMETRY-BATCH-002, FR-TELEMETRY-BATCH-006, FR-TELEMETRY-BATCH-007,
FR-TELEMETRY-BATCH-008, FR-TELEMETRY-BATCH-009, FR-TELEMETRY-BATCH-010, FR-TELEMETRY-BATCH-012,
FR-TELEMETRY-BATCH-013, FR-TELEMETRY-BATCH-015, FR-TELEMETRY-BATCH-016, FR-TELEMETRY-001, FR-TELEMETRY-002,
FR-TELEMETRY-003, FR-TELEMETRY-004, FR-TELEMETRY-005, FR-TELEMETRY-006, FR-TELEMETRY-007, FR-TELEMETRY-008.

## Precondiciones

- El device está dado de alta con su huella y no está revocado.
- El locator tiene en su cola offline fixes y muestras (batería y red), cada uno con su ID de cliente.
- El edge reenvía la huella del certificado de cliente en la cabecera configurada.

## Flujo principal

1. El locator arma un lote con hasta 500 fixes y hasta 500 muestras de su cola, al menos uno en total.
2. El locator envía el lote en `POST /telemetry/{device}` al device API.
3. El server comprueba que la huella de la cabecera es la registrada para `{device}` en ese momento.
4. El server valida el lote completo contra las reglas de entrada.
5. El server guarda, para ese device, cada fix y cada muestra cuyo ID de cliente no había recibido antes, con los
   valores recibidos y el momento de la recepción.
6. El server fija el último contacto del device en el momento de la recepción.
7. El server responde `200` con `{ "fixes": [...], "samples": [...] }`: los ID de cliente del lote, en el orden en que
   llegaron.
8. El locator borra de su cola los ID de cliente confirmados.

## Flujos alternativos

- **A1. Solo fixes o solo muestras**: el lote no trae `samples` (o `fixes`). El server lo acepta y esa lista sale
  vacía en la respuesta (FR-TELEMETRY-BATCH-002).
- **A2. Mismo ID en un fix y en una muestra, o en dos devices**: el server guarda los dos; los ID de fixes, los de
  muestras y los de cada device son independientes (FR-TELEMETRY-BATCH-006).
- **A3. ID que solo difieren en mayúsculas**: `fix-a` y `FIX-A` se guardan como dos fixes (FR-TELEMETRY-BATCH-013).
- **A4. Cola grande**: el locator parte su cola en varios lotes de hasta 500 fixes y 500 muestras y repite el flujo
  para cada uno.
- **A5. Campos desconocidos**: el server ignora los campos que no conoce (escaneo WiFi, pantalla, SSID...) y no los
  guarda.

## Flujos de error

- **E1. Identidad no superada** (en el paso 3): sin cabecera de huella, con huella desconocida, con la huella de otro
  device, a un `{device}` inexistente o a un device revocado. El server responde el mismo `401` de siempre, aunque el
  cuerpo sea inválido, y no guarda nada ni cambia el último contacto. El locator conserva su cola y puede reenviar
  (FR-TELEMETRY-BATCH-009, FR-TELEMETRY-003, FR-TELEMETRY-004, FR-TELEMETRY-007).
- **E2. Cuerpo inválido** (en el paso 4): no es JSON, pasa de 1 MiB, incumple una regla de entrada, no trae ningún fix
  ni ninguna muestra, trae más de 500 en una lista o repite un ID de cliente en la misma lista. El server responde
  `400` con un mensaje que nombra el primer problema (campo y posición en la lista, y la regla), y no guarda nada, ni
  siquiera los fixes y muestras válidos del lote (FR-TELEMETRY-BATCH-007, FR-TELEMETRY-BATCH-008, FR-TELEMETRY-005).
  Reenviar el mismo cuerpo da el mismo `400` con el mismo mensaje (FR-TELEMETRY-BATCH-016); el locator no debe
  reenviarlo.
- **E3. Cuerpo de un solo fix de #12**: `{ "location": {...} }` sin `fixes` ni `samples` es un lote vacío y recibe
  `400` (FR-TELEMETRY-BATCH-015).
- **E4. Fallo al guardar** (en el paso 5): el server no logra guardar el lote entero, responde `503` y no guarda nada
  ni cambia el último contacto. El locator conserva su cola y reenvía el lote completo más tarde
  (FR-TELEMETRY-BATCH-008).
- **E5. Petición al panel**: `POST /telemetry/{device}` en el panel recibe `404`, con o sin cabecera de huella, y no
  guarda nada (FR-TELEMETRY-BATCH-010, FR-TELEMETRY-008).

## Postcondiciones

- **Éxito**: los fixes y muestras nuevos del lote quedan guardados para ese device; los ya recibidos siguen igual; el
  último contacto del device es el momento de la recepción (FR-TELEMETRY-BATCH-012, FR-TELEMETRY-002).
- **Rechazo** (`400`, `401`, `404`, `503`): no se guarda ningún fix ni ninguna muestra y el último contacto de ningún
  device cambia (FR-TELEMETRY-006).
