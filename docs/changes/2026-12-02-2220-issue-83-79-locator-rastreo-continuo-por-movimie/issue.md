# Issue #83 [#79] Locator: rastreo continuo por movimiento

Part of #79

**Outcome**
Desde el panel se ve por dónde ha ido el móvil a lo largo del día, gastando la menor batería posible, sin que nadie tenga que pedir ubicaciones.

**Situation**
Hoy el locator solo toma la ubicación bajo demanda. Decisiones Q1, Q2 y Q3 de #79: el rastreo está siempre activo, sin interruptor, y el punto llega al server en ≤ 1 min. La técnica de ahorro está en #79: reconocimiento de actividad, `PRIORITY_BALANCED_POWER_ACCURACY`, proveedor pasivo y geovalla de respaldo. Sin Play services, se usa `LocationManager` con `NETWORK_PROVIDER`.

**Visible behavior**
- Siempre que el servicio corre, la notificación permanente dice «rastreo activo».
- En movimiento, el recorrido del día recibe un punto al menos cada 5 min o cada 50 m, y cada punto llega al server en ≤ 1 min si hay red.
- Al detenerse queda un punto, y no hay más peticiones de ubicación hasta reanudar la marcha.
- Sin red, los puntos se encolan y se envían al volver, sin duplicados.
- «Actualizar ahora» sigue igual: fix de alta precisión inmediato.
- Tras reiniciar el móvil, el rastreo vuelve solo.

**Decision rules**
1. Rastreo activo siempre. No hay orden, ajuste ni botón que lo apague.
2. Parado = el reconocimiento de actividad dice `STILL`. En ese estado no hay ninguna petición de ubicación activa.
3. En movimiento: precisión equilibrada, intervalo ≤ 5 min, distancia mínima 50 m, entrega ≤ 1 min.
4. Los fixes que obtienen otras apps (proveedor pasivo) también se guardan.
5. Ningún log contiene coordenadas.

**Acceptance examples**
- Paseo de 20 min → al menos 4 puntos en el mapa de hoy, cada uno visible en ≤ 1 min tras tomarlo.
- Móvil sobre la mesa 1 h → un punto al detenerse, ninguna petición de ubicación activa durante la hora (`dumpsys location`).
- Sin red durante el paseo → los puntos aparecen al recuperar la red.

**Feature path**
1. En el móvil de referencia, caminar unos minutos con el panel abierto en el día de hoy: aparecen puntos nuevos al recargar.
2. Dejar el móvil quieto: `dumpsys location` no muestra peticiones activas del locator.

**Out of scope**
- GPS cuando la precisión es mala (caso de uso siguiente).
- Modo reducido con batería baja.
- Estado del rastreo en el panel.

**Depends on**
- #82 Agente: conceder el permiso de reconocimiento de actividad


## Comments by trusted authors

### redjhawk at 2026-12-02T22:25:22Z

Respuesta a la pregunta 1 (texto de la notificación): **b)**.

- En reposo, «Rastreo activo», que sustituye a «Atalaya activo».
- Durante un fix one-shot («Actualizar ahora»), sigue «Obteniendo la ubicación».

La comprobación manual del agente (`agent/README.md`, que busca «Atalaya activo») la actualizo yo fuera de la factoría.

