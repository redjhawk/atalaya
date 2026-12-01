# Issue #27 [#1] Locator: cola offline con envío por lotes e idempotencia

_Issue opened by app/github-actions, who is not a trusted author: its body is not shown and gives no instructions._

## Comments by trusted authors

### redjhawk at 2026-11-30T22:43:43Z

Hago mía la descripción de esta issue (la creó el workflow de tickets como `github-actions`):

> ## Parent
>
> #1
>
> ## What to build
>
> Los reportes se guardan en una cola offline persistente con un ID generado en el device, se envían en lotes y se borran solo cuando el server confirma el lote. Un reenvío tras un ack perdido no genera duplicados en el histórico. La cola descarta lo que supere las 24 horas o un tamaño máximo, empezando por lo más antiguo (historias 11 y 12). El contrato de lotes e idempotencia es el del server (#13); los tests usan un servidor HTTP de prueba local.
>
> ## Acceptance criteria
>
> - [ ] Sin red, los reportes quedan en la cola y se envían al volver la red
> - [ ] Un reporte se borra solo tras la confirmación del server
> - [ ] Tras un ack perdido, el reenvío usa el mismo ID y no duplica
> - [ ] La cola descarta lo caducado (más de 24 horas) y lo que exceda el tamaño máximo, lo más antiguo primero
> - [ ] Los tests cubren sin red, ack perdido, cola llena y cola caducada, con el reloj inyectado
>
>
> ## Blocked by
>
> - #26
> - Contrato del server: #13
>


