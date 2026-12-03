# Issue #87 [#79] Server: mapa de hoy en vivo

Part of #79

**Outcome**
Con el mapa de hoy abierto se ve avanzar el recorrido sin recargar la página.

**Situation**
El mapa (#13, #14) carga los fixes del día una vez al abrir. Decisión Q6 de #79: cada 30 s con la pestaña visible.

**Visible behavior**
- Con el día de hoy seleccionado y la pestaña visible, el mapa pide los fixes nuevos cada 30 s y los añade al recorrido. El último punto y su precisión se actualizan.
- Con la pestaña oculta no hace peticiones; al volver a ser visible, pide al momento.
- Con otro día seleccionado no hay refresco.

**Decision rules**
1. Intervalo de 30 s, solo con hoy seleccionado y `document.visibilityState === 'visible'`.
2. Pide solo lo nuevo desde el último fix mostrado.
3. Un fallo del refresco no borra lo que ya se ve; el siguiente intento vuelve a pedir.
4. La espera de «Actualizar ahora» sigue igual.

**Acceptance examples**
- Llega un fix nuevo al server → en ≤ 30 s aparece en el mapa abierto, sin recargar.
- Pestaña oculta 5 min → 0 peticiones a `/locations/` en ese tiempo.
- Día anterior seleccionado → 0 peticiones periódicas.

**Feature path**
1. Abrir el mapa de hoy, enviar un fix por `POST /telemetry` y ver que aparece sin recargar.

**Out of scope**
- Push del server (WebSocket al panel).

**Depends on**
- nada


## Comments by trusted authors

### redjhawk at 2026-12-03T06:15:20Z

Pasos 1 y 5 del feature path: **saltarlos en la verificación**. Necesitan un navegador. Los cubre el test de navegador **TC-130** (`server/tests/live_map_browser.rs::tc_130_a_fix_sent_through_the_device_api_appears_without_reloading`), que hace ese mismo recorrido en Chromium dentro de la suite. Los pasos 2 a 4 ya pasaron con curl.

