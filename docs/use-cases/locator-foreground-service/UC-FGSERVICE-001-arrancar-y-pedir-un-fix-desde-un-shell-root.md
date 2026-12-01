# UC-FGSERVICE-001: Arrancar el servicio y pedir un fix desde un shell root

Especificación: `docs/specifications/locator-foreground-service/functional.md`.

## Actor

Agente (o el operador con un shell root). La persona del device solo ve la notificación del servicio.

## Precondiciones

- El locator está instalado; no hace falta que esté abierto ni que se haya abierto antes.
- El locator tiene permiso de ubicación y permiso de notificaciones.
- No hace falta el server.

## Flujo principal

1. El agente ejecuta desde un shell root `am start-foreground-service -n com.jorge.locator/.LocationService`
   (FR-FGSERVICE-005).
2. El servicio de ubicación arranca como servicio en primer plano de tipo ubicación; `dumpsys activity services
   com.jorge.locator` lo muestra con tipo `location` (FR-FGSERVICE-002).
3. Android muestra la notificación del servicio, en español, con el texto «Obteniendo la ubicación», sin sonido,
   vibración ni aviso emergente, sin datos aparte de su texto y sin botones ni acciones (FR-FGSERVICE-001,
   FR-FGSERVICE-012, FR-FGSERVICE-013).
4. El locator hace el fix one-shot pedido por la orden (FR-FGSERVICE-006, FR-ONESHOT-018), con fix a tiempo, con la
   alternativa o sin ubicación (UC-ONESHOT-001, UC-ONESHOT-002, UC-ONESHOT-003).
5. El one-shot termina: reporte producido y caché del último fix escrita o intentada. `last.json` tiene el resultado
   (FR-FGSERVICE-006, FR-ONESHOT-008, FR-ONESHOT-009).
6. La misma notificación vuelve a «Atalaya activo», sin crear otra y sin sonar (FR-FGSERVICE-012, FR-FGSERVICE-013).
7. El servicio sigue funcionando en reposo; no pide ubicación mientras está en reposo (FR-FGSERVICE-016,
   FR-ONESHOT-019).
8. El agente lee el resultado con `cat /data/data/com.jorge.locator/files/last.json` (FR-FGSERVICE-006,
   UC-ONESHOT-004).

## Flujos alternativos

- **A1. El servicio ya funciona en reposo**: la orden no crea un segundo servicio ni otra notificación; la notificación
  existente pasa a «Obteniendo la ubicación» y el flujo sigue en el paso 4 (FR-FGSERVICE-003, FR-FGSERVICE-006).
- **A2. Orden repetida durante un one-shot en curso**: no empieza otro one-shot ni aparece otra notificación; el
  one-shot en curso produce un único reporte y una única escritura de la caché (FR-FGSERVICE-003, FR-FGSERVICE-006,
  FR-ONESHOT-021).
- **A3. Orden con otra acción o datos adicionales**: el servicio arranca y nunca se detiene por ello
  (FR-FGSERVICE-016).
- **A4. Sin permiso de ubicación o sin permiso de notificaciones**: continúa en UC-FGSERVICE-005.

## Flujos de error

- **E1. La caché no se puede escribir**: el reporte se produce igual; la notificación vuelve a «Atalaya activo» y el
  servicio queda en reposo, no parado (FR-FGSERVICE-016, FR-ONESHOT-012).

## Postcondiciones

- El servicio de ubicación funciona en reposo con una única notificación del locator, «Atalaya activo».
- `last.json` tiene el resultado del one-shot (salvo E1).
- El locator no ha mostrado ninguna otra notificación (FR-FGSERVICE-015) ni ha contactado con el server.

## Requisitos cubiertos

FR-FGSERVICE-001, FR-FGSERVICE-002, FR-FGSERVICE-003, FR-FGSERVICE-005, FR-FGSERVICE-006, FR-FGSERVICE-012,
FR-FGSERVICE-013, FR-FGSERVICE-015, FR-FGSERVICE-016, FR-ONESHOT-012, FR-ONESHOT-018, FR-ONESHOT-019,
FR-ONESHOT-021.
