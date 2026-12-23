# Issue #133 [#118] Filtrar llamadas con lista blanca local en el locator

Part of #118

**Outcome**
El locator corta las llamadas salientes y rechaza las entrantes de números fuera de la lista blanca, sin red. **Toca emergencias: requiere revisión humana.**

**Comportamiento**
- `CallScreeningService` con `ROLE_CALL_SCREENING`; guarda la última política recibida.
- Modos `OFF`, `ALL_CONTACTS` (por defecto al activar), `EXPLICIT_LIST`; números normalizados a E.164; contacto con varios números permite todos.
- Entrantes fuera de lista se rechazan sin sonar; números ocultos o privados se rechazan con la lista activa.
- Emergencias nunca pasan por el filtro. Sin registro de llamadas.
- Verificar en Android 14 que se pueden cortar salientes; si no, la alternativa `InCallService` se decide en la especificación técnica.

**Criterios de aceptación**
- Tests JVM con fakes de las decisiones de filtrado (saliente, entrante, oculto, emergencia, modo, región).

**Componente:** locator.

## Blocked by

- #131

## Comments by trusted authors

