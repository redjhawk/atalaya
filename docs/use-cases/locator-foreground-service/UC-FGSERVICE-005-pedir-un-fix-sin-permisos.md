# UC-FGSERVICE-005: Pedir un fix sin permiso de ubicación o de notificaciones

Especificación: `docs/specifications/locator-foreground-service/functional.md`.

## Actor

Agente (o el operador con un shell root). La persona del device ve la notificación, cuando la hay, y la pantalla de
estado.

## Precondiciones

- El locator está instalado.
- Al locator le falta el permiso de ubicación (precisa y aproximada) y tiene permiso de notificaciones.

## Flujo principal

1. El agente ejecuta desde un shell root `am start-foreground-service -n com.jorge.locator/.LocationService`
   (FR-FGSERVICE-005).
2. Mientras dura el one-shot pedido, la notificación «Obteniendo la ubicación» está visible (FR-FGSERVICE-018).
3. El one-shot no obtiene ninguna posición y la caché del último fix queda en exactamente `{ "error": "no_fix" }`
   (FR-FGSERVICE-018, FR-ONESHOT-009).
4. Al terminar el one-shot, el servicio se detiene y la notificación desaparece; no queda servicio funcionando hasta
   que haya permiso de ubicación y llegue otro arranque (la orden o el arranque del device) (FR-FGSERVICE-018).
5. La persona del device abre la pantalla de estado y ve la ubicación precisa como «no concedido» (FR-FGSERVICE-018,
   FR-LOCSTATUS-005).

## Flujos alternativos

- **A1. Sin permiso de notificaciones**: la notificación no se puede ver, así que el servicio no funciona sin ella. La
  orden deja `last.json` en exactamente `{ "error": "no_fix" }` sin pedir ninguna posición a la fuente de ubicación, y
  no queda servicio funcionando. La pantalla de estado muestra las notificaciones como «no concedido»
  (FR-FGSERVICE-019, FR-LOCSTATUS-005).
- **A2. Se concede el permiso que faltaba**: el despliegue o el agente lo concede (UC-FGSERVICE-006); el siguiente
  arranque sigue UC-FGSERVICE-001 o UC-FGSERVICE-002.

## Flujos de error

- **E1. La caché no se puede escribir**: el resultado del one-shot no queda en `last.json`, que conserva su contenido
  anterior completo; el servicio tampoco queda funcionando (FR-ONESHOT-010, FR-ONESHOT-012).

## Postcondiciones

- `last.json` contiene `{ "error": "no_fix" }` (salvo E1).
- No hay servicio de ubicación funcionando ni notificación del locator: el locator nunca funciona de forma oculta.

## Requisitos cubiertos

FR-FGSERVICE-005, FR-FGSERVICE-018, FR-FGSERVICE-019, FR-ONESHOT-009, FR-LOCSTATUS-005.
