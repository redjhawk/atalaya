# UC-ALARM-007: Usar el bloque «Alarma» de la página del modo antirrobo

Especificación: `docs/specifications/anti-theft-alarm/functional.md` (#199, parte de #142).

## Actor

Persona del panel, con su sesión, en `/anti-theft-mode/{device}` (UC-ANTIALERT-008).

## Precondiciones

- El device existe. La persona del panel abrió la página del modo antirrobo.

## Flujo principal

1. Con el modo activo, el bloque «Alarma» muestra «Hacer sonar» y «Parar» y el estado de la alarma actual
   (FR-ALARM-044, FR-ALARM-045).
2. La persona pulsa «Hacer sonar». Mientras espera la respuesta ninguno de los dos botones se puede pulsar; después la
   página muestra la alarma devuelta (FR-ALARM-046).
3. El bloque dice «Pendiente: esperando a que el device la reciba».
4. Al confirmar el device, con la consulta de la página (cada 10 s con la pestaña visible), dice «Sonando, quedan N min»,
   con N los minutos hasta `ends_at` por el reloj del navegador, redondeados hacia arriba (15 al empezar)
   (FR-ALARM-045, FR-ALARM-047).
5. La persona pulsa «Parar»: aparece «Parada pedida, esperando al device»; al confirmar el device, «Parada: desde el
   panel» con la hora (FR-ALARM-045).
6. Al desactivar el modo desde la página, los botones desaparecen y el estado de la última alarma sigue visible
   (FR-ALARM-044, FR-ALARM-045, FR-ALARM-047).

## Flujos alternativos

- **A1. Sin alarma**: «Sin alarma».
- **A2. Motivos de parada**: «desde el panel», «a los 15 minutos», «con el PIN en el móvil», «por fin del modo»,
  «caducada sin entregar» (FR-ALARM-045).
- **A3. Pasado `ends_at` sin informe del device**: «Sonando: debía pararse a las HH:MM».
- **A4. Alarma en `error`**: «Error: el device no pudo hacerla sonar»; «Hacer sonar» sigue disponible.
- **A5. `STOP_ALARM` en `error`**: se añade «El device no pudo pararla».
- **A6. Tras activar, renovar o desactivar**: la alarma se recarga sin esperar a los 10 s (FR-ALARM-047).

## Flujos de error

- **E1. `409` al pulsar**: se muestra su texto (el modo no está activo / no hay alarma que parar); el estado mostrado no
  cambia (FR-ALARM-046).
- **E2. Otro fallo**: «No se pudo hacer sonar» o «No se pudo parar»; el estado no cambia (FR-ALARM-046).
- **E3. Falla la carga de la alarma**: la página dice que no se pudo cargar la alarma y lo demás sigue funcionando
  (FR-ALARM-047).

## Postcondiciones

- La página refleja el estado confirmado por el device; nunca da por hecho que suena o que paró.

## Requisitos cubiertos

FR-ALARM-044, FR-ALARM-045, FR-ALARM-046, FR-ALARM-047.
