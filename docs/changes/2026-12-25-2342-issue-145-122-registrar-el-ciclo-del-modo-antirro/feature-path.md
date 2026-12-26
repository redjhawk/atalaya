# Feature path: ciclo del modo antirrobo (issue #145)

Datos de partida: el device de prueba, dado de alta con su huella de ejemplo al arrancar el server, sin activaciones
del modo antirrobo. Valores ficticios. El device consulta su estado por el device API con su huella.

Quedan para los tests de integración, con el reloj del server controlado: la expiración al llegar el fin sin renovar,
registrada sola en como mucho 1 minuto y tras un reinicio (criterio 5 de `anti-theft-mode`), y la renovación tras pasar
el fin (`409`, FR-ANTITHEFT-006).

## 1. Activar, renovar y ver el estado

1. La persona del panel pide la activación vigente del device de prueba. Observa `activation` vacía (`null`).
2. El device pide su estado del modo antirrobo. Observa `active` `false` y `ends_at` `null`.
3. La persona del panel activa el modo antirrobo. Observa una respuesta de creación con una activación cuyo `ends_at`
   es 1 hora después de `started_at`, sin `ended_at` ni `end_reason` y con un único evento `ACTIVATED` de `panel`.
4. Activa otra vez. Observa una respuesta de éxito (no de creación) con la misma activación: mismo `id`, mismo
   `ends_at`, un solo evento.
5. El device pide su estado. Observa `active` `true` con el mismo `ends_at`.
6. La persona del panel renueva. Observa una respuesta de éxito con la misma activación, un `ends_at` posterior al
   anterior, igual a la hora del nuevo evento `RENEWED` de `panel` más 1 hora.
7. Renueva otra vez. Observa un segundo `RENEWED` y un `ends_at` posterior de nuevo.
8. El device pide su estado. Observa `active` `true` con el último `ends_at`.

## 2. Desactivar y volver a activar

1. La persona del panel desactiva. Observa una respuesta de éxito con la activación cerrada: `end_reason`
   `DEACTIVATED`, `ended_at` igual a la hora del evento `DEACTIVATED` de `panel`, que es el último evento.
2. Pide la activación vigente. Observa `activation` `null`.
3. El device pide su estado. Observa `active` `false` y `ends_at` `null`.
4. La persona del panel renueva. Observa un rechazo por conflicto que dice que no hay activación vigente.
5. Desactiva. Observa el mismo rechazo por conflicto.
6. Activa. Observa una respuesta de creación con una activación nueva, con otro `id` y un solo evento `ACTIVATED`.
7. Pide el historial. Observa dos activaciones, la nueva primero (vigente) y después la desactivada con sus eventos
   `ACTIVATED`, `RENEWED`, `RENEWED` y `DEACTIVATED`, en ese orden.

## 3. Rutas en su listener

1. Por el device API, con la huella del device, se intenta activar el modo antirrobo. Se observa que la ruta no
   existe; después, la persona del panel pide la activación vigente y observa la misma del paso 6 del recorrido 2.
2. Por el panel se pide el estado del device del device API. Se observa que la ruta no existe.
3. El device pide su estado sin cabecera de huella. Observa un rechazo por falta de identidad.
