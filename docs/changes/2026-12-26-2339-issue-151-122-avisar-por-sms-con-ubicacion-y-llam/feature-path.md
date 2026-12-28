# Feature path — #151 avisos del modo antirrobo

Datos de partida: el device de prueba, dado de alta con su huella de ejemplo al arrancar el server, sin números de
aviso y sin activaciones del modo antirrobo. Números ficticios. El device actúa por el device API con su huella; el
verificador hace de locator (consulta y envía resultados).

Quedan para los tests: el SMS y las llamadas reales del locator, los textos, el aviso solo del último evento tras estar
sin datos y el aviso del fin sin datos (tests de JVM del locator con fakes, criterio 4 de `anti-theft-alerts`); la
expiración y su `RELOAD_ANTI_THEFT`, la supresión y la purga (tests de integración del server, criterios 3 y 7); los
botones, la edición, el aviso fijo y la consulta periódica de la página (tests de navegador).

## 1. Página y números de aviso

1. La persona del panel abre la página del modo antirrobo del device de prueba. Observa una página con el título
   «Modo antirrobo» y el id del device.
2. Pide los números de aviso del device. Observa la lista vacía.
3. Guarda dos números: «Ejemplo A» escrito `600 000 000` y «Ejemplo B» escrito `06 00 00 00 00`. Observa una respuesta
   de éxito con `+34600000000` y `+33600000000`, en ese orden.
4. Intenta guardar la lista con «Ejemplo A», «Ejemplo B» y «Ejemplo C» escrito `+34 600 000 000`. Observa un rechazo
   que dice que el número está repetido; al pedir los números, siguen los dos del paso 3.
5. Intenta guardar un número alemán de ejemplo (`+49 30 000000`). Observa un rechazo que dice que el número no es
   válido; la lista no cambia.
6. Intenta guardar un número sin nombre. Observa un rechazo por el nombre; la lista no cambia.
7. Guarda la lista en otro orden: «Ejemplo B» primero. Observa la respuesta con `+33600000000` primero.
8. El device consulta sus avisos. Observa el nombre del device, `active` `false`, los dos números en el orden del
   paso 7 y ningún evento pendiente.

## 2. Aviso de una activación

1. La persona del panel activa el modo antirrobo. Observa la activación creada, con los seis campos de siempre.
2. Pide los avisos. Observa el evento `ACTIVATED` con «Ejemplo B» y «Ejemplo A» como destinatarios, el SMS y la
   llamada de los dos en `pending`.
3. El device pide sus comandos. Observa un `RELOAD_ANTI_THEFT`.
4. El device consulta sus avisos. Observa `active` `true` con el mismo fin que la activación, y el `ACTIVATED` en
   `pending`.
5. El device envía el resultado del SMS de «Ejemplo B» como `sent` con una hora de ejemplo. Observa el evento con ese
   SMS `sent` y lo demás `pending`.
6. El device envía la llamada de «Ejemplo B» `done` y, para «Ejemplo A», SMS `sent` y llamada `failed` por
   `no_service`. La persona del panel pide los avisos y observa exactamente esos estados, horas y motivo.
7. El device consulta de nuevo. Observa que el `ACTIVATED` ya no está en `pending`.

## 3. Evento sin destinatarios

1. La persona del panel guarda la lista vacía. Observa la respuesta con la lista vacía.
2. Renueva el modo antirrobo. Observa la activación renovada como siempre.
3. Pide los avisos. Observa el `ACTIVATED` del recorrido 2 con sus resultados y un `RENEWED` sin destinatarios.
4. El device consulta sus avisos. Observa la lista vacía y ningún evento pendiente.
5. La persona del panel desactiva. Observa la activación cerrada como siempre, y en los avisos un `DEACTIVATED` sin
   destinatarios.

## 4. Rutas en su listener

1. Por el device API, con la huella del device, se piden los números de aviso del panel. Se observa que la ruta no
   existe.
2. Por el panel se pide la consulta de avisos del device API. Se observa que la ruta no existe.
3. El device consulta sus avisos sin cabecera de huella. Observa un rechazo por falta de identidad.
