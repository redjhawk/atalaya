# UC-DEVINFO-007: Ver y pedir la información en la página del modo antirrobo

Especificación: `docs/specifications/device-info/functional.md` (#204, parte de #143).

## Actor

Persona del panel, con su sesión, en `/anti-theft-mode/{device}`.

## Precondiciones

- La página del modo antirrobo está abierta (UC-ANTIALERT-008).

## Flujo principal

1. El bloque «Información del device» muestra el estado de la petición actual: «Información: sin pedir», «pendiente»,
   «recibida» o «el device no pudo darla» (FR-DEVINFO-035).
2. Debajo muestra la última información: sin ninguna, «Sin información recibida»; con ella, «Recibida el dd/mm/aaaa a
   las hh:mm:ss» (zona del navegador) y una línea por dato: batería (N %), cargando (sí/no), red (wifi o datos
   móviles), tipo de red (4G), operador, SIM (insertada o no), ICCID, número e IMEI, completos (FR-DEVINFO-036).
3. Un dato `null` se muestra «<etiqueta>: no disponible» (p. ej. «ICCID: no disponible»). Los textos del device se
   muestran como texto, nunca como HTML (FR-DEVINFO-036).
4. Con el modo activo, el bloque muestra el botón «Pedir información»; con el inactivo no lo muestra y el resto del
   bloque se sigue mostrando (FR-DEVINFO-034).
5. La persona pulsa el botón: mientras espera no se puede volver a pulsar; con `201` o `200` la página muestra la
   petición devuelta («Información: pendiente») y sigue mostrando la última información (FR-DEVINFO-037).
6. Cuando el device responde, la consulta periódica de 10 s con la pestaña visible muestra los datos nuevos con la
   nueva hora (FR-DEVINFO-038).

## Flujos alternativos

- **A1. Tras activar, renovar o desactivar desde la página**: el bloque se actualiza; tras activar muestra la petición
  creada al activarse; al desactivar el botón desaparece y la última información sigue visible (FR-DEVINFO-038).
- **A2. Petición pendiente**: se sigue viendo la última información recibida con su fecha (FR-DEVINFO-036).

## Flujos de error

- **E1. `409` al pedir**: muestra su texto (el modo antirrobo no está activo); el estado mostrado no cambia
  (FR-DEVINFO-037).
- **E2. Otro fallo al pedir**: «No se pudo pedir la información»; el estado no cambia (FR-DEVINFO-037).
- **E3. Falla la carga**: la página dice que no se pudo cargar la información del device y lo demás sigue funcionando
  (FR-DEVINFO-038).

## Postcondiciones

- La página refleja la petición actual y la última información del server.

## Requisitos cubiertos

FR-DEVINFO-034 a FR-DEVINFO-038.
