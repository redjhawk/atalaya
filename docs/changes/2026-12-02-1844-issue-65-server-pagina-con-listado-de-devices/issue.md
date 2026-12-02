# Issue #65 Server: página con listado de devices

## What to build

Añadir en el panel una página accesible tras login que liste todos los devices controlados. La página debe permitir seleccionar un device y abrir su mapa sin tener que escribir el ID en la URL.

La raíz del panel puede ser esta página de listado o puede existir una ruta explícita, siempre que desde el panel haya un enlace visible para volver al listado.

## Acceptance criteria

- El panel muestra una lista de los devices enrolados.
- Cada fila o tarjeta identifica al device por su id y nombre.
- Cada entry permite abrir el mapa del device en `/map/{device}`.
- Un device revocado puede mostrarse para consulta si el dato se conserva en el servidor, pero queda claramente identificado como revocado.
- El listado no aparece si el panel no tiene login válido.
- La ruta no expone datos del device a un visitante sin autenticación.
- No se usa ni se muestra una huella de certificado.

