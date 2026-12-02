# UC-OFFQUEUE-003: Reintentar y reenviar tras un fallo o una confirmación perdida

Especificación: `docs/specifications/locator-offline-queue/functional.md`.

## Actor

Locator, sin intervención de nadie. El server recibe los reenvíos (contrato de #13).

## Precondiciones

- El locator tiene configurada la dirección del device API y el device tiene red.
- La cola offline tiene elementos.

## Flujo principal

1. El locator envía un lote. El server lo guarda, pero la respuesta `200` no llega al locator (conexión cortada o sin
   respuesta a tiempo).
2. El locator no borra nada del lote (FR-OFFQUEUE-013) y no cambia el último lote confirmado (FR-OFFQUEUE-029).
3. Es el primer fallo seguido: el locator programa un reintento a los 30 s del reloj (FR-OFFQUEUE-027).
4. A los 30 s, con red, el locator reenvía el lote con los mismos ID de cliente y los mismos valores
   (FR-OFFQUEUE-003, FR-OFFQUEUE-014).
5. El server, por su idempotencia, no duplica nada en el histórico y responde `200` con los ID de cliente
   (FR-TELEMETRY-BATCH-003).
6. El locator borra lo confirmado y actualiza el último lote confirmado (FR-OFFQUEUE-012, FR-OFFQUEUE-029). La
   espera vuelve a 30 s para el próximo fallo (FR-OFFQUEUE-027).

## Flujos alternativos

- **A1. Fallos seguidos**: si el reenvío también falla, la espera crece: 1 min tras el segundo fallo seguido, 2 min, 4
  min, 8 min y, desde ahí, 15 min tras cada fallo. Ningún reintento sale antes de su momento (FR-OFFQUEUE-027).
- **A2. Server caído o identidad rechazada**: en el paso 1 el server responde `503` o `401` (u otra respuesta que no es
  `200` ni `400`). Nada se borra y se sigue en el paso 3 (FR-OFFQUEUE-013).
- **A3. Reporte nuevo o vuelta de la red durante la espera**: el locator intenta enviar en ese momento, sin esperar a
  que pase la espera en curso (FR-OFFQUEUE-026, FR-OFFQUEUE-027).
- **A4. Llega el momento del reintento sin red**: no se envía nada; el locator espera a la vuelta de la red
  (UC-OFFQUEUE-002) (FR-OFFQUEUE-027).
- **A5. Descarte durante la espera**: lo que supera 24 horas mientras espera el reintento se descarta y el reenvío ya
  no lo lleva (FR-OFFQUEUE-011, FR-OFFQUEUE-019).

## Flujos de error

- **E1. El reenvío recibe `400`**: el lote se borra entero y no se reenvía (FR-OFFQUEUE-015).

## Postcondiciones

- Lo confirmado ya no está en la cola; el histórico del server no tiene duplicados.
- Mientras el server no confirme, nada de lo enviado se ha borrado (salvo descartes y E1).

## Requisitos cubiertos

FR-OFFQUEUE-003, FR-OFFQUEUE-011, FR-OFFQUEUE-012, FR-OFFQUEUE-013, FR-OFFQUEUE-014, FR-OFFQUEUE-015, FR-OFFQUEUE-019,
FR-OFFQUEUE-026, FR-OFFQUEUE-027, FR-OFFQUEUE-029.
