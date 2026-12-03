# UC-TRACKING-002: Detenerse y reanudar la marcha

Especificación: `docs/specifications/locator-tracking/functional.md`.

## Actor

Locator, sin intervención de nadie. Android da el reconocimiento de actividad y las lecturas de ubicación; el operador
comprueba con `dumpsys location` en un shell root que no hay peticiones activas.

## Precondiciones

- El servicio de ubicación funciona y el rastreo está en movimiento (UC-TRACKING-001).
- El locator tiene permiso `ACTIVITY_RECOGNITION` (lo concede el agente, #82) y el device tiene Google Play services.

## Flujo principal

1. La persona deja el device sobre la mesa. El reconocimiento de actividad informa de `STILL` y el device pasa a
   quieto.
2. El locator pide una lectura con precisión equilibrada para el punto de parada (FR-TRACKING-007).
3. Llega una lectura válida antes de 30 s del reloj. El locator la guarda como punto del rastreo aunque esté a menos
   de 50 m del punto anterior, y termina esa petición (FR-TRACKING-007).
4. El punto de parada entra en la cola y se envía como en UC-TRACKING-001, pasos 5 y 6 (FR-TRACKING-013,
   FR-TRACKING-014).
5. Mientras sigue quieto (p. ej. 1 h), el locator no tiene ninguna petición de ubicación activa: `dumpsys location` no
   muestra peticiones activas de `com.jorge.locator`. Solo escucha lecturas pasivas (FR-TRACKING-008, UC-TRACKING-003).
6. La notificación sigue diciendo «Rastreo activo» (FR-TRACKING-024).
7. La persona coge el device y echa a andar. El reconocimiento de actividad informa de que el device deja `STILL`, o
   de una actividad que no es `STILL`; el device pasa a en movimiento (FR-TRACKING-009). Una lectura pasiva a 50 m o
   más del último punto también lo pasa a en movimiento (FR-TRACKING-026, UC-TRACKING-003).
8. El locator vuelve a la petición de UC-TRACKING-001, paso 2, y siguen los puntos del recorrido (FR-TRACKING-004).

## Flujos alternativos

- **A1. Sin Google Play services**: el device nunca pasa a quieto y no hay punto de parada; el rastreo sigue en
  movimiento con la ubicación por red (FR-TRACKING-010, UC-TRACKING-001 A1 y A2).
- **A2. Sin permiso `ACTIVITY_RECOGNITION`**: igual que A1. Si el agente lo concede después, el reconocimiento de
  actividad se usa sin reiniciar el servicio, como mucho 5 min después, y desde entonces sigue el flujo principal
  (FR-TRACKING-010, UC-TRACKING-008).
- **A3. Sin red al detenerse**: el punto de parada espera en la cola (UC-TRACKING-004).
- **A4. El reconocimiento de actividad no informa de `STILL`** (p. ej. el device ya estaba quieto al arrancar el
  servicio): el paso 1 llega por falta de movimiento a los 10 min (UC-TRACKING-008, FR-TRACKING-025).

## Flujos de error

- **E1. Sin lectura para el punto de parada**: en el paso 3 no llega ninguna lectura válida en 30 s del reloj. No se
  guarda punto de parada, la petición termina igual y el flujo sigue en el paso 5 (FR-TRACKING-007, FR-TRACKING-012).

## Postcondiciones

- Hay como mucho un punto de parada por cada parada, y ninguna petición de ubicación activa del locator mientras el
  device sigue quieto.
- Al reanudar la marcha, el rastreo vuelve a pedir ubicación en movimiento.

## Requisitos cubiertos

FR-TRACKING-004, FR-TRACKING-007, FR-TRACKING-008, FR-TRACKING-009, FR-TRACKING-010, FR-TRACKING-012,
FR-TRACKING-013, FR-TRACKING-014, FR-TRACKING-024, FR-TRACKING-025, FR-TRACKING-026.
