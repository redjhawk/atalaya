# UC-ATTRACK-007: Batería baja durante la activación

Especificación: `docs/specifications/locator-anti-theft-tracking/functional.md` (issue #146).

## Actor

Android (informa de la batería y de la carga). Locator.

## Precondiciones

- El locator tiene una activación conocida y está en rastreo de alta frecuencia con la batería en 12 % sin cargar.

## Flujo principal

1. La batería baja a 4 % sin cargar y Android informa del cambio.
2. Sin esperar a ninguna lectura de ubicación, el locator pasa a rastreo reducido (FR-LOWBATT-008 a FR-LOWBATT-015): la
   petición cambia como mucho 1 min después (FR-ATTRACK-022, FR-ATTRACK-023).
3. Como mucho 1 min después sale una muestra con `reduced` (FR-ATTRACK-030).
4. El device se pone a cargar. El locator vuelve a rastreo de alta frecuencia: la petición pasa a la de 30 s de alta
   precisión, sin quedar dos activas (FR-ATTRACK-023, FR-ATTRACK-008).
5. Como mucho 1 min después sale una muestra con `anti_theft` (FR-ATTRACK-030).

## Flujos alternativos

- **A1. Umbral exacto**: 5 % sin cargar es alta frecuencia; 10 % sin cargar también; 4 % cargando también
  (FR-ATTRACK-022).
- **A2. No se puede leer la batería o la carga**: alta frecuencia (FR-ATTRACK-022).
- **A3. Modo de batería independiente**: con 12 % sin cargar sigue alta frecuencia, pero el modo de batería evaluado con
  15 % y 20 % es rastreo reducido; al llegar `ends_at` el locator sale a rastreo reducido (FR-ATTRACK-024,
  UC-ATTRACK-004 A2).
- **A4. Rastreo reducido durante la activación**: la notificación sigue diciendo «Rastreo reducido: batería baja» y,
  sin Google Play services, no se usa el proveedor `gps` (FR-ATTRACK-015, FR-ATTRACK-029).

## Flujos de error

- Ninguno propio.

## Postcondiciones

- Una única petición del rastreo activa en cada momento.
- El estado del rastreo de las muestras es `anti_theft` en alta frecuencia y `reduced` por debajo del 5 % sin cargar.

## Requisitos cubiertos

FR-ATTRACK-022, FR-ATTRACK-023, FR-ATTRACK-024, FR-ATTRACK-030.
