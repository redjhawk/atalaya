# UC-HYBRID-003: Detenerse estando en alta precisión

Especificación: `docs/specifications/locator-hybrid-accuracy/functional.md` (issue #84).

## Actor

Locator, sin intervención de nadie. Android da el reconocimiento de actividad y las lecturas de ubicación; el reloj
mide la falta de movimiento; el operador comprueba con `dumpsys location` en un shell root que no hay peticiones
activas.

## Precondiciones

- El device está en movimiento y el locator tiene la petición de alta precisión de UC-HYBRID-001.
- El locator tiene permiso `ACTIVITY_RECOGNITION` y el device tiene Google Play services.

## Flujo principal

1. La persona aparca y deja el device en el coche. El reconocimiento de actividad informa de `STILL` y el device pasa
   a quieto (FR-TRACKING-007).
2. El locator termina la petición de alta precisión (FR-HYBRID-006, FR-HYBRID-007).
3. El locator pide el punto de parada con precisión equilibrada, no con alta precisión, y lo guarda y envía como en
   UC-TRACKING-002, pasos 2 a 4 (FR-HYBRID-006, FR-TRACKING-007).
4. Tras el punto de parada no queda ninguna petición activa: `dumpsys location` no muestra peticiones de
   `com.jorge.locator`, ni de alta precisión ni de otra, mientras el device siga quieto (FR-HYBRID-006,
   FR-HYBRID-008, FR-TRACKING-008).
5. La persona vuelve a ponerse en marcha y el device pasa a en movimiento (FR-TRACKING-009, FR-TRACKING-026).
6. La petición en movimiento empieza con precisión equilibrada, no con la alta precisión de antes de parar
   (FR-HYBRID-001). Si llega una lectura con mala precisión, sigue UC-HYBRID-001 desde el paso 2.

## Flujos alternativos

- **A1. Quieto por falta de movimiento**: en el paso 1, en lugar de `STILL`, pasan 10 min del reloj sin guardar un
  punto a 50 m o más del anterior; el device pasa a quieto y siguen los pasos 2 a 6 (FR-TRACKING-025, UC-TRACKING-008).
- **A2. Sin reconocimiento de actividad**: el device nunca pasa a quieto; la alta precisión solo termina por
  UC-HYBRID-002 (FR-TRACKING-010).

## Flujos de error

- **E1. Sin lectura para el punto de parada**: no llega ninguna lectura válida en 30 s del reloj. No se guarda punto
  de parada, la petición termina igual y el flujo sigue en el paso 4 (FR-TRACKING-007).

## Postcondiciones

- Estando quieto, el locator no tiene ninguna petición del rastreo y nunca una de alta precisión.
- Al volver a moverse, el rastreo empieza en precisión equilibrada.

## Requisitos cubiertos

FR-HYBRID-001, FR-HYBRID-006, FR-HYBRID-007, FR-HYBRID-008.
