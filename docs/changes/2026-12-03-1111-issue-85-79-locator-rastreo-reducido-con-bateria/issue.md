# Issue #85 [#79] Locator: rastreo reducido con batería baja

Part of #79

**Outcome**
Con poca batería el móvil sigue dando un recorrido aproximado sin agotarse antes de tiempo.

**Situation**
Decisiones Q4 y Q9 de #79: con poca batería se reduce, no se pausa.

**Visible behavior**
- Con batería < 15 % y sin cargar: un punto cada 15 min, sin GPS, entregado en ≤ 15 min. La notificación dice «rastreo reducido: batería baja».
- Al ponerlo a cargar, o con batería ≥ 20 %, vuelve al rastreo normal y la notificación a «rastreo activo».
- «Actualizar ahora» sigue funcionando igual en modo reducido.

**Decision rules**
1. Entra en reducido con < 15 % y sin cargar. Sale al cargar o con ≥ 20 %. El hueco evita oscilar.
2. En reducido nunca se usa GPS en el rastreo.
3. Parado sigue sin haber peticiones, también en reducido.

**Acceptance examples**
- 14 %, sin cargar, en movimiento → un punto cada 15 min y la notificación «rastreo reducido: batería baja».
- 14 % y se enchufa → rastreo normal.
- 17 % tras haber bajado a 14 % → sigue reducido; 20 % → normal.

**Feature path**
1. Con `dumpsys battery set level 10` y `unplug`, la notificación pasa a «rastreo reducido»; con `dumpsys battery reset`, vuelve a «rastreo activo».

**Out of scope**
- Otros modos de ahorro del sistema.

**Depends on**
- #83 Locator: rastreo continuo por movimiento


## Comments by trusted authors

