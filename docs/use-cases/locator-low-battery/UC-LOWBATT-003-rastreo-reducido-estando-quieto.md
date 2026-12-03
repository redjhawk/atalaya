# UC-LOWBATT-003: Rastreo reducido estando quieto y al detenerse

Especificación: `docs/specifications/locator-low-battery/functional.md` (issue #85).

## Actor

Locator, sin intervención de nadie. Android informa del nivel de batería, de la carga, del reconocimiento de actividad
y de las lecturas de ubicación; el reloj mide la falta de movimiento; el operador comprueba con `dumpsys location` en
un shell root que no hay peticiones activas.

## Precondiciones

- El servicio de ubicación funciona en rastreo normal y el device está quieto, sin ninguna petición de ubicación activa
  (UC-TRACKING-002, FR-TRACKING-008).
- El device está sin cargar, con la batería en 15 % o más, y no hay ningún one-shot en curso.

## Flujo principal

1. El móvil está sobre una mesa, sin cargar, y la batería baja a 14 %. Android informa del cambio de nivel.
2. El rastreo pasa a rastreo reducido (FR-LOWBATT-001, FR-LOWBATT-005).
3. El locator no abre ninguna petición: el device sigue quieto y `dumpsys location` no muestra peticiones de
   `com.jorge.locator` (FR-LOWBATT-013).
4. Como mucho 1 min después del cambio, la notificación dice «Rastreo reducido: batería baja» (FR-LOWBATT-016,
   FR-LOWBATT-017).
5. La persona coge el móvil y se pone en marcha; el device pasa a en movimiento (FR-TRACKING-009, FR-TRACKING-026).
6. El locator abre la petición del modo actual: la de rastreo reducido de FR-LOWBATT-008, nunca la de alta precisión
   (FR-LOWBATT-013). La falta de movimiento se cuenta con 30 min (FR-LOWBATT-015).
7. Llegan lecturas cada 15 min a 50 m o más de la anterior: al avanzar el reloj 30 min el device sigue en movimiento
   (FR-LOWBATT-015).
8. La persona se detiene. El reconocimiento de actividad informa de `STILL` y el device pasa a quieto
   (FR-TRACKING-007).
9. El locator termina la petición de rastreo reducido y pide el punto de parada con precisión equilibrada y el límite
   de 30 s; lo guarda y lo envía como en UC-TRACKING-002 (FR-LOWBATT-014).
10. Tras el punto de parada no queda ninguna petición activa (FR-LOWBATT-013).

## Flujos alternativos

- **A1. Volver a rastreo normal estando quieto**: quieto en rastreo reducido, la persona enchufa el móvil o la batería
  llega a 20 %. El rastreo vuelve a rastreo normal sin abrir ninguna petición y la notificación vuelve a «Rastreo
  activo». Al pasar a en movimiento se abre la petición de FR-TRACKING-004 con precisión equilibrada (FR-LOWBATT-002,
  FR-LOWBATT-013).
- **A2. Quieto por falta de movimiento**: en el paso 8, en lugar de `STILL`, las lecturas llegan a menos de 50 m de la
  anterior; a los 30 min del reloj sin guardar un punto a 50 m o más, y no antes, el device pasa a quieto y siguen los
  pasos 9 y 10 (FR-LOWBATT-015, FR-TRACKING-025).
- **A3. Sin reconocimiento de actividad**: el device nunca pasa a quieto y la falta de movimiento no se aplica; la
  petición de rastreo reducido sigue activa mientras dure el modo (FR-LOWBATT-015, FR-TRACKING-010).

## Flujos de error

- **E1. Sin lectura para el punto de parada**: no llega ninguna lectura válida en 30 s del reloj. No se guarda punto de
  parada, la petición termina igual y el flujo sigue en el paso 10 (FR-TRACKING-007).

## Postcondiciones

- Quieto, el locator no tiene ninguna petición del rastreo en ninguno de los dos modos.
- Al moverse, la petición abierta es la del modo en que esté el rastreo.

## Requisitos cubiertos

FR-LOWBATT-001, FR-LOWBATT-002, FR-LOWBATT-005, FR-LOWBATT-013, FR-LOWBATT-014, FR-LOWBATT-015, FR-LOWBATT-016,
FR-LOWBATT-017.
