# UC-LOWBATT-001: Pasar a rastreo reducido en movimiento con batería baja

Especificación: `docs/specifications/locator-low-battery/functional.md` (issue #85).

## Actor

Locator, sin intervención de nadie. Android informa del nivel de batería, de la carga, del reconocimiento de actividad
y de las lecturas de ubicación; la persona del device ve la notificación del servicio; la persona del panel ve la traza
del día; el operador comprueba con `dumpsys location` en un shell root qué petición tiene el locator.

## Precondiciones

- El servicio de ubicación funciona en rastreo normal y el device está en movimiento con la petición en movimiento de
  FR-TRACKING-004 (UC-TRACKING-001), en precisión equilibrada o en alta precisión (UC-HYBRID-001).
- El device está sin cargar, con la batería en 15 % o más, y no hay ningún one-shot en curso.
- La notificación del servicio dice «Rastreo activo».

## Flujo principal

1. La persona va en coche con el móvil sin cargar y la batería baja a 14 %. Android informa del cambio de nivel.
2. Sin esperar ninguna lectura de ubicación, el locator aplica la regla de entrada: menos de 15 % y sin cargar, así que
   el rastreo pasa a rastreo reducido (FR-LOWBATT-001, FR-LOWBATT-005).
3. Como mucho 1 min después del cambio de la batería, según el reloj, el locator termina la petición en movimiento
   (equilibrada o de alta precisión) y abre la de rastreo reducido: precisión equilibrada, intervalo de 15 min, sin
   entregar más de una lectura cada 15 min, distancia mínima de 50 m y `waitForAccurateLocation` desactivado. En ningún
   momento hay dos peticiones activas del rastreo (FR-LOWBATT-008, FR-LOWBATT-010).
4. En el mismo plazo, la notificación del servicio cambia a «Rastreo reducido: batería baja», sin sonar ni vibrar y sin
   crear otra notificación (FR-LOWBATT-016, FR-LOWBATT-017).
5. La cuenta de la falta de movimiento vuelve a empezar y ahora se cuenta con 30 min (FR-LOWBATT-015).
6. Llega una lectura de la petición de rastreo reducido. El locator la guarda como punto del rastreo y entra en la cola
   offline como fix (FR-LOWBATT-011, FR-TRACKING-005, FR-TRACKING-012).
7. Con red y el server confirmando con `200`, el punto llega al server como mucho 15 min después de obtener la lectura
   (FR-LOWBATT-012).
8. Las lecturas siguientes llegan con 15 min como mucho entre dos puntos seguidos: 1 h en movimiento deja al menos 4
   puntos en la traza del día del mapa (FR-LOWBATT-011).
9. `dumpsys location` muestra una petición del locator de precisión equilibrada con intervalo de 15 min y ninguna del
   proveedor `gps` ni de alta precisión (FR-LOWBATT-009).
10. El log del cambio de modo, si lo hay, nombra el modo nuevo, el nivel de batería y si está cargando, nunca
    coordenadas (FR-LOWBATT-019).

## Flujos alternativos

- **A1. Lectura con mala precisión**: en el paso 6 llega una lectura con `acc` 150 m. Se guarda como punto y la
  petición sigue en precisión equilibrada: la precisión híbrida no se aplica en rastreo reducido (FR-LOWBATT-009).
- **A2. La batería sube sin cargar dentro del hueco**: en rastreo reducido el nivel sube a 17 % sin cargar. El modo no
  cambia: sigue en rastreo reducido con la misma petición y la misma notificación (FR-LOWBATT-003). Si llega a 20 %,
  sigue UC-LOWBATT-002.
- **A3. Batería en el hueco desde rastreo normal**: en el paso 1 la batería baja a 17 % sin cargar, no a 14 %. El modo
  no cambia: sigue en rastreo normal con «Rastreo activo» (FR-LOWBATT-003).
- **A4. Batería baja pero cargando**: en el paso 1 la batería está en 14 % y el device está cargando. El rastreo sigue
  en rastreo normal (FR-LOWBATT-001).
- **A5. Sin Google Play services**: la petición de rastreo reducido va a `NETWORK_PROVIDER` de `LocationManager` con el
  mismo intervalo y la misma distancia mínima, nunca a `GPS_PROVIDER` (FR-LOWBATT-008, FR-LOWBATT-009).
- **A6. Sin red**: los puntos se acumulan en la cola offline y se envían al volver la red, como en UC-TRACKING-004
  (FR-LOWBATT-012, FR-TRACKING-015).
- **A7. El device se detiene**: sigue UC-LOWBATT-003.
- **A8. «Actualizar ahora» durante el rastreo reducido**: sigue UC-LOWBATT-005.
- **A9. Lecturas pasivas**: las lecturas pasivas de otras apps se guardan como en rastreo normal (UC-TRACKING-003) y no
  cambian la petición.

## Flujos de error

- **E1. Intento de forzar el modo a mano**: una orden del shell, un intent, un comando del server, un ajuste, un botón de
  la notificación o una acción de la pantalla de estado no activa, desactiva ni fuerza el rastreo reducido; el modo
  solo depende de la batería (FR-LOWBATT-007).
- **E2. No se puede leer la batería**: el rastreo sigue en rastreo normal (FR-LOWBATT-006).
- **E3. Lectura no válida**: una lectura con proveedor o `lat`, `lon` o `acc` no válidos no se guarda como punto
  (FR-TRACKING-012).

## Postcondiciones

- El rastreo está en rastreo reducido mientras la batería siga por debajo de 20 % y sin cargar.
- El locator tiene una única petición del rastreo, de precisión equilibrada cada 15 min, y ninguna de alta precisión ni
  del proveedor `gps`.
- Cada punto del rastreo reducido llega al server como un fix normal; el panel no cambia.

## Requisitos cubiertos

FR-LOWBATT-001, FR-LOWBATT-003, FR-LOWBATT-005, FR-LOWBATT-006, FR-LOWBATT-007, FR-LOWBATT-008, FR-LOWBATT-009,
FR-LOWBATT-010, FR-LOWBATT-011, FR-LOWBATT-012, FR-LOWBATT-015, FR-LOWBATT-016, FR-LOWBATT-017, FR-LOWBATT-019.
