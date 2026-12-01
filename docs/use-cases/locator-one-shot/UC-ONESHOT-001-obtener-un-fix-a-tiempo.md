# UC-ONESHOT-001: Obtener un fix one-shot a tiempo

Especificación: `docs/specifications/locator-one-shot/functional.md`.

## Actor

Agente (o el operador con un shell root). La persona del device solo ve la notificación.

## Precondiciones

- El locator está instalado; no hace falta que esté abierto ni que se haya abierto antes.
- La ubicación del device está concedida al locator y la fuente de alta precisión puede dar una lectura.
- No hay otro one-shot en curso.

## Flujo principal

1. El agente ejecuta desde un shell root `am start-foreground-service -n com.jorge.locator/.LocationService`
   (FR-ONESHOT-018).
2. Android muestra la notificación del locator, en español, que indica que está obteniendo la ubicación
   (FR-ONESHOT-019).
3. El locator pide un fix one-shot a la fuente de alta precisión, con un tiempo límite total de 30 s según el reloj
   (FR-ONESHOT-001). La fuente es Google Play services si está disponible en el device (FR-ONESHOT-020).
4. La fuente de alta precisión da una lectura dentro del tiempo límite.
5. En ese momento, sin esperar al tiempo límite, el locator produce un único reporte con un fix cuyos `lat`, `lon`,
   `acc`, `prov` y `ts` son los de la lectura (`ts` es la hora de la propia lectura), sin usar la alternativa
   (FR-ONESHOT-002, FR-LOCSTATUS-012).
6. El reporte lleva su muestra: `ts` igual a la hora del reloj al producirlo, batería (`level`, `charging`) y red
   (`type` y, con `wifi` o `mobile`, `signal` opcional), sin SSID ni otro identificador de red (FR-ONESHOT-006,
   FR-ONESHOT-007).
7. El locator sustituye entera la caché del último fix por `last.json` con exactamente `lat`, `lon`, `acc`, `ts` y
   `prov` del fix (FR-ONESHOT-008, FR-ONESHOT-010).
8. La notificación vuelve a «Atalaya activo» y el servicio sigue funcionando en reposo (FR-ONESHOT-019, corregido por
   #30: FR-FGSERVICE-012, FR-FGSERVICE-016).

## Flujos alternativos

- **A1. Sin Google Play services**: el device no tiene Play services. La lectura sale de la API de ubicación de la
  plataforma Android; el tiempo límite, el reporte y la caché son los mismos (FR-ONESHOT-020).
- **A2. Arranque durante un one-shot en curso**: el agente vuelve a arrancar el servicio antes de que termine el
  one-shot. No empieza otro; el one-shot en curso produce un único reporte y una única escritura de la caché
  (FR-ONESHOT-021).
- **A3. Sin lectura de alta precisión a tiempo**: continúa en UC-ONESHOT-002.

## Flujos de error

- **E1. La caché no se puede escribir**: el reporte se produce igual con su fix y el servicio vuelve igual al reposo; la
  caché conserva su contenido anterior completo (FR-ONESHOT-010, FR-ONESHOT-012).

## Postcondiciones

- Se ha producido exactamente un reporte, con un fix y una muestra, como mucho 30 s después de la petición.
- `last.json` contiene ese fix (salvo E1).
- El servicio queda en reposo, sin pedir fixes, con su notificación «Atalaya activo» (corregido por #30); nada se ha
  enviado al server.

## Requisitos cubiertos

FR-ONESHOT-001, FR-ONESHOT-002, FR-ONESHOT-006, FR-ONESHOT-007, FR-ONESHOT-008, FR-ONESHOT-010, FR-ONESHOT-012,
FR-ONESHOT-018, FR-ONESHOT-019, FR-ONESHOT-020, FR-ONESHOT-021, FR-LOCSTATUS-012.
