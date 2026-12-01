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


### redjhawk at 2026-12-01T00:12:49Z

1. c) Servicio de ubicación en el device (`am start-foreground-service -n com.jorge.locator/.LocationService`) que hace el one-shot y escribe `last.json`, con Google Play services (`FusedLocationProviderClient`) y la API de ubicación de la plataforma como alternativa si Play services no está. La dependencia ya está añadida: `play-services-location` 21.3.0 está en `apps/locator/gradle/libs.versions.toml` y en `apps/locator/app/build.gradle.kts` desde #61.
2. 30 s, fijo.
3. d) Primero la última posición conocida, si no tiene más de 2 minutos; si no hay o es más antigua, la ubicación por red. Un único tiempo límite total de 30 s para el one-shot, alternativa incluida.
4. Ni a) ni b): el `ts` de un fix es siempre la hora de la propia lectura, para todas las fuentes (alta precisión, red y última posición conocida). Corregid FR-LOCSTATUS-012 en ese sentido. El reloj inyectado sigue midiendo el tiempo límite y la antigüedad de la última posición conocida, para que ningún test espere tiempo real.


