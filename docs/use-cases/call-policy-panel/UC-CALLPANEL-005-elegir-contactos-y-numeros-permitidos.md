# UC-CALLPANEL-005: Elegir contactos y números permitidos

Especificación: `docs/specifications/call-policy-panel/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- La página de la política de llamadas del device está cargada con el formulario visible (UC-CALLPANEL-004).

## Flujo principal

1. La persona elige un modo entre los tres excluyentes.
2. La persona marca la casilla de un contacto de la agenda; su número se añade a los números permitidos. Si la
   desmarca, se quita. Todas las casillas de contactos con ese mismo número se marcan o desmarcan a la vez.
3. La persona escribe un número concreto E.164 (p. ej. `+15555550199`) y pulsa «Añadir». Si está en la foto de la
   agenda, se marcan sus casillas; si no, aparece en «Otros números permitidos».
4. La persona quita con su botón un número de «Otros números permitidos».
5. Ningún cambio se envía hasta pulsar «Guardar» (UC-CALLPANEL-006).

## Flujos alternativos

- **A1. Número ya permitido** (paso 3): no se añade dos veces.
- **A2. Modo distinto de `EXPLICIT_LIST`** (pasos 2 a 4): las casillas, «Otros números permitidos» y «Añadir» siguen
  disponibles, y la página dice junto a ellos que los números permitidos solo cuentan en el modo «Solo números
  permitidos».
- **A3. Agenda sin sincronizar** (paso 3): los números concretos se pueden añadir igualmente.

## Flujos de error

- **E1. Número no E.164** (paso 3): `600 000 000` o `+0123`; no se añade y la página muestra un mensaje que lo dice.
- **E2. Máximo alcanzado** (paso 3): con 1000 números permitidos no se añade ninguno más y la página muestra un
  mensaje que dice que se alcanzó el máximo.

## Postcondiciones

- La página no tiene ningún control para añadir, quitar o editar contactos de la agenda ni sus nombres o números; la
  foto de la agenda no cambia por marcar, desmarcar, añadir o quitar números permitidos.

## Requisitos cubiertos

FR-CALLPANEL-025, FR-CALLPANEL-026, FR-CALLPANEL-027, FR-CALLPANEL-028, FR-CALLPANEL-029, FR-CALLPANEL-031.
