# Preguntas abiertas (issue #18)

1. Esta issue está bloqueada por #13, que todavía no está en `main` (y #13 depende a su vez de #12). En `main` el
   server no guarda fixes, ni muestras, ni último contacto, ni comandos: la purga no tendría nada que borrar, y no
   se pueden comprobar FR-RETENTION-001 y FR-RETENTION-002 (lo que se borra y lo que se conserva). ¿Qué hacemos?
   - a) Esperar a que #13 (con #12) y #16 (cola de comandos) estén en `main` y relanzar esta issue sobre esa base.
     Recomendado: la especificación `docs/specifications/retention/functional.md` ya está escrita y no cambia.
   - b) Esperar solo a #13 (con #12) y relanzar sobre esa base. La parte de "los comandos no se borran" se comprueba
     después, en #16, que tendría que añadir un criterio de aceptación para ello.
   - c) Hacerlo ahora sobre `main`, creando aquí el almacenamiento de fixes y muestras. No recomendado: duplica el
     alcance de #12 y #13, que incluye la identificación del device y requiere revisión humana.
