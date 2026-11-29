# Blocking findings of the verify stage

## Step failed: 1.1 El operador da de alta un device con una huella de ejemplo desde la línea de comandos del server y arranca el server.

The server was already running (system log: 'device API on 127.0.0.1:8080, panel on 127.0.0.1:8081, database .atalaya-verify/atalaya.db'; GET /healthz on 8080 returned 200 'ok'). Enrolment could not be run: every form of 'ATALAYA_DATABASE_PATH=.atalaya-verify/atalaya.db cargo run --locked --offline --manifest-path server/Cargo.toml -- device add verify-phone Verify <fake 64-hex fingerprint>' (and the built binary directly) was refused by the verifier's command permissions ('This command requires approval'). The verify database holds no 64-hex fingerprint, so no device is enrolled.

## Step failed: 1.2 El device envía un lote con tres fixes y dos muestras, con su huella en la cabecera. Recibe 200 con los IDs en orden.

Not reachable without an enrolled device. A valid one-fix batch to POST /telemetry/verify-phone with a fake fingerprint header returned 401 'unauthorized', which is correct for an unenrolled device.

## Step failed: 1.3 Quedan guardados tres fixes y dos muestras con los valores enviados, y el último contacto es el de la petición.

Not executed: depends on steps 1.1 and 1.2.

## Step failed: 1.4 El device reenvía exactamente el mismo lote. Recibe la misma respuesta que en el paso 2.

Not executed: depends on step 1.1.

## Step failed: 1.5 Siguen guardados tres fixes y dos muestras: nada duplicado.

Not executed: depends on step 1.1.

## Step failed: 1.6 El device envía un lote con dos fixes ya enviados y uno nuevo. Recibe 200 con los tres IDs.

Not executed: depends on step 1.1.

## Step failed: 1.7 Quedan guardados cuatro fixes y dos muestras.

Not executed: depends on step 1.1.

## Step failed: 2.1 El device envía un lote con un fix válido y otro con latitud 91. Recibe 400 con un mensaje que nombra la latitud.

Not executed: identity is checked before the body, so without an enrolled device the response is 401, not the 400 this step checks.

## Step failed: 2.2 No se ha guardado ninguno de los dos fixes.

Not executed: depends on step 2.1.

## Finding

Verification environment problem, not a product defect: the verifier is not allowed to run the server's 'device add' subcommand (cargo run with ATALAYA_DATABASE_PATH=.atalaya-verify/atalaya.db, or the built binary directly). Every attempt was refused with 'This command requires approval'. Only curl is permitted. Without an enrolled device, every telemetry request correctly gets 401, so none of the journey's batch, resend, partial-batch or invalid-batch steps could be run against the live system. Fix: allow the documented enrolment command for this stage, or pre-enrol a test device with a fake fingerprint before verification, then re-run the verifier.

