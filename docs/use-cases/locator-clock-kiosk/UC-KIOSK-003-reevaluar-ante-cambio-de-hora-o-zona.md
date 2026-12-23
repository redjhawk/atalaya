# UC-KIOSK-003: Reevaluar el kiosko ante un cambio de hora o de zona horaria

Especificación: `docs/specifications/locator-clock-kiosk/functional.md`.

## Actor

Locator; la persona del device o la red cambian la hora o la zona de Android.

## Precondiciones

- Hay franjas guardadas, p. ej. una franja de 22:00 a 07:00.
- Son las 21:30 en `Europe/Madrid`, sin orden en vigor.

## Flujo principal

1. La hora o la zona horaria del device cambia.
2. En como mucho 1 minuto, el locator vuelve a calcular el estado del kiosko con la hora local nueva.
3. Calcula y programa el siguiente cambio de franja con la hora local nueva.
4. Aplica el estado: pasar a `Atlantic/Azores` (20:30) no cambia nada; pasar a `Europe/Athens` (22:30) muestra el
   kiosko.

## Flujos alternativos

- **A1. Con orden en vigor** (paso 2): la orden termina si, con la hora local nueva, hay un cambio de franja entre el
  momento en que se recibió y ahora; si no, sigue.

## Flujos de error

- Ninguno: el cambio no genera ninguna petición al server ni mensaje a la persona.

## Postcondiciones

- El estado del kiosko y el siguiente cambio de franja corresponden a la hora local actual del device.

## Requisitos cubiertos

FR-KIOSK-016, FR-KIOSK-012.
