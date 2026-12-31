# Feature path — #204 pedir y mostrar la información del device en el panel

Datos de partida: el device de prueba, dado de alta con su huella de ejemplo al arrancar el server, sin activación
vigente del modo antirrobo. El verificador hace de device simulado por el device API con su huella (sin conexión de
comandos: recibe las órdenes al pedir sus comandos) y de persona del panel por el panel. Todos los datos que envía el
device son de ejemplo evidentes.

Quedan para los tests de integración del server, porque necesitan que pase el tiempo o un reinicio: la respuesta 3 horas
después con el modo ya expirado y la petición que sigue pendiente tras la expiración y tras un reinicio (criterio 5 de
`device-info`), y la supresión. El botón «Pedir información», su desaparición y los textos del bloque «Información del
device» quedan para los tests de navegador (criterio 11); aquí se observa lo que el panel recibe.

## 1. Activar el modo y recibir la información

1. El device pide sus comandos para vaciar los que tuviera. Observa una lista, quizá vacía.
2. La persona del panel pide la información del device. Observa la petición actual y la última información, cada una
   vacía o la de una ejecución anterior.
3. Activa el modo antirrobo del device. Observa una activación vigente nueva.
4. Pide la información del device. Observa una petición nueva en `pending`, pedida por `server`.
5. El device pide sus comandos. Observa un único `REQUEST_DEVICE_INFO` con el `request_id` de esa petición.
6. El device responde a esa petición con batería 57 % cargando, red de datos móviles 4G, un operador de ejemplo, SIM
   insertada con un ICCID y un número de ejemplo, y un IMEI de ejemplo. Observa la respuesta guardada, con su hora de
   recepción y la activación vigente.
7. La persona del panel pide la información del device. Observa la petición `answered` y la última información con
   esos datos, el IMEI y el ICCID completos, y su hora de recepción.

## 2. Volver a pedir con el modo activo

1. La persona del panel pide «Pedir información». Observa una petición nueva, con otro `id`, en `pending`, pedida por
   `panel`.
2. Pide «Pedir información» otra vez. Observa la misma petición, sin cambios.
3. Pide la información del device. Observa la petición `pending` y, como última información, la respuesta anterior con
   su hora.
4. El device pide sus comandos. Observa un único `REQUEST_DEVICE_INFO` nuevo, con el `request_id` de la nueva
   petición, y ningún `RELOAD_ANTI_THEFT` ni `ANTI_THEFT_CHANGED` creado por la petición.
5. El device responde sin ICCID, con red wifi. Observa la respuesta guardada con el ICCID `null`.
6. El device repite la misma respuesta. Observa la misma respuesta, sin otra nueva.
7. La persona del panel pide la información del device. Observa la petición `answered` y la última información nueva,
   con red wifi, ICCID `null` (no disponible) y una hora posterior a la de la primera respuesta.

## 3. Petición pendiente al terminar el modo

1. La persona del panel pide «Pedir información». Observa una petición nueva en `pending`.
2. Desactiva el modo antirrobo. Observa la activación cerrada.
3. Pide la información del device. Observa la petición todavía `pending` y la última información de antes.
4. El device responde a esa petición. Observa la respuesta guardada sin activación (`activation_id` `null`).
5. La persona del panel pide todas las respuestas del device. Observa las tres, de la más reciente a la más antigua:
   la última sin activación (historial general) y las dos anteriores con la activación que se desactivó.

## 4. Modo inactivo, rechazos y listeners

1. Con el modo desactivado, la persona del panel pide «Pedir información». Observa un rechazo que dice que el modo
   antirrobo no está activo; la información del device sigue igual y el device, al pedir sus comandos, no recibe
   ningún `REQUEST_DEVICE_INFO` nuevo.
2. El device responde sin cabecera de huella. Observa un rechazo por falta de identidad.
3. El device responde con su huella a una petición que no existe. Observa que no se encuentra.
4. El device responde con su huella con una batería de 101 %. Observa un rechazo por cuerpo inválido.
5. Por el device API, con la huella del device, se pide «Pedir información». Se observa que la ruta no existe.
6. Por el panel se envía una respuesta del device. Se observa que la ruta no existe.
