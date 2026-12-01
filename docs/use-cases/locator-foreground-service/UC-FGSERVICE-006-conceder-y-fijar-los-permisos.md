# UC-FGSERVICE-006: Conceder y fijar los permisos del locator en el despliegue

Especificación: `docs/specifications/locator-foreground-service/functional.md`.

## Actor

Operador que despliega el device, con un shell root (más adelante, el agente: #3).

## Precondiciones

- El locator está instalado en el device.
- El operador tiene `apps/locator/README.md`.

## Flujo principal

1. El operador abre `apps/locator/README.md` y encuentra la lista de permisos declarados: `ACCESS_FINE_LOCATION`,
   `ACCESS_COARSE_LOCATION`, `ACCESS_BACKGROUND_LOCATION`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_LOCATION`,
   `INTERNET`, `ACCESS_NETWORK_STATE`, `RECEIVE_BOOT_COMPLETED` y `POST_NOTIFICATIONS` (FR-FGSERVICE-007,
   FR-FGSERVICE-010).
2. Ejecuta con root los comandos exactos del README para conceder la ubicación precisa, aproximada y en segundo plano,
   y las notificaciones (FR-FGSERVICE-021).
3. Ejecuta con root los comandos del README que marcan esos permisos fijados por política (FR-FGSERVICE-021).
4. Comprueba su estado con el comando del README: todos concedidos y fijados (FR-FGSERVICE-021).
5. En Ajustes de Android ve que los permisos de la app no se pueden revocar y que no incluyen cámara, micrófono, SMS
   ni llamadas (FR-FGSERVICE-008, FR-FGSERVICE-021).

## Flujos alternativos

- **A1. Tras una actualización o un reinicio**: el agente vuelve a aplicar los mismos comandos (#3, fuera de esta
  especificación).

## Flujos de error

- **E1. Un permiso queda sin conceder**: el locator se comporta como en UC-FGSERVICE-005 y la pantalla de estado lo
  muestra como «no concedido».

## Postcondiciones

- La app tiene concedidos y fijados por política los permisos de ubicación y de notificaciones.
- La app no declara ningún permiso fuera de la lista de FR-FGSERVICE-007.

## Requisitos cubiertos

FR-FGSERVICE-007, FR-FGSERVICE-008, FR-FGSERVICE-010, FR-FGSERVICE-021.
