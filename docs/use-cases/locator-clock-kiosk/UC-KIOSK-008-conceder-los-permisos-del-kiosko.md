# UC-KIOSK-008: Conceder los permisos del kiosko al desplegar

Especificación: `docs/specifications/locator-clock-kiosk/functional.md`.

## Actor

Operador.

## Precondiciones

- El operador tiene acceso root al device y `apps/locator/README.md`.

## Flujo principal

1. El operador instala el locator; el manifiesto añade a los permisos de FR-FGSERVICE-007 exactamente
   `SCHEDULE_EXACT_ALARM` y `SYSTEM_ALERT_WINDOW`.
2. Ejecuta con root los comandos del README para concederlos.
3. El kiosko se muestra desde segundo plano y los cambios de franja llegan a su hora.

## Flujos alternativos

- **A1. Sin `SCHEDULE_EXACT_ALARM`** (paso 3): los cambios de franja se aplican, pero pueden tardar más de 1 minuto.

## Flujos de error

- **E1. Sin `SYSTEM_ALERT_WINDOW`** (paso 3): el kiosko no se muestra y el ack de un `LOCK` es `error`.
- **E2. Otro permiso en el manifiesto**: el test del manifiesto falla.

## Postcondiciones

- El locator puede mostrar el kiosko a su hora; el agente no concede estos permisos (otra issue).

## Requisitos cubiertos

FR-KIOSK-026.
