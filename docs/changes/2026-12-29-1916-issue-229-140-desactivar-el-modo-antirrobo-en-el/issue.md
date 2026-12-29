# Issue #229 [#140] Desactivar el modo antirrobo en el móvil con la credencial de Android

Part of #140

**Outcome**
Quien lleva el móvil puede desactivar el modo con su PIN, patrón o contraseña, y quien lo haya robado desbloqueado no.

**Situation**
#150 pone en el locator el botón para activar, sin forma de desactivar. #146 hace que el locator sepa si el modo está activo. #228 acepta en el server las desactivaciones y los intentos.

**Visible behavior**
- Con el modo activo, el locator ofrece desactivarlo → Android pide la credencial.
- Credencial superada → el modo se desactiva en el móvil y en el server.
- No superada o cancelada → el modo sigue activo y el intento queda en el historial.
- Sin bloqueo de pantalla configurado → explica que solo se puede desactivar desde el panel.
- Sin conexión → dice que no se puede y el modo sigue activo.

**Decision rules**
1. Solo valen PIN, patrón o contraseña; nunca huella ni cara.
2. El locator no lee, guarda, registra ni envía la credencial.
3. Cada vez que se abre la pantalla de credencial y no se supera cuenta como un intento. Las esperas tras varios fallos las gestiona Android.
4. Activar no pide credencial.
5. Al desactivarse, paran el rastreo de alta frecuencia y todo lo que dependa del modo.
6. No hay otra forma de desactivarlo desde el locator.

**Acceptance examples**
- Modo activo, PIN correcto → inactivo; historial: desactivado desde el móvil.
- Modo activo, cancelar → sigue activo; historial: un intento no superado.
- Móvil con huella registrada → pide PIN, patrón o contraseña.
- Móvil sin bloqueo de pantalla → no hay desactivación, solo la explicación.

**Feature path**
1. Activar el modo y abrir el locator.
2. Pulsar desactivar y cancelar → sigue activo.
3. Pulsar desactivar y superar la credencial → inactivo en el móvil y en el panel.

**Out of scope**
- Desactivar sin red (siguiente use case de #140).
- El PIN de alarma (#202).

**Documentation**
- `apps/locator/README.md`: cómo desactivar, por qué no vale la huella, qué pasa sin bloqueo de pantalla, que la credencial nunca sale de Android, y la verificación manual en el device.
- No hay `CHANGELOG.md` en el repositorio: ninguna entrada.

**Depends on**
- #228 Registrar en el server las desactivaciones hechas desde el móvil
- #146 Rastrear con alta frecuencia mientras el modo antirrobo está activo
- #150 Activar el modo antirrobo con un botón en la pantalla del locator


## Comments by trusted authors

