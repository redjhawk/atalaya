# UC-ANTIALERT-013: El locator avisa un evento con SMS y llamadas

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Locator (device), con datos.

## Precondiciones

- El locator tiene guardados el nombre del device y los números de aviso («Ejemplo A», «Ejemplo B», en ese orden).
- La consulta de avisos trae un evento nuevo en `pending` (por ejemplo `ACTIVATED`).
- El locator tiene `SEND_SMS`, `CALL_PHONE` y `ANSWER_PHONE_CALLS`.

## Flujo principal

1. El locator empieza el aviso con los números guardados en ese momento (si hay otro aviso en curso, espera a que
   acabe).
2. Compone el SMS: la línea del evento (`Atalaya: modo antirrobo ACTIVADO en <device>, 10:05`), un salto de línea y la
   línea de ubicación con el fix más reciente que ya tiene (`Ubicación de las 10:04, ±12 m: <enlace a
   OpenStreetMap>`), sin pedir ubicación nueva.
3. Manda el SMS a cada número, en el orden de la lista. Un texto largo se manda en varias partes.
4. Envía al server el resultado de cada SMS en cuanto lo tiene (`sent` con su hora).
5. Después llama al primer número; a los 30 s desde que empezó a marcar cuelga y llama al siguiente, contesten o no.
6. Envía el resultado de cada llamada (`done` con la hora en que empezó a marcar).
7. El evento queda avisado y no se vuelve a avisar, tampoco tras reiniciar.

## Flujos alternativos

- **A1. Otros eventos** (paso 2): `RENOVADO en <device> hasta las <hora + 1 h>`, `DESACTIVADO en <device>, <hora>` y
  `TERMINADO en <device> a las <hora> (1 hora sin renovar)`.
- **A2. Sin fix** (paso 2): la línea es `Sin ubicación`.
- **A3. Fix de otro día** (paso 2): la hora va como `dd/mm HH:MM`.
- **A4. Varios eventos nuevos en orden** (paso 1): se avisan por `at`, uno tras otro.
- **A5. Política de llamadas restrictiva** (paso 5): no corta las llamadas del aviso, ni a números no permitidos.
- **A6. Un envío falla**: SMS o llamada `failed` con su motivo (`no_service`, `radio_off`, `no_permission`, `error`) y
  el aviso sigue con el siguiente número.
- **A7. Sin resultado enviable** (paso 4): el locator lo guarda y lo envía al volver los datos, sin perderlo tras un
  reinicio.

## Flujos de error

- Ver UC-ANTIALERT-016 para permisos que faltan.

## Postcondiciones

- Todos los SMS se mandaron antes que la primera llamada; el panel muestra los resultados.

## Requisitos cubiertos

FR-ANTIALERT-038, FR-ANTIALERT-039, FR-ANTIALERT-044, FR-ANTIALERT-045, FR-ANTIALERT-046, FR-ANTIALERT-047,
FR-ANTIALERT-048, FR-ANTIALERT-049, FR-ANTIALERT-050, FR-ANTIALERT-051.
