# Issue #201 [#142] Configurar el PIN de alarma de cada device en el panel

Part of #142

**Outcome**
La familia puede poner a cada device un PIN de alarma, para que quien lleva el móvil pueda parar la alarma y quien lo haya robado no.

**Situation**
#151 crea la página de configuración y seguimiento del device en el panel (números de aviso) y #152 le añade el intervalo de ráfagas. El PIN de alarma va en esa misma página. Pararla con el PIN en el móvil es el use case siguiente; este entrega el PIN y su llegada al device.

**Visible behavior**
- En la página de configuración del device, un campo para poner, cambiar o borrar el PIN de alarma.
- El panel nunca vuelve a mostrar el PIN guardado: solo «PIN configurado» o «sin PIN».
- Un PIN que no tiene entre 4 y 8 dígitos se rechaza con un mensaje claro y no cambia el que había.
- Al guardar, cambiar o borrar el PIN, el device recibe la nueva configuración; el panel muestra si el device ya la ha confirmado.

**Decision rules**
1. El PIN son de 4 a 8 dígitos (0-9), sin otros caracteres.
2. El server guarda solo una huella del PIN, nunca el PIN en claro, y no lo devuelve por ninguna ruta.
3. Al device solo llega la huella, para que pueda comprobar el PIN sin red.
4. Por defecto un device no tiene PIN.
5. Al cambiar el PIN, el anterior deja de valer en cuanto el device confirma la nueva configuración.
6. Las rutas del PIN solo existen en el listener del panel.

**Acceptance examples**
- Guardar «4821» → el panel muestra «PIN configurado»; ninguna respuesta del server contiene «4821».
- Guardar «12» o «12ab» → rechazado; sigue el estado anterior.
- Borrar el PIN → «sin PIN»; el device recibe que no hay PIN.
- Cambiar de «4821» a «90317» → el device recibe la nueva huella y la confirma.

**Feature path**
1. Abrir la página de configuración del device → «sin PIN».
2. Escribir un PIN de 6 dígitos y guardar → «PIN configurado», pendiente de confirmar por el device; el device simulado confirma → confirmado.
3. Intentar guardar «abc» → mensaje de error; sigue «PIN configurado».
4. Borrar el PIN → «sin PIN».

**Out of scope**
- Pararla con el PIN en el móvil (siguiente use case de #142).
- El PIN de bloqueo de Android (#140).

**Documentation**
- `server/README.md`: el PIN de alarma, su formato, que solo se guarda su huella y las rutas del panel.
- No hay `CHANGELOG.md` en el repositorio: ninguna entrada.

**Depends on**
- #199 Hacer sonar y parar la alarma desde el panel
- #151 Avisar por SMS con ubicación y llamada a los números configurados del device (crea la página de configuración del device)


## Comments by trusted authors

