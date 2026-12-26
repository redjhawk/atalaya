# Issue #155 [#141] Recibir y registrar una ráfaga de captura en el server

Part of #141

**Outcome**
El device API acepta la subida de una ráfaga (foto frontal, foto trasera, audio de 30 s) con fecha, hora y ubicación, y la registra asociada al device identificado por su huella (ADR 0003). La ruta existe solo en el listener del device (8080). Rechaza subidas de un device sin alta.

**Acceptance**
- Subida válida: queda registrada la ráfaga con sus archivos, fecha, hora y fix.
- Device desconocido: rechazo, sin registro.
- La ubicación de la ráfaga puede llegar antes que los archivos y se registra primero.
- La ruta no existe en el panel (8081).

**Component**: server. Sin credenciales ni ubicaciones reales en tests.

## Comments by trusted authors

