# UC-OFFQUEUE-004: Descartar lo caducado y lo que excede el tamaño máximo

Especificación: `docs/specifications/locator-offline-queue/functional.md`.

## Actor

Locator, sin intervención de nadie.

## Precondiciones

- La cola offline tiene elementos que no se han podido enviar (sin red, sin dirección del device API, o server que no
  confirma).

## Flujo principal

1. Un fix one-shot produce un reporte nuevo.
2. Al entrar el reporte, el locator descarta de la cola todo fix o muestra cuya antigüedad (hora del reloj menos su
   `ts`) supera 7 días (168 horas), p. ej. uno de 169 horas. Lo de exactamente 168 horas, lo de menos (p. ej. 167
   horas o 6 días) y lo de `ts` en el futuro se conserva (FR-OFFQUEUE-016, FR-OFFQUEUE-019).
3. Si con el reporte nuevo la cola superaría 5000 elementos (fixes y muestras juntos), el locator descarta lo más
   antiguo (menor `ts`; con el mismo `ts`, lo que entró antes), fix o muestra, hasta que el reporte cabe
   (FR-OFFQUEUE-017, FR-OFFQUEUE-018).
4. El reporte nuevo entra en la cola. La cola nunca tiene más de 5000 elementos (FR-OFFQUEUE-017).
5. Lo descartado no se envía nunca, tampoco si estaba en un lote armado antes (FR-OFFQUEUE-011).

## Flujos alternativos

- **A1. Descarte antes de un lote**: al armar cada lote, el locator descarta antes lo de más de 7 días según el
  reloj en ese momento; el lote nunca lo lleva (FR-OFFQUEUE-019).
- **A2. Device sin dirección del device API** (hasta #28 y #29): los reportes entran en la cola y se descartan al
  caducar o al llenarse; nada se envía (FR-OFFQUEUE-028).

## Flujos de error

Ninguno: el descarte no avisa a la persona del device; solo cambia «Elementos en cola» en la pantalla de estado
(UC-OFFQUEUE-005).

## Postcondiciones

- La cola no contiene nada con más de 7 días de antigüedad tras un reporte nuevo o antes de un lote.
- La cola tiene como mucho 5000 elementos y el reporte más reciente siempre está en ella.

## Requisitos cubiertos

FR-OFFQUEUE-011, FR-OFFQUEUE-016, FR-OFFQUEUE-017, FR-OFFQUEUE-018, FR-OFFQUEUE-019, FR-OFFQUEUE-028.
