# Especificaciones funcionales

- [device-enrolment](specifications/device-enrolment/functional.md): alta, sustitución y revocación de la huella de un device por línea de comandos (`FR-ENROL`).
- [telemetry-intake](specifications/telemetry-intake/functional.md): recepción de telemetría por el device API, autenticada por huella (`FR-TELEMETRY`).
- [telemetry-batch](specifications/telemetry-batch/functional.md): lote de fixes y muestras de batería y red en `POST /telemetry/{device}`, sin duplicar reenvíos (`FR-TELEMETRY-BATCH`).
- [location-map](specifications/location-map/functional.md): mapa del panel con la última posición y la traza por día, y consulta de fixes por rango (`FR-MAP`).
- [command-queue](specifications/command-queue/functional.md): cola de comandos; forzar actualización desde el panel, consulta y ack del device (`FR-COMMAND`).
- [device-status](specifications/device-status/functional.md): estado del device en el panel junto al mapa: batería, red y última vez visto (`FR-STATUS`).
- [command-websocket](specifications/command-websocket/functional.md): conexión de comandos por WebSocket; envío inmediato de comandos al device conectado, envío al reconectar y ack por la conexión (`FR-WS`).
- [refresh-button](specifications/refresh-button/functional.md): botón «Actualizar ahora» del mapa; indica si la petición se envió o quedó pendiente y muestra el fix nuevo al llegar (`FR-REFRESH`).
- [locator-status-screen](specifications/locator-status-screen/functional.md): pantalla de estado del locator, solo lectura: nombre y versión, permisos concedidos y huecos «sin datos» para alta y conexión; conversión de una lectura en un fix con el `ts` de la lectura (`FR-LOCSTATUS`).
- [locator-one-shot](specifications/locator-one-shot/functional.md): servicio de ubicación del locator que hace un fix one-shot con tiempo límite de 30 s, alternativa (última posición conocida de hasta 2 minutos o red), reporte sin ubicación con batería y red, y caché del último fix `last.json` (`FR-ONESHOT`).
- [locator-offline-queue](specifications/locator-offline-queue/functional.md): id del device generado en el locator y cola offline persistente con ID de cliente; envío en lotes al producir un reporte, al volver la red y con reintentos de espera creciente, borrado solo tras la confirmación del lote, reenvío sin duplicar, descarte de lo de más de 24 horas o por encima de 5000 elementos, lo más antiguo primero, y último envío y elementos en cola en la pantalla de estado (`FR-OFFQUEUE`).
- [retention](specifications/retention/functional.md): retención de 24 horas configurable; purga de fixes y muestras al arrancar y cada hora, sin tocar alta, último contacto ni comandos (`FR-RETENTION`).
