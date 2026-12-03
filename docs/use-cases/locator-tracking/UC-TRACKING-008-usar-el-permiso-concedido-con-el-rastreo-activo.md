# UC-TRACKING-008: Usar el reconocimiento de actividad concedido con el rastreo ya activo

Especificación: `docs/specifications/locator-tracking/functional.md` (#98).

## Actor

Locator, sin intervención de nadie. El agente (#82), o el operador desde un shell root, concede el permiso
`ACTIVITY_RECOGNITION`; Android da el reconocimiento de actividad y las lecturas de ubicación; el operador comprueba
con `dumpsys location` en un shell root que no hay peticiones activas.

## Precondiciones

- El servicio de ubicación arrancó sin el permiso `ACTIVITY_RECOGNITION` (p. ej. primera instalación de un locator que
  lo declara mientras el agente aún no lo ha concedido, o agente anterior a 0.2.0).
- El rastreo está activo y en movimiento, con una petición de ubicación activa (FR-TRACKING-010, UC-TRACKING-001).
- El device tiene Google Play services.

## Flujo principal

1. El agente concede `ACTIVITY_RECOGNITION` al locator. Nadie reinicia el servicio ni el device, nadie abre el
   locator y el servicio no recibe ninguna orden.
2. Como mucho 5 min después de la concesión, medidos con el reloj, el locator empieza a usar el reconocimiento de
   actividad (FR-TRACKING-025).
3. Mientras tanto el rastreo sigue en movimiento sin interrupción: no aparece otra notificación, sigue diciendo
   «Rastreo activo», no se pierde ni se duplica ningún punto ya guardado y hay una sola petición de ubicación activa
   del rastreo (FR-TRACKING-026, FR-TRACKING-024).
4. La persona deja el device sobre la mesa. El reconocimiento de actividad informa de `STILL` y el device pasa a
   quieto.
5. El locator guarda el punto de parada y cierra la petición de ubicación activa, como en UC-TRACKING-002, pasos 2 a 4
   (FR-TRACKING-007).
6. Mientras sigue quieto, `dumpsys location` no muestra peticiones activas de `com.jorge.locator` (FR-TRACKING-008).
   El punto de parada aparece en el mapa del día.
7. Cuando la persona vuelve a moverse, sigue UC-TRACKING-002, pasos 7 y 8 (FR-TRACKING-009).

## Flujos alternativos

- **A1. Llega una orden antes de los 5 min**: tras la concesión, el servicio recibe una orden (arranque desde un shell
  root o desde el agente, fix one-shot, `REQUEST_LOCATION` o «Actualizar ahora»). El locator empieza a usar el
  reconocimiento de actividad en ese momento, sin esperar al reloj, y el flujo sigue en el paso 3. La orden se atiende
  como siempre (UC-TRACKING-006) y el rastreo no se reinicia (FR-TRACKING-025, FR-TRACKING-026).
- **A2. El device ya está quieto al empezar a usarlo**: el primer `STILL` llega justo después del paso 2 y el flujo
  sigue en el paso 5.
- **A3. Sin Google Play services**: el permiso no cambia nada; el device nunca pasa a quieto y el rastreo sigue en
  movimiento (FR-TRACKING-010, UC-TRACKING-002 A1).

## Flujos de error

- **E1. Sin lectura para el punto de parada**: en el paso 5 no llega ninguna lectura válida en 30 s del reloj. No se
  guarda punto de parada, la petición termina igual y el flujo sigue en el paso 6 (UC-TRACKING-002 E1).
- **E2. El permiso se retira con el servicio funcionando**: Android mata el proceso del locator y el servicio vuelve
  como en FR-FGSERVICE-017 y FR-TRACKING-002, en movimiento y sin reconocimiento de actividad. Fuera de #98.

## Postcondiciones

- El locator usa el reconocimiento de actividad sin haber reiniciado el servicio; el device ya no queda en movimiento
  para siempre.
- Con el device quieto hay un punto de parada y ninguna petición de ubicación activa del locator.
- Nunca hubo más de una petición de ubicación activa del rastreo a la vez, ni puntos perdidos o duplicados.

## Requisitos cubiertos

FR-TRACKING-007, FR-TRACKING-008, FR-TRACKING-009, FR-TRACKING-010, FR-TRACKING-024, FR-TRACKING-025,
FR-TRACKING-026.
