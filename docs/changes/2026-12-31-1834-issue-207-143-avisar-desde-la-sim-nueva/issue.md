# Issue #207 [#143] Avisar desde la SIM nueva

Part of #143

**Outcome**
Si alguien pone otra SIM en el móvil, la familia recibe al momento un SMS con la ubicación y una llamada desde esa SIM, y así conoce el número de quien la ha puesto.

**Situation**
El use case 3 de #143 detecta y registra los cambios de SIM. #151 crea los números de aviso configurados en el panel y el envío de SMS y llamadas desde el móvil.

**Visible behavior**
- Al detectar una **SIM nueva**, el móvil manda a cada número configurado un SMS con la última ubicación y hace una llamada, **desde la SIM nueva**.
- Al retirar la SIM o al volver la misma SIM, no se avisa (solo se registra).
- El aviso no se ve en el móvil: sin notificación ni rastro en Mensajes.
- Cada aviso enviado, o fallido, queda en el historial.

**Decision rules**
1. Se avisa también con el modo antirrobo desactivado.
2. Sin números configurados, el cambio se registra y el panel indica que no hay destinatarios.
3. Si el SMS o la llamada fallan (p. ej. SIM sin saldo), queda registrado el fallo; no se reintenta en bucle.

**Acceptance examples**
- Poner una SIM nueva con dos números configurados → los dos reciben un SMS con la ubicación y una llamada desde la SIM nueva.
- Retirar la SIM → ningún SMS.
- Volver la misma SIM → ningún SMS.
- SIM nueva sin saldo → el historial muestra el aviso fallido.

**Feature path**
1. Configurar un número de aviso en el panel.
2. Poner otra SIM en el móvil → ese número recibe el SMS con la ubicación y la llamada desde el número de la SIM nueva.

**Out of scope**
- Pedir el número por SMS desde el panel (use cases 5 y 6 de #143).

**Documentation**
- `apps/locator/README.md`: el aviso por SIM nueva y su verificación manual.
- No hay `CHANGELOG.md` en el repositorio: ninguna entrada.

**Depends on**
- #206 Detectar y registrar los cambios de SIM
- #151 Avisar por SMS con ubicación y llamada a los números configurados del device


## Comments by trusted authors

