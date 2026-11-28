# Casos de uso

## device-status (`FR-STATUS`)

Especificación: [device-status](../specifications/device-status/functional.md).

- [UC-STATUS-001](device-status/UC-STATUS-001-ver-estado-junto-al-mapa.md): ver el estado del device junto al mapa.
- [UC-STATUS-002](device-status/UC-STATUS-002-consultar-estado-por-ruta.md): consultar el estado de un device por
  `GET /status/{device}`.
- [UC-STATUS-003](device-status/UC-STATUS-003-registrar-ultimo-contacto.md): registrar el último contacto del
  device al aceptar su telemetría.

FR-STATUS-023 (documentación de la ruta en `server/README.md`) no tiene comportamiento visible para el usuario y no
pertenece a ningún caso de uso.
