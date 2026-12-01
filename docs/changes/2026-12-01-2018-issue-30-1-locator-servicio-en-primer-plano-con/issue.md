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


