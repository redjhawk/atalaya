# UC-FGSERVICE-002: Iniciar el servicio al arrancar el device

Especificación: `docs/specifications/locator-foreground-service/functional.md`.

## Actor

Android, que entrega el aviso de arranque completado. La persona del device ve la notificación del servicio.

## Precondiciones

- El locator está instalado y tiene permiso de ubicación y permiso de notificaciones.
- El device se reinicia o se enciende.

## Flujo principal

1. Android termina de arrancar y entrega al locator el aviso de arranque completado (FR-FGSERVICE-004).
2. Sin abrir el locator ni ejecutar ninguna orden, el servicio de ubicación arranca como servicio en primer plano de
   tipo ubicación (FR-FGSERVICE-002, FR-FGSERVICE-004).
3. Android muestra la notificación del servicio «Atalaya activo», silenciosa y sin botones ni acciones
   (FR-FGSERVICE-001, FR-FGSERVICE-012, FR-FGSERVICE-013).
4. El servicio queda en reposo: no hace un one-shot ni pide ubicación, y `last.json` no cambia (FR-FGSERVICE-004).

## Flujos alternativos

- **A1. El agente arranca el servicio después**: la orden de UC-FGSERVICE-001 no crea otro servicio ni otra
  notificación y hace el one-shot pedido (FR-FGSERVICE-003, FR-FGSERVICE-006).

## Flujos de error

- **E1. Sin permiso de ubicación**: no aparece ninguna notificación, no se hace one-shot, `last.json` no cambia y no
  queda servicio funcionando (FR-FGSERVICE-018).
- **E2. Sin permiso de notificaciones**: no se pide ninguna posición, no se hace one-shot, `last.json` no cambia y no
  queda servicio funcionando (FR-FGSERVICE-019).
- **E3. El locator se paró antes con una herramienta de Android ajena** (forzar detención en Ajustes): fuera del
  alcance del locator; el servicio vuelve con este arranque del device o cuando lo arranque el agente.

## Postcondiciones

- El servicio de ubicación funciona en reposo con su notificación «Atalaya activo» (salvo E1 y E2).
- `last.json` está igual que antes del arranque.

## Requisitos cubiertos

FR-FGSERVICE-001, FR-FGSERVICE-002, FR-FGSERVICE-004, FR-FGSERVICE-012, FR-FGSERVICE-013, FR-FGSERVICE-018,
FR-FGSERVICE-019.
