# Preguntas — issue #25 (locator: esqueleto con pantalla de estado)

Las respuestas anteriores quedan recogidas en `docs/specifications/locator-status-screen/functional.md`
(FR-LOCSTATUS-001 a 011). Queda una:

1. **Qué sale del locator en el test con fuente de ubicación simulada y reloj inyectado.** La pantalla muestra el
   último fix como «sin datos» en esta issue, y el locator aún no envía nada, así que no hay una salida observable
   todavía. ¿Qué comportamiento fija ese primer test? Opciones:
   (a) **Fix one-shot con plazo**: se pide un fix; si la fuente devuelve una lectura antes de un plazo (medido con el
   reloj inyectado), sale un fix con `lat`, `lon`, `acc`, `ts` y `prov` de esa lectura; si no llega antes del plazo,
   sale «sin fix». Indica el plazo (p. ej. 30 s).
   (b) **Descartar lecturas viejas**: sale el fix de la lectura solo si su antigüedad según el reloj no supera un
   máximo (p. ej. 2 min); si la supera, «sin fix». Indica el máximo.
   (c) **Conversión simple**: dada una lectura, sale un fix con sus campos y `ts` tomado del reloj inyectado (no de
   la lectura). El reloj solo fija el `ts`.
   (d) Otra.
