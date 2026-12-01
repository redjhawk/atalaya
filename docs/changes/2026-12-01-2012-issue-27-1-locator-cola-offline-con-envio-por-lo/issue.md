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


### redjhawk at 2026-12-01T20:21:49Z

1. Identidad del device: el locator genera una sola vez un id `<uuid>-<nombre del aparato>` y lo guarda en su almacenamiento privado. El id debe cumplir la regla del server (`server/README.md`, «Device enrolment»): 1 a 64 caracteres `a-z`, `0-9` o `-`, sin empezar por `-`. El nombre del aparato se normaliza (minúsculas, cualquier otro carácter pasa a `-`, sin guiones repetidos ni al final) y se recorta para que el id no pase de 64. El certificado público del locator se podrá recuperar directamente de un fichero en el móvil, para darlo de alta con `atalaya-server device add`. La clave, el CSR y el certificado de cliente (mTLS) son de #28, no de esta issue: aquí el envío por lotes se prueba contra el servidor de prueba local, y en el device los reportes esperan en la cola (y caducan) hasta que #28 y #29 permitan enviar. La dirección del device API se aprovisiona en el despliegue, como dice #1.
2. 5000 elementos (fixes + muestras), descartando primero los más antiguos.
3. b) Reintentos automáticos con espera creciente: 30 s, 1 min, 2 min… hasta un máximo de 15 min. Además, un intento al volver la red, y el envío se intenta en el momento de producir cada reporte si hay red.
4. b) La pantalla muestra la hora del último lote confirmado con `200` («sin datos» si nunca hubo uno) y cuántos elementos quedan en la cola.


