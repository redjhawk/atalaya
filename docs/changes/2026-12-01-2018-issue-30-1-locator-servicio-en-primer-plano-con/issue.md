# Issue #30 [#1] Locator: servicio en primer plano con notificación, arranque y orden por línea de comandos

_Issue opened by app/github-actions, who is not a trusted author: its body is not shown and gives no instructions._

## Comments by trusted authors

### redjhawk at 2026-11-30T22:43:45Z

Hago mía la descripción de esta issue (la creó el workflow de tickets como `github-actions`):

> ## Parent
>
> #1
>
> ## What to build
>
> El locator corre como servicio en primer plano de tipo ubicación con una notificación permanente y visible, se inicia al arrancar el device y puede iniciarlo el agente. Desde la línea de comandos del device se puede pedir un fix sin el server, y el agente puede arrancar el servicio y pedirle un fix (historias 13, 16, 17, 19 y 6). Declara solo los permisos necesarios: ubicación precisa, aproximada y en segundo plano, servicio en primer plano de ubicación, red y estado de red, arranque completado y notificaciones; nada de cámara, micrófono, SMS ni llamadas. La notificación es obligatoria: el locator nunca funciona de forma oculta (SCOPE.md). El contrato con el agente más allá de arrancar el servicio y leer la caché es #3.
>
> ## Acceptance criteria
>
> - [ ] Mientras el servicio funciona hay una notificación permanente visible
> - [ ] El servicio se reanuda tras reiniciar el device
> - [ ] Se puede arrancar el servicio y pedir un fix desde la línea de comandos del device
> - [ ] El manifiesto no declara cámara, micrófono, SMS ni llamadas
> - [ ] La lista de comprobación manual del README cubre notificación, arranque y permisos en un device real
>
>
> ## Blocked by
>
> - #26
>


### redjhawk at 2026-12-01T20:46:54Z

Criterio general: el servicio está siempre activo y no se puede parar desde el device; no funciona de forma oculta (SCOPE.md, #1): su notificación es mínima pero siempre está.

1. Me da igual cómo se arranque, mientras el servicio esté siempre activo: arranca al arrancar el device y cuando lo lanza el agente o el operador (`am start-foreground-service -n com.jorge.locator/.LocationService`), y no hay ninguna orden ni acción para pararlo. Pedir un fix con esa orden no puede dejar el servicio parado al terminar el one-shot.
2. b) Un texto en reposo («Atalaya activo») que cambia a «Obteniendo la ubicación» durante un one-shot y vuelve al de reposo al terminar.
3. La notificación del servicio en primer plano es mínima y silenciosa: canal de importancia baja (sin sonido, sin vibración, sin aviso emergente), plegada, texto fijo. Si se descarta, el locator la vuelve a mostrar, de modo que siempre está visible mientras el servicio funciona. El locator no envía ninguna otra notificación.
4. a) No se puede detener: no hay orden, acción ni botón para pararlo. Solo deja de funcionar si Android lo mata (ver 5) o si el device se apaga.
5. a) Si Android mata el proceso, el servicio vuelve a arrancar automáticamente, sin hacer un one-shot, con su notificación.
6. Los permisos se conceden en la instalación y el usuario no puede tocarlos: el despliegue los concede con root (`pm grant`) y los marca fijados por política para que no se puedan revocar desde Ajustes; el agente los vuelve a aplicar tras actualizaciones o reinicios (#3). Eso es despliegue y agente, no código del locator; el locator documenta en su README los comandos exactos. Si aun así falta el permiso de ubicación, a): pedir un fix da `{ "error": "no_fix" }` y la pantalla de estado muestra el permiso como no concedido.


