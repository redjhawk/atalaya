# Issue #196 [#118 › #133] Emergency return window starts at dial time, not at call end

**Problem:** `CallScreener.decide()` (`apps/locator/app/src/main/java/com/jorge/locator/calls/CallScreener.kt:58`) opens the 5-minute return window when the outgoing emergency call is screened, so calls longer than 5 minutes leave no window after hang-up (FR-CALLSCREEN-011).

**Suggested work:** owner decides between a permission-free platform signal for call end (if one exists), a longer window from dial time, or amending FR-CALLSCREEN-011; add a test for an emergency call longer than 5 minutes.

**If left as is:** After an outgoing emergency call longer than 5 minutes, a callback from emergency services is rejected by the locator when the restriction is active (only the platform's own emergency-callback handling protects it).

Part of #133. From review finding R1-01 on #195 (`docs/changes/2026-12-23-1606-issue-133-118-filtrar-llamadas-con-lista-blanca-l/followups.md`).

## Comments by trusted authors

### redjhawk at 2026-12-25T23:37:31Z

Pongo `factory-hold` mientras el propietario contesta las preguntas, para que la cola siga con otras peticiones. Al contestar, quitad la etiqueta.

### redjhawk at 2026-12-28T08:03:47Z

Respuestas del propietario (2026-12-28):

1. **a)** Ventana de **2 horas contadas desde que se marca** la llamada de emergencia, sin permisos nuevos. Sustituye a los 5 minutos desde el final en `FR-CALLSCREEN-011`. Durante la ventana no se rechaza ninguna entrante, tampoco con número oculto. Otra llamada de emergencia dentro de la ventana la reinicia desde ese momento. Se acepta que una llamada de más de 2 horas no deje ventana al colgar.
2. **b)** La ventana se conserva tras reiniciar el locator o el device. Se guarda **solo la hora a la que termina**: ni número, ni sentido, ni ningún otro dato. No se envía a ningún destino y se borra al terminar la ventana. Es la única excepción a `FR-CALLSCREEN-018`.
3. No aplica: solo valía para 1(b) y 1(c).


