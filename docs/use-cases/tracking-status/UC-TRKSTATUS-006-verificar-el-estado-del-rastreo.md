# UC-TRKSTATUS-006: Verificar el estado del rastreo con tests, READMEs y la lista de comprobación

Especificación: `docs/specifications/tracking-status/functional.md` (issue #86).

## Actor

Desarrollador del server y del locator (o el operador antes de desplegar), en su máquina y, para la lista manual, en el
device de referencia con un shell root y el panel abierto.

## Precondiciones

- El repositorio está clonado; cargo y el entorno de Gradle del locator están preparados.
- No hay device ni emulador conectado para los tests de JVM.

## Flujo principal

1. El desarrollador abre `server/README.md` y encuentra el campo `tracking` de la muestra (valores, `since`, que es
   opcional) y su presencia en `sample` de `GET /status/{device}` (FR-TRKSTATUS-020).
2. Ejecuta los tests del server. Los tests de integración pasan y cubren FR-TRKSTATUS-001 a FR-TRKSTATUS-006, con la
   respuesta de `GET /status/{device}` para los cuatro estados, sin `tracking` y con una muestra anterior con `tracking`
   y la última sin él (FR-TRKSTATUS-017).
3. Abre `apps/locator/README.md` y encuentra el estado del rastreo que envía el locator: valores, prioridad y cuándo
   produce una muestra (FR-TRKSTATUS-021).
4. Ejecuta `assembleDebug lintDebug testDebugUnitTest`. Los tests de JVM pasan con fakes de la batería, del permiso de
   ubicación, del reconocimiento de actividad, de la fuente de ubicación y del reloj, y el servidor HTTP de prueba
   local, sin esperar tiempo real, y cubren los 7 puntos de FR-TRKSTATUS-018.
5. Ids, huellas, horas y valores de tests y ejemplos son de ejemplo evidentes, y las coordenadas son ficticias
   (FR-TRKSTATUS-019).
6. En el device de referencia sigue la lista de comprobación manual del README (FR-TRKSTATUS-021):
   1. deja el device quieto hasta que pase a quieto y abre el mapa: «Rastreo: parado desde HH:MM» con la hora de la
      parada;
   2. camina y recarga el mapa: «Rastreo: en movimiento»;
   3. `dumpsys battery set level 10` y `dumpsys battery unplug` y recarga el mapa: «Rastreo: reducido (batería baja)»;
      después `dumpsys battery reset`;
   4. revoca el permiso de ubicación y lanza la orden del shell root de FR-FGSERVICE-005; al recargar el mapa:
      «Rastreo: sin permiso de ubicación».
7. Restaura el permiso de ubicación (UC-FGSERVICE-006) y la batería al terminar.

## Flujos alternativos

Ninguno.

## Flujos de error

- **E1. Un test falla**: cargo o Gradle terminan con error y nombran el test; el desarrollador no despliega.
- **E2. Un test espera tiempo real** (p. ej. el minuto de plazo de la muestra de cambio de estado): incumple
  FR-TRKSTATUS-018 y no se acepta.
- **E3. Un punto de la lista manual no se cumple**: el desarrollador lo anota y no da el device por desplegado.

## Postcondiciones

- Server y locator compilan, pasan sus comprobaciones y sus tests del estado del rastreo.
- Tests, ejemplos y READMEs no contienen datos reales.

## Requisitos cubiertos

FR-TRKSTATUS-017, FR-TRKSTATUS-018, FR-TRKSTATUS-019, FR-TRKSTATUS-020, FR-TRKSTATUS-021.
