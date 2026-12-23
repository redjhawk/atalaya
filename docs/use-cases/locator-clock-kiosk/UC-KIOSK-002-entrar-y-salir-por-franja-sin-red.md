# UC-KIOSK-002: Entrar y salir del kiosko por franja, también sin red

Especificación: `docs/specifications/locator-clock-kiosk/functional.md`.

## Actor

Locator (con su reloj); la persona del device ve el resultado.

## Precondiciones

- Hay franjas guardadas en el device, p. ej. lunes a viernes de 22:00 a 07:00.
- No hay orden en vigor. El device puede estar sin red o en Doze.

## Flujo principal

1. A las 22:00, hora local del device, el locator detecta el cambio de franja, como mucho 1 minuto después, sin ninguna
   petición al server.
2. El estado de las franjas pasa a `LOCKED` y el locator muestra el kiosko, aunque la persona hubiera salido de él con
   Inicio.
3. A las 07:00 del día siguiente (franja que cruza la medianoche) el estado pasa a `NORMAL` y el locator quita el
   kiosko.
4. El locator programa el siguiente cambio de franja.

## Flujos alternativos

- **A1. Franjas solapadas o encadenadas** (paso 3): con `22:00`–`07:00` y `06:00`–`08:00`, el kiosko sigue a las 07:00 y
  desaparece a las 08:00.
- **A2. Día no incluido** (paso 1): si el día no está en `days`, no hay cambio de franja ese día.
- **A3. Franja `enabled: false`** (paso 1): nunca pone el kiosko en `LOCKED` ni produce cambios de franja.
- **A4. Sin franjas** : con un conjunto vacío o sin franjas guardadas, y sin orden en vigor, el estado es `NORMAL`.
- **A5. Cambio de horario de verano o invierno** (paso 1): una hora inexistente vale por el instante en que el reloj
  salta; una repetida, por su primera vez.
- **A6. Un cambio de franja con orden en vigor** (paso 2 o 3): la orden en vigor termina y se aplica el estado de las
  franjas.

## Flujos de error

- **E1. Sin `SCHEDULE_EXACT_ALARM`** (paso 1): el cambio se aplica igualmente, pero puede llegar más tarde de 1 minuto.
- **E2. Sin permiso de mostrar el kiosko** (paso 2): no se muestra; el locator lo reintenta en la siguiente
  reaplicación.

## Postcondiciones

- El kiosko está visible si y solo si el estado es `LOCKED`.

## Requisitos cubiertos

FR-KIOSK-008, FR-KIOSK-009, FR-KIOSK-010, FR-KIOSK-011, FR-KIOSK-012, FR-KIOSK-013, FR-KIOSK-014, FR-KIOSK-015,
FR-KIOSK-026.
