# UC-ATTRACK-006: Retomar la alta frecuencia tras un reinicio o la muerte del proceso

Especificación: `docs/specifications/locator-anti-theft-tracking/functional.md` (issue #146).

## Actor

Android (reinicio del device o muerte del proceso). Locator.

## Precondiciones

- El locator guardó un estado conocido con `active` `true` y un `ends_at` posterior al reloj.
- El device pierde la red y se reinicia (o Android mata el proceso).

## Flujo principal

1. El servicio de ubicación arranca (arranque del device o reanudación, UC-FGSERVICE-002, UC-FGSERVICE-004).
2. El locator lee el estado conocido guardado: la activación sigue vigente según su reloj.
3. Sin esperar al server y sin red, el rastreo empieza en rastreo de alta frecuencia (FR-ATTRACK-028).
4. La muestra de arranque trae `anti_theft` (FR-ATTRACK-030, FR-TRKSTATUS-013).
5. Los puntos cada 30 s se guardan en la cola offline (FR-ATTRACK-010, FR-ATTRACK-012).
6. Al llegar el reloj a `ends_at` sin otro estado, sale solo (UC-ATTRACK-004, A1).

## Flujos alternativos

- **A1. Vuelve la red antes del fin**: el locator envía los puntos y las muestras de la cola sin duplicados, consulta el
  estado al arrancar el servicio y al abrir la conexión de comandos, y se ajusta a la respuesta: sigue, cambia de
  `ends_at` o sale (FR-ATTRACK-025, FR-ATTRACK-028, FR-ATTRACK-003, FR-ATTRACK-004).
- **A2. Estado guardado vencido o `active` `false`**: el servicio arranca como siempre, en movimiento y con el modo de
  batería (FR-TRACKING-002, FR-LOWBATT-004), y consulta el estado (FR-ATTRACK-028).
- **A3. Batería por debajo del 5 % sin cargar al arrancar**: arranca en rastreo reducido con `reduced`
  (FR-ATTRACK-022).
- **A4. Nunca hubo estado conocido**: equivale a `active` `false`; arranca como siempre.

## Flujos de error

- **E1. La consulta del arranque falla**: sigue UC-ATTRACK-005; el estado guardado manda hasta su `ends_at`
  (FR-ATTRACK-006).

## Postcondiciones

- El rastreo de alta frecuencia no se pierde por reiniciar ni por no tener red, y termina en el `ends_at` guardado o en
  lo que diga el server.

## Requisitos cubiertos

FR-ATTRACK-025, FR-ATTRACK-028, FR-ATTRACK-030.
