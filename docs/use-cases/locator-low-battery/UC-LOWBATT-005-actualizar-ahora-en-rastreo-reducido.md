# UC-LOWBATT-005: «Actualizar ahora» en rastreo reducido

Especificación: `docs/specifications/locator-low-battery/functional.md` (issue #85).

## Actor

Persona del panel, que pulsa «Actualizar ahora» en el mapa del device. El locator recibe `REQUEST_LOCATION` y hace el
fix one-shot; la persona del device ve la notificación del servicio.

## Precondiciones

- El rastreo está en rastreo reducido, quieto o en movimiento (UC-LOWBATT-001, UC-LOWBATT-003).
- La notificación dice «Rastreo reducido: batería baja».
- El device tiene red y la conexión de comandos abierta (UC-WS-001).

## Flujo principal

1. La persona del panel pulsa «Actualizar ahora» (UC-REFRESH-001).
2. El locator recibe `REQUEST_LOCATION` y hace el fix one-shot inmediato, con la fuente de alta precisión, su tiempo
   límite, su reporte y su caché, igual que en rastreo normal (FR-LOWBATT-018, FR-TRACKING-016, UC-ONESHOT-001).
3. Mientras dura el fix one-shot, la notificación dice «Obteniendo la ubicación» (FR-LOWBATT-016).
4. El fix llega al server y la persona del panel lo ve en el mapa (UC-REFRESH-002).
5. Al terminar, el rastreo sigue en rastreo reducido, en el estado (quieto o en movimiento) que corresponda, y la
   notificación vuelve a «Rastreo reducido: batería baja» (FR-LOWBATT-016, FR-LOWBATT-018).

## Flujos alternativos

- **A1. Orden del shell root**: el operador pide el fix desde un shell root (UC-FGSERVICE-001) en lugar del panel.
  Siguen los pasos 2 a 5.
- **A2. La batería cambia durante el one-shot**: la persona enchufa el móvil mientras dura el fix. El one-shot sigue
  igual y no cambia el modo por sí mismo; al terminar, la notificación muestra el texto del modo en que esté el rastreo
  en ese momento, «Rastreo activo» (FR-LOWBATT-002, FR-LOWBATT-016, FR-LOWBATT-018).

## Flujos de error

- **E1. Sin ubicación a tiempo**: el one-shot usa la alternativa o produce un reporte sin ubicación como en rastreo
  normal (UC-ONESHOT-002, UC-ONESHOT-003); al terminar, la notificación vuelve al texto del modo.

## Postcondiciones

- El one-shot no cambia el modo del rastreo.
- Fuera del one-shot, el rastreo reducido sigue sin usar alta precisión ni el proveedor `gps` (FR-LOWBATT-009).

## Requisitos cubiertos

FR-LOWBATT-016, FR-LOWBATT-018.
