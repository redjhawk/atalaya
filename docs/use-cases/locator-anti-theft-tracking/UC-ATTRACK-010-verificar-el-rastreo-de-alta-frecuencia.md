# UC-ATTRACK-010: Verificar el rastreo de alta frecuencia

Especificación: `docs/specifications/locator-anti-theft-tracking/functional.md` (issue #146).

## Actor

Desarrollador del locator, y quien despliega en el device de referencia.

## Precondiciones

- Está el código del locator y `apps/locator/README.md`.
- Para la comprobación manual, el device de referencia con el locator desplegado y el panel accesible.

## Flujo principal

1. El desarrollador ejecuta los tests de JVM del locator (`gradlew -p apps/locator --offline assembleDebug lintDebug
   testDebugUnitTest`).
2. Los tests usan fakes de la fuente de ubicación (con y sin Google Play services), del reconocimiento de actividad, de
   la batería, del reloj y del almacenamiento persistente, y un servidor HTTP/WebSocket local que responde el estado y
   entrega comandos; no hay device, emulador ni espera de tiempo real (FR-ATTRACK-019).
3. Los tests comprueban los 17 puntos de FR-ATTRACK-019: entrada, 19 puntos en 10 min quieto, salida por `ends_at` sin
   red, salida por `active` `false`, renovación, consultas fallidas, una sola petición, one-shot, logs y manifiesto,
   avisos y acks, momentos de consulta, 60 s, estado guardado, batería, proveedor `gps`, estado del rastreo y
   notificación.
4. Las coordenadas, ids y horas de los tests son ficticias (FR-ATTRACK-020).
5. Quien despliega sigue la lista de comprobación manual de `apps/locator/README.md` (FR-ATTRACK-021): activar desde el
   panel con el device sobre la mesa; en como mucho 60 s aparece un punto en el mapa de hoy y después uno cada 30 s
   aprox.; el mapa muestra «Rastreo: antirrobo»; la notificación sigue diciendo «Rastreo activo»; `dumpsys location`
   muestra una petición de alta precisión de 30 s; al desactivar y tras el punto de parada, `dumpsys location` no
   muestra peticiones activas del locator.

## Flujos alternativos

- **A1. README**: describe cómo se entera el locator, el estado guardado, cuándo entra y sale, la petición de 30 s, el
  estado `anti_theft`, que la notificación no cambia y que no hay interruptor (FR-ATTRACK-021).

## Flujos de error

- **E1. Falla un test**: el cambio no pasa las puertas de la fábrica.

## Postcondiciones

- Los criterios de aceptación de la especificación quedan comprobados por tests y por la lista manual.

## Requisitos cubiertos

FR-ATTRACK-019, FR-ATTRACK-020, FR-ATTRACK-021.
