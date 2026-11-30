# Issue #25 [#1] Locator: esqueleto con pantalla de estado, tests de JVM y CI

_Issue opened by app/github-actions, who is not a trusted author: its body is not shown and gives no instructions._

## Comments by trusted authors

### redjhawk at 2026-11-30T22:43:38Z

Hago mía la descripción de esta issue (la creó el workflow de tickets como `github-actions`):

> ## Parent
>
> #1
>
> ## What to build
>
> El locator existe como proyecto Android que compila, pasa lint y ejecuta tests de JVM en CI en los PR que tocan el componente. Muestra una pantalla de estado mínima (alta y conexión, todavía sin datos reales). La fuente de ubicación y el reloj quedan detrás de interfaces sustituibles, y un primer test fija el patrón: dado lo que devuelve una fuente de ubicación simulada, qué sale del locator, sin esperar tiempo real. El server usa el mismo criterio en sus tests.
>
> ## Acceptance criteria
>
> - [ ] El proyecto compila y pasa lint con Gradle
> - [ ] Un test de JVM de comportamiento externo usa una fuente de ubicación simulada y un reloj inyectado
> - [ ] El CI ejecuta compilación, lint y tests en los PR que tocan el componente
> - [ ] El README del componente describe cómo ejecutar los tests y contiene el esqueleto de la lista de comprobación manual
>
>
> ## Blocked by
>
> None (can start immediately)
>

Respuestas a las preguntas:

1. (c): nombre y versión de la app; estado de los permisos (ubicación precisa, en segundo plano, notificaciones) como concedido / no concedido; y, para el alta y la conexión, último fix, último envío al server y canal de comandos, mostrados como «sin datos» hasta que otras issues los rellenen.
2. Solo lectura en esta issue.
3. Se leen al abrir la pantalla y en `onResume`; nada en vivo.
4. Español.
5. (a), y además el test que pide la issue: dada una fuente de ubicación simulada y un reloj inyectado, qué sale del locator, sin esperar tiempo real.
6. La CI ya está cubierta por #61; esta issue no necesita tocarla.


### redjhawk at 2026-11-30T22:50:33Z

(c) Conversión simple: dada una lectura de la fuente simulada, sale un fix con sus campos (`lat`, `lon`, `acc`, `prov`) y `ts` tomado del reloj inyectado. El plazo y la alternativa sin GPS quedan para #26.

