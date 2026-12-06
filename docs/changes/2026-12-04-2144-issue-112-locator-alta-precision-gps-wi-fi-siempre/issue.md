# Issue #112 Locator: alta precisión (GPS + Wi-Fi) siempre en movimiento

Sigue a #79 y #89.

**Outcome**
El recorrido del día en el panel es preciso: en movimiento, cada punto refleja dónde estaba el móvil con un error de metros, no de decenas o cientos.

**Situation**
Desde #84 el rastreo en movimiento pide precisión equilibrada (Wi-Fi y celdas) y solo pasa a alta precisión tras un punto con `acc` > 100 m. En la práctica muchos puntos llegan con 30-100 m y el recorrido se ve impreciso. La medición de #89 da margen: el locator gastó 9 mAh en 22,5 h (≈ 0,3 % de batería al día) y el GPS estuvo encendido 8 min.

**Visible behavior**
- En movimiento, las peticiones del rastreo son siempre de alta precisión (el proveedor fusionado combina GPS, Wi-Fi, celdas y sensores).
- Al detenerse, el punto de parada se toma con alta precisión; después no queda ninguna petición activa hasta volver a moverse.
- Con batería baja (modo reducido, < 15 % sin cargar) todo sigue como ahora: sin GPS, un punto cada 15 min.

**Decision rules**
1. Sustituye la precisión híbrida de #84 (subir tras `acc` > 100 m, bajar tras 3 puntos ≤ 50 m): en movimiento no hay cambio de prioridad según la precisión.
2. Parado, nunca queda el GPS encendido: como mucho la petición del punto de parada, que termina al obtenerlo o tras un tiempo máximo.
3. En modo reducido nunca se usa alta precisión, tampoco para el punto de parada.
4. Sin Google Play services se mantiene el proveedor de red actual.
5. Los intervalos (5 min / 50 m en movimiento, ≤ 1 min de entrega) no cambian.

**Acceptance examples**
- El móvil empieza a moverse → la petición activa es de alta precisión.
- En movimiento, puntos con `acc` 8, 150, 12 → todas las peticiones siguen siendo de alta precisión, sin cambios.
- El móvil se detiene → se pide un punto de alta precisión para la parada; tras obtenerlo no queda ninguna petición activa.
- Modo reducido en movimiento → petición equilibrada cada 15 min, nunca alta precisión.

**Feature path**
1. Pruebas con fuente de ubicación y reconocimiento de actividad simulados: en movimiento la petición es de alta precisión; al parar, una petición de alta precisión para la parada y luego ninguna; en modo reducido, nunca alta precisión.
2. En el device de referencia (manual, el propietario): un día de uso normal con `dumpsys batterystats`, como en #89, y el recorrido en el panel.

**Out of scope**
- Cambios en el servidor o el panel.
- Cambiar los umbrales del modo reducido.

**Component**
Locator (`apps/locator/`).


## Comments by trusted authors

### redjhawk at 2026-12-04T22:10:14Z

Blocked by a factory bug, not by this change: with components declared, `factory setup` runs no component's `project_setup`, so the runner never fetched the locator's Gradle dependencies. Reported upstream: redjhawk/customfactory#67. This issue resumes once the factory is fixed and updated here.

### redjhawk at 2026-12-06T19:47:17Z

La dependencia ya está en `main`: la factoría 0.8.2 (PR #114) hace que `factory setup` ejecute el `project_setup` de cada componente, así que el runner baja las dependencias de Gradle del locator. Rama `ai-dev/issue-112` rebasada sobre `main`. Se puede reanudar en `implement`.

### redjhawk at 2026-12-06T20:11:10Z

Arreglado en `main` (#115): el `project_setup` del locator ya no falla cuando hay un test rojo, solo exige que compile sin red. Se puede reanudar en `implement`.

