# Issue #158 [#141] Ordenar una captura puntual desde el server por la conexión de comandos

Part of #141

**Outcome**
El server puede crear un comando de captura para un device (cola de comandos, conexión de comandos, ack). Solo lo crea el flujo del SOS o del modo antirrobo (#122); no hay botón ni ruta de panel para dispararlo a mano. Una orden produce una sola ráfaga, nunca captura continua.

**Acceptance**
- Comando con estados pending/sent/acked como los demás.
- Una orden duplicada no genera una segunda ráfaga.
- Sin ruta pública que cree el comando fuera de SOS/antirrobo.

**Component**: server. Requiere revisión humana (SOS).

## Comments by trusted authors

