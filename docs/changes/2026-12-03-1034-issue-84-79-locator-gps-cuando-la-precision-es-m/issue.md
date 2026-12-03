# Issue #84 [#79] Locator: GPS cuando la precisión es mala

Part of #79

**Outcome**
En carretera o en el campo, sin Wi-Fi cerca, el recorrido sigue siendo fiable en lugar de saltar cientos de metros.

**Situation**
El rastreo usa Wi-Fi y celdas. Donde solo hay celdas el error puede ser de cientos de metros o más. Decisión de #79: precisión híbrida.

**Visible behavior**
- En movimiento, si un punto llega con `acc` > 100 m, los siguientes se piden con GPS.
- Tras 3 puntos seguidos con `acc` ≤ 50 m, o al detenerse, se vuelve a Wi-Fi y celdas.

**Decision rules**
1. El paso a GPS solo ocurre en movimiento. Parado, nunca queda el GPS encendido.
2. Umbrales de partida: 100 m para subir y 3 puntos ≤ 50 m para bajar.
3. En modo reducido (batería baja) nunca se usa GPS.

**Acceptance examples**
- Puntos con `acc` 40, 150 → el siguiente se pide con alta precisión.
- En GPS, puntos con `acc` 10, 12, 9 → el siguiente se pide con precisión equilibrada.
- En GPS, el móvil se detiene → se apagan las peticiones.

**Feature path**
1. Prueba con fuente de ubicación simulada: una secuencia de precisiones produce los cambios de prioridad esperados.

**Out of scope**
- Ajustar los umbrales tras la medición de consumo.

**Depends on**
- #83 Locator: rastreo continuo por movimiento


## Comments by trusted authors

