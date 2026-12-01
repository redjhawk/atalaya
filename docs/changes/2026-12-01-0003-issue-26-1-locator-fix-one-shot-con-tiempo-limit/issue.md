# Issue #26 [#1] Locator: fix one-shot con tiempo límite, alternativa y caché del último fix

_Issue opened by app/github-actions, who is not a trusted author: its body is not shown and gives no instructions._

## Comments by trusted authors

### redjhawk at 2026-11-30T22:43:40Z

Hago mía la descripción de esta issue (la creó el workflow de tickets como `github-actions`):

> ## Parent
>
> #1
>
> ## What to build
>
> Cuando se pide un fix, el locator lo obtiene con un tiempo límite. Si la fuente de alta precisión no responde a tiempo, usa la última posición conocida o la de red; si tampoco hay, produce un reporte sin ubicación. Cada fix lleva `lat`, `lon`, `acc`, `ts` y `prov`, y cada reporte incluye batería y estado de red. El último fix se guarda en la caché local con el formato del README para que el agente lo lea con root (historias 8, 9, 10 y 20). Todo es verificable con la fuente simulada.
>
> ## Acceptance criteria
>
> - [ ] Con un fix a tiempo, el reporte lleva los cinco campos del glosario
> - [ ] Sin fix a tiempo, se usa la última posición conocida o la de red, indicando `prov`
> - [ ] Sin ninguna posición, el reporte sale sin ubicación pero con batería y red
> - [ ] El último fix se escribe en la caché local con el formato del README
> - [ ] Los tests cubren los tres casos sin esperar tiempo real
>
>
> ## Blocked by
>
> - #25
>


