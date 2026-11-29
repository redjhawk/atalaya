# Feature path: conexión de comandos y «Actualizar ahora» (issue #17)

Datos de partida: un device de ejemplo dado de alta con una huella de ejemplo, que ha enviado hoy por
el device API al menos un fix de ejemplo con coordenadas ficticias. El device lo simula un cliente que
presenta esa huella, abre la conexión de comandos y envía fixes y acks.

## Device conectado

1. El device abre la conexión de comandos con su huella. La conexión queda abierta y no recibe nada,
   porque no tiene comandos pendientes.
2. La persona del panel abre el mapa del device. Ve la última posición de hoy y el botón «Actualizar
   ahora».
3. Pulsa «Actualizar ahora». La página indica que la petición se envió al device y que espera el fix
   nuevo.
4. El device recibe al instante, por la conexión, un comando `REQUEST_LOCATION` con estado `sent`.
5. El device envía un fix nuevo en otro punto ficticio y confirma el comando con un ack `ok` por la
   conexión.
6. Sin recargar la página, en pocos segundos el marcador pasa al punto del fix nuevo, la traza de hoy lo
   incluye, y el indicador dice que llegó el fix nuevo, con su hora.

## Device desconectado

1. El device cierra la conexión de comandos.
2. En el mapa, la persona del panel pulsa «Actualizar ahora». La página indica que el device no está
   conectado y que la petición queda pendiente hasta que se conecte.
3. El device vuelve a abrir la conexión de comandos. Recibe nada más conectar el comando
   `REQUEST_LOCATION` pendiente.
4. El device envía un fix nuevo en otro punto ficticio.
5. Sin recargar la página, el mapa muestra el fix nuevo como última posición y el indicador dice que
   llegó.
