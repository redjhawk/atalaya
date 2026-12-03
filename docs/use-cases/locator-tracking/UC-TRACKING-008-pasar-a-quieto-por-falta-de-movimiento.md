# UC-TRACKING-008: Pasar a quieto por falta de movimiento

Especificación: `docs/specifications/locator-tracking/functional.md` (issue #100).

## Actor

Locator, sin intervención de nadie. Android da el reconocimiento de actividad y las lecturas de ubicación; el reloj
mide la falta de movimiento; el operador comprueba con `dumpsys location` en un shell root que no hay peticiones
activas.

## Precondiciones

- El locator tiene permiso `ACTIVITY_RECOGNITION` (lo concede el agente, #82) y el device tiene Google Play services.
- El device está sobre la mesa cuando el servicio arranca (por el arranque del device, una actualización o tras matar
  el proceso, UC-TRACKING-005).

## Flujo principal

1. El servicio arranca. El device está en movimiento, el locator abre la petición de UC-TRACKING-001, paso 2, sin
   esperar una ubicación precisa (FR-TRACKING-004, FR-TRACKING-027), y empieza la cuenta de la falta de movimiento.
2. El reconocimiento de actividad no informa de nada: el device ya estaba quieto y solo se informa de transiciones.
3. Las lecturas que llegan están a menos de 50 m unas de otras; ningún punto guardado a menos de 50 m del anterior, ni
   el primero sin punto anterior, vuelve a empezar la cuenta.
4. Pasan 10 min del reloj desde el arranque sin guardar un punto a 50 m o más del anterior: hay falta de movimiento y
   el device pasa a quieto como con `STILL` (FR-TRACKING-025).
5. El locator hace el punto de parada como en UC-TRACKING-002, pasos 2 a 4 (FR-TRACKING-007).
6. Como mucho 10 min y 30 s después del arranque, el locator no tiene ninguna petición de ubicación activa, y sigue
   sin tenerla mientras el device no se mueva; solo escucha lecturas pasivas (FR-TRACKING-008, FR-TRACKING-025).
7. En ningún momento `dumpsys location` muestra una petición del proveedor `gps` ni de alta precisión hecha para
   `com.jorge.locator` fuera de un fix one-shot y de la precisión híbrida en movimiento (FR-TRACKING-027,
   UC-HYBRID-001); estando quieto, nunca (FR-HYBRID-006).
8. La notificación sigue diciendo «Rastreo activo» (FR-TRACKING-024).
9. La persona coge el device y echa a andar. El reconocimiento de actividad informa de que el device deja `STILL`, o
   de una actividad que no es `STILL`; el device pasa a en movimiento, el locator vuelve a la petición de
   UC-TRACKING-001, paso 2, y la cuenta empieza de nuevo (FR-TRACKING-009).

## Flujos alternativos

- **A1. El reconocimiento de actividad informa antes de `STILL`**: el device pasa a quieto en ese momento, sin esperar
  los 10 min, y sigue UC-TRACKING-002 desde el paso 2 (FR-TRACKING-025).
- **A2. El device se mueve antes de los 10 min**: en el paso 3 se guarda un punto a 50 m o más del anterior; la cuenta
  vuelve a empezar desde ese punto y el device sigue en movimiento (UC-TRACKING-001).
- **A3. Vuelta al movimiento por una lectura pasiva**: en el paso 9, en lugar del reconocimiento de actividad, llega
  una lectura pasiva válida a 50 m o más del último punto del rastreo guardado; se guarda como punto
  (UC-TRACKING-003) y además el device pasa a en movimiento y vuelve la petición de UC-TRACKING-001, paso 2
  (FR-TRACKING-026).
- **A4. Lectura pasiva cercana estando quieto**: una lectura pasiva a menos de 50 m del último punto no se guarda ni
  cambia el estado; el locator sigue sin peticiones activas (FR-TRACKING-011, FR-TRACKING-026).
- **A5. Sin reconocimiento de actividad** (sin permiso `ACTIVITY_RECOGNITION` o sin Google Play services): la falta de
  movimiento no se aplica; tras 10 min sin movimiento la petición en movimiento sigue abierta (FR-TRACKING-010).

## Flujos de error

- **E1. Sin lectura para el punto de parada**: en el paso 5 no llega ninguna lectura válida en 30 s del reloj. No se
  guarda punto de parada, la petición termina igual y el flujo sigue en el paso 6 (FR-TRACKING-007, FR-TRACKING-012).

## Postcondiciones

- Con el device quieto desde el arranque, como mucho 10 min y 30 s después no hay ninguna petición de ubicación
  activa del locator.
- El rastreo nunca ha encendido el GPS fuera de un fix one-shot y de la precisión híbrida en movimiento.
- Al moverse el device, vuelve la petición en movimiento.

## Requisitos cubiertos

FR-TRACKING-004, FR-TRACKING-007, FR-TRACKING-008, FR-TRACKING-009, FR-TRACKING-010, FR-TRACKING-011,
FR-TRACKING-012, FR-TRACKING-024, FR-TRACKING-025, FR-TRACKING-026, FR-TRACKING-027.
