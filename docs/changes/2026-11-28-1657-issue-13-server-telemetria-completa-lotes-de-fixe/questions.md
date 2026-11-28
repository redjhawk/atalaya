# Preguntas abiertas (issue #13)

1. Esta issue está bloqueada por #12, que todavía no está en `main`: en `main` el server no tiene ninguna ruta de
   device, ni alta de device, ni identificación por huella (ADR 0003). Sin eso no se puede cumplir
   FR-TELEMETRY-BATCH-009 (un lote que no supera la identificación no guarda nada), ni asociar lo guardado a un
   device dado de alta. ¿Qué hacemos?
   - a) Esperar a que #12 se fusione en `main` y relanzar esta issue sobre esa base (recomendado: la identificación
     del device es autenticación y requiere revisión humana en su propia issue).
   - b) Incluir en este cambio lo que cubre #12 (alta del device, identificación por huella y `POST /telemetry/{device}`
     básico). En ese caso, indica cómo se da de alta un device en el server (por ejemplo, una variable de entorno con
     el nombre del device y su huella, o un comando del binario).
