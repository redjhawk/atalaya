# UC-OFFQUEUE-002: Acumular reportes sin red y enviarlos al volver la red

Especificación: `docs/specifications/locator-offline-queue/functional.md`.

## Actor

Locator, sin intervención de nadie. El server recibe los lotes (contrato de #13).

## Precondiciones

- El locator tiene configurada la dirección del device API; el server acepta la identidad del device.
- El device no tiene red.

## Flujo principal

1. Sin red, varios fix one-shot producen reportes. Cada uno entra en la cola offline con sus ID de cliente; el locator
   no intenta enviar porque no hay red (FR-OFFQUEUE-001, FR-OFFQUEUE-008).
2. Mientras tanto, el locator se cierra, el sistema lo mata o el device se reinicia. Al volver, la cola conserva su
   contenido y sus ID de cliente (FR-OFFQUEUE-004).
3. El device recupera la red. El locator intenta enviar la cola en ese momento, sin que nadie lo pida y sin esperar a
   un reintento en curso (FR-OFFQUEUE-007, FR-OFFQUEUE-026).
4. Antes de armar cada lote descarta lo de más de 7 días (168 horas) según el reloj en ese momento (FR-OFFQUEUE-019).
5. El locator envía lotes sucesivos de como mucho 500 fixes y 500 muestras, lo más antiguo primero, cada uno con los
   mismos ID de cliente y valores con que entraron en la cola (FR-OFFQUEUE-003, FR-OFFQUEUE-009, FR-OFFQUEUE-010,
   FR-OFFQUEUE-018).
6. Tras cada `200`, borra lo confirmado y actualiza el último lote confirmado (FR-OFFQUEUE-012, FR-OFFQUEUE-029).
7. El intento termina cuando la cola queda vacía.

## Flujos alternativos

- **A1. Un elemento se descarta entre lotes**: un fix o una muestra que estaba en la cola al armar un lote anterior
  supera los 7 días antes del lote siguiente; se descarta y no se envía (FR-OFFQUEUE-011, FR-OFFQUEUE-019).
- **A2. Viaje de varios días sin red**: la cola tiene reportes de hace más de 24 horas y de como mucho 7 días (p. ej.
  uno encolado hace 6 días o hace 167 horas). Al volver la red se envían todos, sin descartar ninguno; el recorrido
  llega entero al server (FR-OFFQUEUE-016).
- **A3. Más de 7 días sin red**: al volver la red, lo de más de 7 días (p. ej. 169 horas) ya se ha descartado y no se
  envía; lo de exactamente 168 horas sí (FR-OFFQUEUE-016, UC-OFFQUEUE-004).
- **A4. Sin dirección del device API configurada**: en el paso 3 no se envía nada; la cola sigue esperando
  (FR-OFFQUEUE-028).

## Flujos de error

- **E1. Un lote falla** (sin respuesta, `401`, `503` u otra que no es `200` ni `400`): el intento se detiene en ese
  lote; ese lote y lo que queda siguen en la cola y se reintenta (UC-OFFQUEUE-003).
- **E2. Un lote recibe `400`**: se borra ese lote entero y no se reenvía; el resto de la cola no cambia
  (FR-OFFQUEUE-015).

## Postcondiciones

- Ningún reporte producido sin red se ha perdido, salvo los descartados por antigüedad o tamaño.
- La cola está vacía y el server tiene todo lo enviado (salvo E1).

## Requisitos cubiertos

FR-OFFQUEUE-001, FR-OFFQUEUE-003, FR-OFFQUEUE-004, FR-OFFQUEUE-007, FR-OFFQUEUE-008, FR-OFFQUEUE-009, FR-OFFQUEUE-010,
FR-OFFQUEUE-011, FR-OFFQUEUE-012, FR-OFFQUEUE-015, FR-OFFQUEUE-016, FR-OFFQUEUE-018, FR-OFFQUEUE-019, FR-OFFQUEUE-026, FR-OFFQUEUE-028,
FR-OFFQUEUE-029.
