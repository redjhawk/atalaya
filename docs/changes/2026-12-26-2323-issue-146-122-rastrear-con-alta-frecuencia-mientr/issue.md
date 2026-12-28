# Issue #146 [#122] Rastrear con alta frecuencia mientras el modo antirrobo está activo

Part of #122

**Outcome**
Mientras hay una activación vigente, el locator envía un fix de alta precisión cada 30 s, esté o no en movimiento, y vuelve al rastreo normal al desactivarse o expirar. El server entrega al device el estado del modo por el canal de comandos/estado existente.

**Acceptance**
- Con el modo activo, el locator emite fixes cada 30 s aunque la actividad sea estática.
- Al desactivarse o expirar, se restablece la cadencia normal.
- Los fixes se ven en el histórico y el mapa del panel.
- Test JVM con fakes de localización, reloj y servidor local.

**Notes**
Respeta ADR 0006 y 0005 (el rastreo sigue sin interruptor ni modo oculto).

## Blocked by

- #145

## Comments by trusted authors

### redjhawk at 2026-12-28T07:42:36Z

Respuestas del propietario (2026-12-28):

1. **a)** El server crea un comando de aviso al activar, renovar y desactivar; el locator consulta su estado al recibirlo, al arrancar el servicio y al reconectar. Sin consulta periódica. Con el device conectado, como máximo **60 segundos** entre activar en el panel y el primer punto de alta frecuencia. Corrige la exclusión «comandos al device» de `FR-ANTITHEFT`.
2. **c)** Alta frecuencia hasta el **5 %** de batería. Por debajo del 5 % y sin cargar, rastreo reducido. Cargando, siempre alta frecuencia.
3. **a)** El texto de la notificación no cambia: no debe revelar que el modo está activo. Tampoco debe hacerlo de otra forma la notificación.
4. **a)** Valor nuevo de `tracking`, «Rastreo: antirrobo» en el panel, con prioridad tras `no_permission`; el locator produce una muestra al entrar y al salir. Por debajo del 5 % sin cargar se muestra `reduced`.
5. **a)** El locator guarda el último estado conocido (`ends_at`) y, tras un reinicio o la muerte del proceso, retoma la alta frecuencia hasta ese fin aunque no haya red. Los puntos se guardan y se envían al recuperarla, y entonces se ajusta a lo que diga el server.
6. **a)** Sin Google Play services, proveedor `gps` de la plataforma cada 30 s, solo en alta frecuencia. Fuera del modo antirrobo sigue `FR-HIACC-009`.

El locator todavía no puede desactivar el modo desde el móvil; eso llega con #229 y #230.


### redjhawk at 2026-12-28T08:05:48Z

Conflicto del PR #235 resuelto: `main` está integrado en la rama. Cambios respecto a la spec original:

- Los identificadores de #146 en `anti-theft-mode` se han renumerado, porque #224 y #150 ya usaban los mismos: `FR-ANTITHEFT-044` a `051`, `TS-ANTITHEFT-023` a `028`, `UC-ANTITHEFT-010` y `011`.
- `FR-ANTITHEFT-044` incluye ahora la activación hecha **desde el device** (#150): también crea `ANTI_THEFT_CHANGED`. Sin esto, activar con el botón del móvil no ponía en marcha la alta frecuencia. Caso de prueba nuevo: TC-073.
- La parte del server necesita la ruta de activar de #232.

Continúa desde `split`.


