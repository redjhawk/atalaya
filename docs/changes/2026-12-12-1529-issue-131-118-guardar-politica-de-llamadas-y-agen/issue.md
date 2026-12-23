# Issue #131 [#118] Guardar política de llamadas y agenda en el server y ampliar SCOPE.md

Part of #118

**Outcome**
El server guarda la foto de la agenda (`ContactSync`) y la política de llamadas (`CallPolicy`), y SCOPE.md incluye las políticas de uso. **Requiere revisión humana (SCOPE.md y emergencias).**

**Comportamiento**
- `POST /contacts/{device}/sync` (listener de device): reemplaza la foto de la agenda; solo nombres y números E.164.
- `GET /policies/{device}/call` (device) y `PUT /policies/{device}/call` (panel): modo `OFF|ALL_CONTACTS|EXPLICIT_LIST`, números permitidos, región por defecto (ES de inicio). Al cambiar, se empuja por la conexión de comandos con cola como fallback.
- No se guarda ningún registro de llamadas ni intentos.
- Añadir a "Dentro de alcance" de SCOPE.md el texto de la decisión del propietario (2026-12-06) y actualizar el glosario.

**Criterios de aceptación**
- Tests de integración de las tres rutas y del reemplazo de la foto; ninguna tabla de llamadas.

**Componente:** server (y docs).

## Comments by trusted authors

### redjhawk at 2026-12-21T20:58:50Z

La enmienda de `SCOPE.md` con la decisión del 2026-12-06 ya está en `main` (PR #177): las políticas de uso entran en el alcance, la agenda sincroniza solo nombres y números E.164 y no se guarda ningún registro de llamadas ni de intentos. Quita de este issue la parte de `SCOPE.md` y especifica solo las tres rutas, el reemplazo de la foto de la agenda y los términos del glosario.

### redjhawk at 2026-12-22T07:08:57Z

El borrado de devices del server (#138, parte server de #117) ya está en `main` con el PR #179: `POST /devices/{device}/delete` y `CHILD_DELETES` en `server/src/device_deletion.rs`. #117 sigue abierto solo por su parte del locator (#139), que este issue no necesita. Sigue con la especificación técnica sobre `main`.

