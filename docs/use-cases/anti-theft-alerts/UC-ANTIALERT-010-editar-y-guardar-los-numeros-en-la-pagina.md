# UC-ANTIALERT-010: Editar y guardar los números de aviso en la página

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- La página del modo antirrobo está abierta y la lista guardada está vacía.

## Flujo principal

1. La página muestra el aviso fijo «Sin números de aviso: los avisos del modo antirrobo no tienen destinatarios».
2. La persona pulsa «Añadir número» dos veces y escribe «Ejemplo A» `600 000 000` y «Ejemplo B» `06 00 00 00 00`.
3. La persona sube o baja filas con «Subir» y «Bajar» y quita alguna con «Quitar». Nada se guarda todavía.
4. La persona pulsa «Guardar números».
5. El server acepta la lista (UC-ANTIALERT-001); la página muestra la lista devuelta en E.164 e indica «Números
   guardados». El aviso fijo desaparece.

## Flujos alternativos

- **A1. Cinco filas** (paso 2): «Añadir número» no se puede pulsar.
- **A2. Lista vacía guardada** (paso 4): el aviso fijo vuelve a mostrarse.
- **A3. Consulta periódica durante la edición**: no toca la lista que se está editando.

## Flujos de error

- **E1. Rechazo del server** (paso 5): la página muestra «No se guardaron los números:» con el texto del rechazo
  (UC-ANTIALERT-002) y conserva la lista editada.
- **E2. Otro fallo**: la página indica que no se pudieron guardar y conserva la lista editada.

## Postcondiciones

- Con éxito, la lista del server es la mostrada. Con fallo, no ha cambiado.

## Requisitos cubiertos

FR-ANTIALERT-061, FR-ANTIALERT-062, FR-ANTIALERT-063.
