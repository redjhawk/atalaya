# UC-ANTIALERT-015: Avisar el fin de la activación sin datos

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Locator (device), sin datos.

## Precondiciones

- El locator tiene guardada una activación vigente con su `ends_at` y los números de aviso.
- El device no puede hablar con el server.

## Flujo principal

1. Por el reloj del device llega el `ends_at` guardado.
2. El locator avisa el fin en ese momento (`EXPIRED`, con `at` igual al `ends_at`): SMS `Atalaya: modo antirrobo
   TERMINADO en <device> a las <hora> (1 hora sin renovar)` a los números guardados y ronda de llamadas.
3. Da la activación por cerrada y guarda los resultados.
4. Al volver los datos, el locator consulta; el `EXPIRED` aparece en `pending`.
5. No lo vuelve a avisar: solo envía sus resultados, que el panel muestra en el `EXPIRED`.

## Flujos alternativos

- **A1. Con datos** (paso 2): el aviso es el mismo, y los resultados se envían al momento.
- **A2. Se renovó mientras tanto** (paso 4): ver UC-ANTIALERT-014 A3 y A4.

## Flujos de error

- Permisos o fallos de envío: ver UC-ANTIALERT-013 A6 y UC-ANTIALERT-016.

## Postcondiciones

- El fin se avisó una sola vez y sus resultados llegan al server.

## Requisitos cubiertos

FR-ANTIALERT-042, FR-ANTIALERT-051, FR-ANTIALERT-052.
