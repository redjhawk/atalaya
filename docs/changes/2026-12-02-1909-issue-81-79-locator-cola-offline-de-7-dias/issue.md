# Issue #81 [#79] Locator: cola offline de 7 días

Part of #79

**Outcome**
Un viaje de varios días sin datos móviles no pierde el recorrido: se sube entero al recuperar la red.

**Situation**
La cola offline del locator (#27) descarta lo no enviado a las 24 h. Decisión Q11 de #79: 7 días, a juego con la retención del server.

**Visible behavior**
- Un punto sin enviar de hace 6 días se envía al volver la red.
- Un punto sin enviar de más de 7 días se descarta, como hoy a las 24 h.

**Decision rules**
1. La caducidad de la cola es 7 días (168 h), contada como hoy.
2. El resto de la cola (orden, reintentos, sin duplicados) no cambia.
3. README del locator y OPERATIONS («Lo que no se envía en 24 h caduca») dicen 7 días.

**Acceptance examples**
- Elemento encolado hace 167 h, vuelve la red → se envía.
- Elemento encolado hace 169 h → se descarta y no se envía.

**Feature path**
1. Con el móvil en modo avión, pedir una ubicación; tras quitar el modo avión, el punto llega al server.

**Out of scope**
- Límite de tamaño de la cola, si no existe ya.

**Depends on**
- nada


## Comments by trusted authors

