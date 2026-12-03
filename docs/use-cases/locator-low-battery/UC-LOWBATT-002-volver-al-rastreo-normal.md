# UC-LOWBATT-002: Volver al rastreo normal al cargar o recuperar batería

Especificación: `docs/specifications/locator-low-battery/functional.md` (issue #85).

## Actor

Locator, sin intervención de nadie. Android informa del nivel de batería y de la carga; la persona del device enchufa
el móvil y ve la notificación del servicio.

## Precondiciones

- El rastreo está en rastreo reducido (UC-LOWBATT-001) y el device está en movimiento con la petición de FR-LOWBATT-008.
- La notificación del servicio dice «Rastreo reducido: batería baja».
- No hay ningún one-shot en curso.

## Flujo principal

1. La persona enchufa el móvil con la batería en 14 %. Android informa de que el device está cargando.
2. Sin esperar ninguna lectura de ubicación, el locator aplica la regla de salida: cargando, así que el rastreo vuelve a
   rastreo normal (FR-LOWBATT-002, FR-LOWBATT-005).
3. Como mucho 1 min después del cambio, según el reloj, el locator termina la petición de rastreo reducido y abre la
   de FR-TRACKING-004 con precisión equilibrada (FR-HYBRID-001). En ningún momento hay dos peticiones activas del
   rastreo (FR-LOWBATT-010).
4. En el mismo plazo, la notificación vuelve a «Rastreo activo», sin sonar ni vibrar y sin crear otra notificación
   (FR-LOWBATT-016, FR-LOWBATT-017).
5. La cuenta de la falta de movimiento vuelve a empezar con los 10 min del rastreo normal (FR-LOWBATT-015,
   FR-TRACKING-025).
6. La precisión híbrida vuelve a aplicarse: si llega una lectura con `acc` mayor que 100 m, sigue UC-HYBRID-001 desde
   el paso 2 (FR-LOWBATT-010).
7. El log del cambio de modo, si lo hay, nombra el modo nuevo, el nivel de batería y si está cargando, nunca
   coordenadas (FR-LOWBATT-019).

## Flujos alternativos

- **A1. Recuperar batería sin cargar**: en el paso 1, en lugar de enchufar, el nivel sube a 20 % sin cargar (p. ej.
  con `dumpsys battery set level 20` en la comprobación manual). El rastreo vuelve a rastreo normal y siguen los pasos 3 a 7 (FR-LOWBATT-002).
- **A2. Nivel en el hueco**: el nivel sube a 17 % sin cargar. El modo no cambia y sigue el rastreo reducido; al llegar
  a 20 % sigue el paso 2. Después, si baja a 17 % sin cargar, sigue en rastreo normal (FR-LOWBATT-003).
- **A3. Volver a rastreo normal estando quieto**: no se abre ninguna petición; solo cambia la notificación. Sigue
  UC-LOWBATT-003, flujo alternativo A1.
- **A4. Desenchufar con batería baja**: en rastreo normal por cargar, la persona desenchufa el móvil con 14 %. El
  rastreo vuelve a rastreo reducido como en UC-LOWBATT-001, pasos 2 a 5 (FR-LOWBATT-001).

## Flujos de error

- **E1. Deja de poder leerse la batería**: el rastreo está en rastreo normal (FR-LOWBATT-006).

## Postcondiciones

- El rastreo está en rastreo normal, con la petición de FR-TRACKING-004 en precisión equilibrada y la precisión híbrida
  aplicándose.
- La notificación dice «Rastreo activo».

## Requisitos cubiertos

FR-LOWBATT-002, FR-LOWBATT-003, FR-LOWBATT-005, FR-LOWBATT-006, FR-LOWBATT-010, FR-LOWBATT-015, FR-LOWBATT-016,
FR-LOWBATT-017, FR-LOWBATT-019.
