# Issue #228 [#140] Registrar en el server las desactivaciones hechas desde el móvil

Part of #140

**Outcome**
La familia ve en el historial del modo antirrobo cuándo se desactivó desde el móvil y cuándo alguien lo intentó sin conseguirlo.

**Situation**
#145 registra el ciclo del modo: hoy solo desactiva el panel, y el device solo consulta su estado. Este slice entrega el lado del server y se prueba con un device simulado. La credencial la comprueba Android en el móvil (siguiente use case); el server nunca la recibe.

**Visible behavior**
- El device informa de una desactivación → la activación queda cerrada, hecha desde el móvil, con la hora en que ocurrió.
- El device informa de un intento no superado → aparece en el historial con su hora; el modo sigue activo.
- Un device no identificado, o que informa sobre la activación de otro → rechazado; nada cambia.

**Decision rules**
1. Cuenta la hora real en el móvil, aunque el informe llegue más tarde.
2. La desactivación gana a cualquier renovación posterior a su hora; la renovación sigue en el historial.
3. Si la activación ya constaba como expirada y la desactivación fue anterior al fin, el historial se corrige: desactivada desde el móvil a su hora real.
4. Si el panel ya la había desactivado, vale la desactivación que ocurrió antes.
5. Un informe se aplica solo a la activación a la que se refiere, nunca a una posterior.
6. Repetir un informe no duplica nada.
7. Un intento no superado no cambia el modo ni genera avisos.
8. Una hora imposible (anterior a la activación o futura) no deja la activación con un cierre fuera de su duración.

**Acceptance examples**
- Activa desde las 9:30, el device informa a las 10:00 → cerrada a las 10:00, desde el móvil.
- Desactivada en el móvil a las 10:00, renovada en el panel a las 10:20, informada a las 10:30 → cerrada a las 10:00; la renovación se ve en el historial.
- Expirada a las 10:30, a las 11:00 llega una desactivación de las 10:00 → desactivada a las 10:00, no expirada.
- Desactivada en el panel a las 9:50, llega una de las 10:00 → sigue la de las 9:50.
- Desactivada en el móvil a las 10:00 y activada otra vez en el panel a las 10:10, el informe llega a las 10:30 → la nueva activación sigue activa.

**Feature path**
1. Activar el modo desde el panel.
2. El device simulado informa de un intento no superado → el historial lo muestra; el modo sigue activo.
3. El device simulado informa de una desactivación → el modo consta inactivo y el historial la muestra hecha desde el móvil.

**Out of scope**
- Pedir la credencial en el móvil (siguiente use case de #140).
- SMS y llamadas (#151) y la página del historial (#153).

**Documentation**
- `server/README.md`: cómo informa el device, qué hora cuenta y cómo se resuelven los choques.
- No hay `CHANGELOG.md` en el repositorio: ninguna entrada.

**Depends on**: nothing.


## Comments by trusted authors

