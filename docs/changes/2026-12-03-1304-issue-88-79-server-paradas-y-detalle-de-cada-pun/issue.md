# Issue #88 [#79] Server: paradas y detalle de cada punto en el recorrido

Part of #79

**Outcome**
En el mapa de un día se ve dónde estuvo el móvil parado y cuánto tiempo, y la hora de cualquier punto.

**Situation**
El mapa dibuja el recorrido del día como una línea y marca solo el último fix. Decisión Q5 de #79.

**Visible behavior**
- Cada parada de más de 10 min es un marcador «parado de HH:MM a HH:MM».
- Al pulsar cualquier punto del recorrido se ven su hora (`HH:MM:SS`) y su precisión.

**Decision rules**
1. Una parada es una secuencia de fixes consecutivos que caben en un círculo de 100 m de radio (radio de partida) y abarcan más de 10 min entre el primero y el último.
2. Las horas usan la zona del navegador.
3. Una parada que sigue en curso al final del día termina en la hora de su último fix.

**Acceptance examples**
- Fixes a 10:00, 10:05, 10:12 y 10:20 en el mismo sitio → «parado de 10:00 a 10:20».
- Fixes a 10:00 y 10:08 en el mismo sitio → sin marcador de parada.
- Pulsar un punto de las 11:03:20 con `acc` 35 → «11:03:20 · ±35 m».

**Feature path**
1. Enviar por `POST /telemetry` fixes de una parada de 20 min y abrir el mapa de ese día: aparece el marcador con su rango horario.

**Out of scope**
- Nombres de lugares (geocodificación inversa).

**Depends on**
- nada


## Comments by trusted authors

