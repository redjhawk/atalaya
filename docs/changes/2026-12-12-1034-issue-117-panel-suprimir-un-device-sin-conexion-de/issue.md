# Issue #117 Panel: suprimir un device sin conexión desde hace más de 7 días, con todos sus datos

**Outcome**
El operador puede quitar del panel un device que ya no se usa. No queda ningún dato suyo en el server, y su certificado deja de valer para hablar con la API.

**Situation**
Hoy un device dado de alta se queda para siempre en el listado de devices aunque lleve semanas sin conectar (móvil cambiado, reinstalado con otro id del device, retirado). Solo se puede revocar por línea de comandos (`atalaya-server device revoke <id>`), que deja el device sin huella pero conserva su alta, fixes, muestras y comandos.

**Visible behavior**
- En el listado de devices, cada device cuya última vez visto tenga más de 7 días muestra una acción **Suprimir**.
- Los devices vistos en los últimos 7 días no la muestran, y el server rechaza la supresión aunque se pida directamente.
- Antes de suprimir, el panel pide confirmación con el nombre del device y avisa de que se borra todo y no se puede deshacer.
- Tras confirmar, el device desaparece del listado y su mapa ya no existe (404).
- Si el device vuelve a conectar con su certificado, el server lo rechaza como a un device sin alta.

**Decision rules**
1. Solo se puede suprimir un device con más de 7 días desde su última vez visto (`últimoContacto`). Un device que nunca ha contactado cuenta desde su alta.
2. La supresión borra todo lo del device en el server, en una sola transacción: el alta, la huella, los fixes, las muestras, los comandos y sus acks. Si algo falla, no se borra nada.
3. La huella del certificado se borra con el alta. Una petición con ese certificado se rechaza igual que una sin alta.
4. Revocar el certificado en la CA de Cloudflare (ADR 0003) no lo hace el server, porque no tiene credenciales de Cloudflare. El panel recuerda al operador que lo haga, y `docs/OPERATIONS.md` explica cómo.
5. Solo se suprime desde el panel, tras login, y con una petición protegida igual que el resto de acciones del panel. El device API no puede suprimir.
6. El mismo device se puede volver a dar de alta después, como uno nuevo y sin datos anteriores.
7. Si el device tiene una conexión de comandos abierta, se cierra.

**Acceptance examples**
- Device visto hace 8 días → aparece **Suprimir**; tras confirmar, desaparece del listado y la base de datos no tiene filas suyas en ninguna tabla.
- Device visto hace 6 días → no aparece **Suprimir**; un `POST` directo de supresión → rechazado, sin borrar nada.
- Device suprimido intenta `POST /telemetry/{device}` con su certificado → rechazado como device sin alta.
- Device dado de alta hace 10 días que nunca conectó → se puede suprimir.
- Fallo a mitad de la supresión → el device y todos sus datos siguen intactos.

**Feature path**
1. Pruebas del server con base de datos de prueba y reloj controlado: regla de los 7 días, borrado completo en todas las tablas, atomicidad y rechazo posterior de la huella.
2. En el server en marcha: dar de alta un device de prueba con datos y última vez visto hace 8 días, suprimirlo desde el panel y comprobar el listado, el mapa y el rechazo de su huella.

**Out of scope**
- Revocar el certificado en Cloudflare desde el server (no tiene credenciales de Cloudflare).
- Supresión automática de devices inactivos.
- Supresión por línea de comandos.
- Cambios en el locator o en el agente.


## Comments by trusted authors

