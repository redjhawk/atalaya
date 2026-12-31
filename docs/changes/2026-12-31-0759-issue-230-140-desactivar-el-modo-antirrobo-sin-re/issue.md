# Issue #230 [#140] Desactivar el modo antirrobo sin red

Part of #140

**Outcome**
Quien lleva el móvil puede desactivar el modo aunque no haya cobertura, y la familia lo sabe en cuanto vuelve la red.

**Situation**
#229 desactiva solo con conexión. El server ya acepta informes atrasados con su hora real (#228).

**Visible behavior**
- Sin conexión y credencial superada → el modo se desactiva al instante; el locator indica que falta informar al server.
- Vuelve la red → se envían la desactivación y los intentos pendientes.

**Decision rules**
1. Lo pendiente se envía con la hora en que ocurrió y sobrevive a un reinicio del locator o del móvil.
2. Hasta que se envíe, el modo no se vuelve a encender en el móvil por esa misma activación, aunque el server la dé por activa o renovada.
3. Una activación nueva del panel sí lo enciende.
4. Los intentos no superados sin red también se guardan y se envían.

**Acceptance examples**
- Sin red, credencial superada a las 10:00 → inactivo a las 10:00; con red a las 10:30, el historial muestra las 10:00.
- Igual, con renovación del panel a las 10:20 → el móvil sigue inactivo.
- Igual, reiniciando el móvil antes de recuperar la red → sigue inactivo y lo pendiente se envía.

**Feature path**
1. Con el modo activo, quitar la red y desactivar con la credencial → inactivo.
2. Reiniciar el locator → sigue inactivo.
3. Devolver la red → el panel muestra la desactivación con su hora real.

**Out of scope**
- Activar sin red.

**Documentation**
- `apps/locator/README.md`: qué ocurre al desactivar sin red y cuándo lo ve el panel.
- No hay `CHANGELOG.md` en el repositorio: ninguna entrada.

**Depends on**
- #229 Desactivar el modo antirrobo en el móvil con la credencial de Android


## Comments by trusted authors

