# UC-ANTITHEFT-013: Resolver los choques de una desactivación del móvil con renovaciones, el panel y la expiración

Especificación: `docs/specifications/anti-theft-mode/functional.md` (FR-ANTITHEFT-013, FR-ANTITHEFT-058 a
FR-ANTITHEFT-061, #228). Cambio sensible: requiere revisión humana.

## Actor

Device (simulado en las pruebas) que informa tarde de una desactivación; el server la resuelve contra lo que ya
registró.

## Precondiciones

- El server está en marcha con el reloj controlado por la prueba.
- El device está dado de alta con su huella.
- La activación ya tiene eventos registrados por el server antes de conocer la desactivación del móvil.

## Flujo principal

El device informa de una desactivación con `POST /anti-theft-status/{device}/deactivate` y el server aplica la regla:
**vale la que ocurrió antes**, y los eventos anteriores se conservan.

1. **Renovada después**: desactivada en el móvil a las 10:00, renovada en el panel a las 10:20, informada a las 10:30.
   El server la aplica: cerrada a las 10:00 (`ended_by` `device`). El `RENEWED` de las 10:20 sigue en `events`, después
   del `DEACTIVATED`; `ends_at` queda el de la renovación (FR-ANTITHEFT-058, FR-ANTITHEFT-013).
2. **Ya expirada**: expirada a las 10:30, a las 11:00 llega una de las 10:00. El server la aplica: `ended_at` 10:00,
   `end_reason` `DEACTIVATED`, `ended_by` `device`. El `EXPIRED` de las 10:30 sigue en `events` sin ser el cierre.
3. **Desactivada en el panel después**: desactivada en el panel a las 10:20, llega una del móvil de las 10:00. Pasa a
   ser el cierre por `device`; el `DEACTIVATED` de `panel` sigue en `events` sin ser el cierre.
4. En todos los casos el server responde `200 OK` con el estado para el device.

## Flujos alternativos

- **A1. Desactivada en el panel antes**: desactivada en el panel a las 9:50, llega una del móvil de las 10:00. No
  cambia nada: sigue cerrada a las 9:50 por `panel`, sin evento ni comando (FR-ANTITHEFT-059).
- **A2. Expirada antes**: fin a las 10:30 sin renovar, llega una del móvil de las 10:35. Sigue expirada a las 10:30
  (FR-ANTITHEFT-059).
- **A3. Activación nueva después**: desactivada en el móvil a las 10:00 y activada otra vez en el panel a las 10:10,
  el informe llega a las 10:30. La primera queda cerrada a las 10:00; la nueva sigue vigente con su `ends_at` y sus
  eventos sin cambios; la respuesta dice `active` `true` con el fin de la nueva (FR-ANTITHEFT-060).
- **A4. Peticiones simultáneas**: informes y acciones del panel para el mismo device dejan el estado de aplicarlos uno
  tras otro: nunca dos eventos de `device` del mismo tipo y hora, ni un cierre que no sea el de menor hora
  (FR-ANTITHEFT-067).
- **A5. Expiración posterior**: el server ya no expira una activación cuya desactivación del móvil se aplicó
  (FR-ANTITHEFT-058).

## Flujos de error

No hay: que el informe no se aplique es un resultado esperado (`200`, sin cambios).

## Postcondiciones

- Una activación tiene un solo cierre: el de menor hora (`ended_at`, `end_reason`, `ended_by`).
- Ningún evento registrado antes se ha quitado; los posteriores al cierre siguen en `events` por orden de `at`.
- Ningún `ended_at` queda fuera de `started_at`…`ends_at`.

## Requisitos cubiertos

FR-ANTITHEFT-013, FR-ANTITHEFT-058, FR-ANTITHEFT-059, FR-ANTITHEFT-060, FR-ANTITHEFT-061, FR-ANTITHEFT-067.
