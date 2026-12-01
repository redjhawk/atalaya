# UC-FGSERVICE-004: Reanudar el servicio tras matar Android el proceso

Especificación: `docs/specifications/locator-foreground-service/functional.md`.

## Actor

Android, que mata el proceso del locator y vuelve a arrancar el servicio. La persona del device ve la notificación.

## Precondiciones

- El servicio de ubicación funciona, en reposo o con un one-shot en curso.
- El locator tiene permiso de ubicación y permiso de notificaciones.

## Flujo principal

1. Android mata el proceso del locator (por falta de memoria, por ejemplo); la notificación desaparece.
2. En cuanto Android lo permite, el servicio de ubicación vuelve a arrancar solo, sin orden del agente
   (FR-FGSERVICE-017).
3. Android muestra la notificación del servicio «Atalaya activo» (FR-FGSERVICE-001, FR-FGSERVICE-012).
4. El servicio queda en reposo: no hace un one-shot y `last.json` no cambia (FR-FGSERVICE-017).

## Flujos alternativos

- **A1. Había un one-shot en curso**: no se retoma; el servicio vuelve en reposo y `last.json` conserva su contenido
  anterior (FR-FGSERVICE-017, FR-ONESHOT-010). El agente puede pedir otro fix (UC-FGSERVICE-001).

## Flujos de error

- **E1. Sin permiso de ubicación al reanudarse**: no aparece ninguna notificación, no se hace one-shot, `last.json` no
  cambia y no queda servicio funcionando (FR-FGSERVICE-018).
- **E2. Sin permiso de notificaciones al reanudarse**: no se pide ninguna posición, no se hace one-shot, `last.json` no
  cambia y no queda servicio funcionando (FR-FGSERVICE-019).
- **E3. Parada con una herramienta de Android ajena al locator** (forzar detención, desinstalar): Android no deja que
  el servicio se reanude solo; vuelve con el siguiente arranque del device (UC-FGSERVICE-002) o cuando lo arranque el
  agente.

## Postcondiciones

- El servicio de ubicación funciona en reposo con su notificación «Atalaya activo» (salvo E1 a E3).
- `last.json` está igual que antes de matar el proceso.

## Requisitos cubiertos

FR-FGSERVICE-001, FR-FGSERVICE-012, FR-FGSERVICE-017, FR-FGSERVICE-018, FR-FGSERVICE-019.
