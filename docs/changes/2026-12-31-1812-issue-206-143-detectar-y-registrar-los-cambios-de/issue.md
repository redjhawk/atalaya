# Issue #206 [#143] Detectar y registrar los cambios de SIM

Part of #143

**Outcome**
La familia sabe cuándo alguien ha retirado la SIM del móvil o ha puesto otra, aunque el modo antirrobo no esté activo, porque es la primera señal de un robo.

**Situation**
El use case 1 de #143 guarda lecturas en el historial del modo o en el general del device. Este slice vigila la SIM en el móvil siempre y lleva cada cambio al server.

**Visible behavior**
- **SIM retirada** → el móvil lo registra al momento; llega al server en cuanto haya conexión (p. ej. wifi).
- **SIM nueva** (distinta de la última conocida) → se registra con sus datos (ICCID, operador y número si los hay) y llega al server.
- **La misma SIM de vuelta** → se registra.
- El panel muestra cada cambio con su tipo y hora en el historial: el del modo antirrobo si está activo; si no, el historial general del device.

**Decision rules**
1. La vigilancia funciona siempre, con el modo activo o no, y sobrevive a un reinicio del móvil.
2. La SIM de referencia es la última conocida por el móvil; la primera SIM tras instalar el locator se registra como inicial, no como cambio.
3. Sin red, los cambios se guardan en el móvil y se envían en orden al recuperar la conexión.
4. Un cambio de SIM no activa el modo antirrobo.
5. Este slice no manda SMS ni llamadas (los avisos son el use case siguiente).

**Acceptance examples**
- Retirar la SIM sin red y conectar luego a wifi → el panel muestra «SIM retirada» con la hora real de la retirada.
- Poner otra SIM → «SIM nueva» con su ICCID.
- Volver a poner la SIM original → «la misma SIM de vuelta».
- Reiniciar el móvil con la misma SIM → no se registra ningún cambio.

**Feature path**
1. Con el modo desactivado, retirar la SIM del móvil → el historial general del device muestra «SIM retirada».
2. Poner otra SIM → «SIM nueva» con sus datos.
3. Volver a poner la original → «la misma SIM de vuelta».

**Out of scope**
- Avisos por SMS y llamada (use case siguiente).
- Activar el modo al cambiar la SIM.

**Documentation**
- `apps/locator/README.md`: la vigilancia de la SIM y su verificación manual en el device.
- `server/README.md`: los eventos de cambio de SIM y el historial general del device.
- No hay `CHANGELOG.md` en el repositorio: ninguna entrada.

**Depends on**
- #204 Pedir y mostrar la información del device en el panel


## Comments by trusted authors

