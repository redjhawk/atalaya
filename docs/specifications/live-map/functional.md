# Mapa de hoy en vivo

Origen: issue #87 (parte de #79, decisión Q6). Amplía la página del mapa de #14
(`docs/specifications/location-map/functional.md`) y convive con el botón «Actualizar ahora» de #17
(`docs/specifications/refresh-button/functional.md`), que no cambia.

## Propósito

Con el mapa de un device abierto en el día de hoy, la persona del panel ve avanzar el recorrido sin
recargar la página: la página pide los fixes nuevos cada 30 s mientras la pestaña está visible y los
añade a la traza, y la última posición, su círculo, su hora y su `acc` pasan al fix más reciente.

## Actores

- **Persona del panel**: quien usa el mapa en un navegador, tras el login interactivo del edge.

## Alcance

- **Consulta periódica** de la página del mapa (`GET /map/{device}`) con el día de hoy seleccionado.
- Usa la consulta de fixes por rango que ya existe (`GET /locations/{device}?from=&to=`, FR-MAP-001);
  no hay ruta nueva.

## Exclusiones

- Push del server al panel (WebSocket u otro canal): el panel pregunta, el server no avisa.
- Consulta periódica de un día que no sea hoy.
- Consulta periódica del estado del device (batería, red, última vez visto): sigue como en #15.
- Cambios en «Actualizar ahora» (#17): su espera, sus comprobaciones y su indicador siguen igual.
- Fixes que el server recibe tarde con un `ts` anterior al de la última posición mostrada (p. ej. los
  que la cola offline envía al volver la red): la consulta periódica no los pide; aparecen al volver a
  cargar el día (cambiar de día o recargar la página).
- Cambio de día automático: a las 00:00 el día seleccionado no cambia solo, así que deja de ser hoy y
  la consulta periódica se detiene (FR-LIVEMAP-010).
- Aviso en la página cuando una consulta periódica falla.

## Definiciones

- **Hoy**: el día actual en la zona horaria del navegador (el **día** del mapa, FR-MAP-011).
- **Pestaña visible**: el navegador muestra la página (`document.visibilityState` es `visible`). Está
  oculta si la pestaña está en segundo plano, la ventana minimizada o la pantalla bloqueada.
- **Consulta periódica**: petición que la página hace sola, sin que la persona del panel pulse nada, de
  los fixes de hoy posteriores a la última posición mostrada.

## Comportamiento

- **FR-LIVEMAP-001**: Con hoy seleccionado, un device que existe y la pestaña visible, la página hace una
  consulta periódica cada 30 s, contados desde que terminó la carga del día o la consulta anterior.
- **FR-LIVEMAP-002**: Cada consulta periódica pide solo los fixes de hoy con `ts` mayor que el de la
  última posición mostrada, hasta el fin de hoy. Si la página no muestra ningún fix de hoy (día sin
  fixes o carga fallida), pide los fixes de todo el día.
- **FR-LIVEMAP-003**: Si la consulta trae fixes, la página los añade a la traza de hoy sin quitar los
  que ya muestra, y la última posición pasa a ser el fix con el `ts` más alto: marcador, círculo de
  radio `acc`, hora local y `acc` se actualizan (FR-MAP-013 a FR-MAP-015). El mapa queda encuadrado como
  al cargar el día (FR-MAP-016).
- **FR-LIVEMAP-004**: Si la consulta no trae fixes, la página no cambia: ni la traza, ni la última
  posición, ni el encuadre que la persona del panel haya dejado.
- **FR-LIVEMAP-005**: Si la página mostraba el mensaje de que no hay fixes hoy (FR-MAP-018) o el de
  error de carga (FR-MAP-021) y la consulta trae fixes, el mensaje desaparece y se muestran la traza y
  la última posición. Si la página mostraba el error de carga y la consulta responde sin fixes, el
  error se sustituye por el mensaje de que no hay fixes hoy.
- **FR-LIVEMAP-006**: La consulta periódica no muestra el indicador de carga (FR-MAP-019).
- **FR-LIVEMAP-007**: Si una consulta periódica falla (error del server o de red), la página no borra ni
  cambia lo que muestra y no muestra ningún mensaje. La siguiente consulta, 30 s después, vuelve a
  pedir desde la misma última posición mostrada.
- **FR-LIVEMAP-008**: Con la pestaña oculta, la página no hace consultas periódicas.
- **FR-LIVEMAP-009**: Cuando la pestaña vuelve a ser visible con hoy seleccionado, la página hace una
  consulta periódica al momento y sigue cada 30 s desde esa.
- **FR-LIVEMAP-010**: Con otro día seleccionado, la página no hace consultas periódicas. Al volver a
  seleccionar hoy, la página carga el día (FR-MAP-017) y la consulta periódica sigue cada 30 s desde
  esa carga.
- **FR-LIVEMAP-011**: Si el device no existe (FR-MAP-020), la página no hace consultas periódicas.
- **FR-LIVEMAP-012**: Nunca hay dos consultas periódicas en curso a la vez, y una consulta cuya
  respuesta llega cuando ya se ha seleccionado otro día no cambia lo que muestra la página.
- **FR-LIVEMAP-013**: La espera del fix nuevo de «Actualizar ahora» (FR-REFRESH-007 a FR-REFRESH-010)
  funciona igual que antes, también con la pestaña oculta y con otro día seleccionado. La consulta
  periódica no cambia su indicador.

## Criterios de aceptación

1. Con el mapa de hoy abierto y la pestaña visible, el server recibe un fix nuevo de hoy: el fix
   aparece en el mapa como última posición, con la traza que lo incluye, en no más de 30 s más el
   tiempo de respuesta, sin recargar la página.
2. Cada consulta periódica pide `GET /locations/{device}` con `from` mayor que el `ts` de la última
   posición mostrada; con hoy sin fixes, `from` es el inicio de hoy.
3. Con la pestaña oculta durante 5 minutos y sin una espera de «Actualizar ahora» en curso, la página
   no hace ninguna petición a `/locations/` en ese tiempo; al volver a ser visible, hace una al momento.
4. Con el día anterior seleccionado y sin una espera de «Actualizar ahora» en curso, la página no hace
   ninguna petición periódica a `/locations/`.
5. Una consulta que falla deja el mapa como estaba, sin mensaje; la siguiente vuelve a pedir y, si el
   server ya responde, muestra los fixes nuevos.
6. Con hoy sin fixes, cuando llega el primer fix del día, el mensaje de que no hay fixes desaparece y se
   ven el marcador, el círculo, la hora y el `acc`.
7. Los tests usan ids, huellas y coordenadas de ejemplo evidentes; el repo no contiene ubicaciones
   reales.
