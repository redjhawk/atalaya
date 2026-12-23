# Operación del device y del servidor

Comandos para manejar Atalaya en el día a día: instalar, dar de alta, ver qué ha enviado el móvil, forzar una
ubicación y diagnosticar. Los valores entre `<…>` son tuyos. No los copies en el repositorio:

| Valor | Qué es | Dónde se ve |
| --- | --- | --- |
| `<device-id>` | Id del móvil, `<uuid>-<nombre>` | Pantalla de estado, «Id del device», o `su -c cat /data/data/com.jorge.locator/files/device-id` |
| `<huella>` | SHA-256 del certificado de cliente | Pantalla de estado, «Huella del certificado», o la respuesta de la importación |
| `<host-api>` | Hostname del device API, con mTLS | Configuración de Cloudflare |
| `<host-panel>` | Hostname del panel, con login | Configuración de Cloudflare |

El detalle de cada componente está en `apps/locator/README.md`, `agent/README.md` y `server/README.md`. La
puesta en marcha inicial (Cloudflare, T310) está en `docs/SETUP.md`.

## 0. Preparación en el PC

```sh
export PATH="$HOME/src/androidSdk/platform-tools:$PATH"   # adb
adb devices                                               # el móvil debe salir como «device»
P=com.jorge.locator
R=$P/.enrolment.EnrolmentReceiver
```

Si `adb devices` lo muestra como `unauthorized`, acepta en el móvil el aviso de depuración USB. Para despertarlo y
quitar la pantalla de bloqueo (sin PIN):

```sh
adb shell input keyevent KEYCODE_WAKEUP && adb shell wm dismiss-keyguard
```

## 1. Instalar o actualizar

### Locator

```sh
apps/locator/gradlew -p apps/locator assembleDebug
adb install -r apps/locator/app/build/outputs/apk/debug/app-debug.apk
```

**Usa siempre `install -r`, nunca desinstales tras el alta.** Desinstalar borra la clave del Keystore: el
certificado deja de valer y hay que repetir el alta completa (sección 2).

### Agente (módulo Magisk)

```sh
agent/build.sh
adb push agent/dist/atalaya-agent-0.2.0.zip /data/local/tmp/
adb shell "su -c 'magisk --install-module /data/local/tmp/atalaya-agent-0.2.0.zip'"
adb shell "su -c 'rm /data/local/tmp/atalaya-agent-0.2.0.zip'"
adb reboot
```

Tras el reinicio, sin abrir nada, el agente concede los permisos y arranca el locator (sección 3, «Agente»).

## 2. Alta del device (una vez)

En el móvil:

```sh
# 1. Dirección del device API (solo https://host[:puerto], sin ruta).
adb shell am broadcast -n $R -a $P.action.PROVISION_API --es url https://<host-api>

# 2. Clave en el Keystore y CSR. Repetirlo conserva la clave.
adb shell am broadcast -n $R -a $P.action.GENERATE_KEY
adb shell run-as $P cat files/enrolment/device.csr > device.csr
openssl req -in device.csr -noout -verify -subject      # «verify OK» y CN=<device-id>
```

3. En Cloudflare: SSL/TLS › Client Certificates › *Create Certificate* › «Use my private key and CSR». Pega el CSR
   y guarda el certificado como `device.pem`.

```sh
# 4. Importarlo. La respuesta trae la línea exacta de `device add`.
adb shell am broadcast -n $R -a $P.action.IMPORT_CERTIFICATE --es certificate "$(base64 -w0 device.pem)"
```

En el T310, como root (el usuario `atalaya` tiene shell `nologin`, por eso `-s /bin/sh`):

```sh
su -s /bin/sh -c 'ATALAYA_DATABASE_PATH=/var/lib/atalaya/atalaya.db /opt/atalaya/bin/atalaya-server device add <device-id> "XCover 5" <huella>' atalaya
```

Con `sudo`: `sudo -u atalaya env ATALAYA_DATABASE_PATH=/var/lib/atalaya/atalaya.db /opt/atalaya/bin/atalaya-server device add …`.

Cambiar de certificado: `device set-fingerprint <device-id> <huella nueva>`. Darlo de baja: `device revoke
<device-id>`.

### Re-enrolar (tras desinstalar el locator o rotar la clave)

Una **desinstalación** del locator borra su clave del Keystore/TEE y su certificado con los datos de la app, así que
al volver (lo reinstales tú o lo reponga el agente) arranca **sin alta** y no reporta. Lo ves en la pantalla de
estado («Alta: sin alta») o en `agent.log`, que registra `enrolment needed` tras reinstalarlo. Hay que re-enrolar.

Para el **mismo móvil** el `<device-id>` no cambia: se genera una clave nueva y se **sustituye la huella**,
conservando nombre, fixes y último contacto. No des de alta un device nuevo ni borres el viejo.

En el móvil, como el alta pero **forzando clave nueva** en el paso 2 con `--ez replace true`:

```sh
adb shell am broadcast -n $R -a $P.action.PROVISION_API --es url https://<host-api>
adb shell am broadcast -n $R -a $P.action.GENERATE_KEY --ez replace true
adb shell run-as $P cat files/enrolment/device.csr > device.csr
openssl req -in device.csr -noout -verify -subject       # «verify OK» y el mismo CN=<device-id>
# Firma el CSR en Cloudflare (igual que en el alta) y guárdalo como device.pem, luego impórtalo:
adb shell am broadcast -n $R -a $P.action.IMPORT_CERTIFICATE --es certificate "$(base64 -w0 device.pem)"
```

En el T310, **`set-fingerprint`, no `add`** (con `add` fallaría por id existente):

```sh
su -s /bin/sh -c 'ATALAYA_DATABASE_PATH=/var/lib/atalaya/atalaya.db /opt/atalaya/bin/atalaya-server device set-fingerprint <device-id> <huella nueva>' atalaya
```

La huella nueva viene en la respuesta de la importación. Al terminar, la pantalla de estado muestra «Alta: completa,
válida hasta …» y el móvil reanuda el envío sin reiniciar la app. (Nota: `run-as` necesita una build *debug*; con una
build de producción lee el CSR con `su -c 'cat /data/data/com.jorge.locator/files/enrolment/device.csr'`.)

## 3. Ver el estado

### Pantalla de estado, desde el PC

```sh
adb shell input keyevent KEYCODE_HOME
adb shell am start -n $P/.StatusActivity
adb shell uiautomator dump /sdcard/ui.xml >/dev/null
adb shell cat /sdcard/ui.xml | grep -o 'text="[^"]*"' | sed 's/text="//;s/"$//'
adb shell rm /sdcard/ui.xml
```

Si al abrirla dice «intent has been delivered to currently running top-most instance», ya estaba abierta: el
`HOME` previo hace que se vuelva a leer.

| Fila | Significado |
| --- | --- |
| Último envío al server | Hora del último lote confirmado por el servidor; «sin datos» si nunca |
| Elementos en cola | Fixes y muestras pendientes de enviar; 0 si todo llegó |
| Conexión de comandos | `conectada` (el servidor acepta el certificado), `desconectada, reconectando`, `sin alta` |
| Envío al server | `activo, con el certificado de cliente` o `detenido hasta completar el alta` |
| Alta | `sin alta`, `falta el certificado` o `completa, válida hasta …` |

### Ficheros del locator (con root)

```sh
adb shell "su -c 'ls -R /data/data/$P/files'"
adb shell "su -c 'cat /data/data/$P/files/last.json'"        # último fix (o {"error":"no_fix"})
adb shell "su -c 'ls /data/data/$P/files/queue'"             # cola: vacía = todo enviado
adb shell "su -c 'cat /data/data/$P/files/commands-done'"    # comandos ejecutados: <id> ok|error
adb shell "su -c 'cat /data/data/$P/files/enrolment/device-api'"
```

`last.json` contiene una ubicación real: no lo pegues en issues ni en el repositorio.

### Servicio, permisos y notificación

```sh
adb shell pidof $P                                            # vacío = no está corriendo
adb shell dumpsys activity services $P | grep ServiceRecord   # un .LocationService
adb shell dumpsys package $P | grep -E 'LOCATION: granted|NOTIFICATIONS: granted'
adb shell dumpsys notification --noredact | grep -A3 "pkg=$P" | grep -o 'android.text=[^,]*'
adb shell dumpsys connectivity | grep -m1 'Active default network'   # «none» = sin red
adb logcat -d -b crash                                        # cierres inesperados
```

### Agente

```sh
adb shell "su -c 'cat /data/adb/atalaya/agent.log'"
adb shell "su -c 'ls /data/adb/modules'"                       # atalaya-agent instalado
```

### En el servidor (T310)

```sh
systemctl status atalaya-server
journalctl -u atalaya-server -n 100 --no-pager       # arranque y errores; no registra cada petición
journalctl -u cloudflared -n 100 --no-pager          # si las peticiones llegan por el túnel
curl -s http://127.0.0.1:8080/healthz                # device API en local: 200
curl -s http://127.0.0.1:8081/healthz                # panel en local: 200
curl -s http://127.0.0.1:8081/locations/<device-id>/latest   # último fix recibido (JSON)
curl -s http://127.0.0.1:8081/status/<device-id>             # estado del device (JSON)
```

Desde fuera, `curl https://<host-api>/healthz` sin certificado debe dar `403`: es Cloudflare exigiendo el
certificado.

### En el panel

La raíz `https://<host-panel>/` es el listado de devices: cada uno abre su mapa, `/map/<device-id>`, y el mapa vuelve
al listado con «← Devices». Desde el T310: `curl -s http://127.0.0.1:8081/devices`.

El mapa muestra los días que el servidor conserva: fixes y muestras se guardan **7 días** por defecto y luego se
purgan (`ATALAYA_RETENTION_HOURS`, de `1` a `87600` horas, en la configuración del T310). Haz copia de la base de datos
antes de bajarla: lo purgado no se recupera.

## 4. Cuándo envía el móvil

Desde #83 el **rastreo continuo está siempre activo** (#79, ADR 0006): no hay interruptor, y la notificación permanente
dice «Rastreo activo». Detalle en `apps/locator/README.md`, «Continuous tracking».

- **En movimiento:** un punto como mucho cada 2 min y 50 m, con Wi-Fi y celdas (nunca GPS en el rastreo). Se envía en
  el acto si hay red.
- **Al detenerse** (reconocimiento de actividad, `STILL`): un último punto y ninguna petición de ubicación activa
  hasta que vuelve a moverse.
- **Ubicaciones de otras apps:** se guardan gratis si están a 50 m o más del último punto.
- **Bajo demanda** (panel, servidor o shell: sección 5): un fix de alta precisión y una muestra de batería y red, como
  antes.

Además, el móvil envía cuando vuelve la red y hay elementos en cola, y en cada reintento tras un envío fallido (30 s,
1, 2, 4, 8 y hasta 15 min). Lo que no se envía en 7 días caduca en la cola.

El reconocimiento de actividad necesita el permiso `ACTIVITY_RECOGNITION`, que concede el agente 0.2.0 (#82). Sin él, el
rastreo funciona como si el móvil estuviera siempre en movimiento: más consumo. Comprobarlo:

```sh
adb shell dumpsys package $P | grep ACTIVITY_RECOGNITION    # granted=true
adb shell dumpsys location | grep -A2 $P                     # parado: sin peticiones activas del locator
```

Si el permiso se concedió con el servicio ya en marcha, el reconocimiento no arranca hasta reiniciarlo (#98):
`adb shell "su -c 'am force-stop $P'"`, y el agente lo vuelve a arrancar en ≤ 5 min.

La conexión de comandos sigue siempre abierta e intercambia pings cada 25-30 s; su consumo se mide en #89.

## 5. Forzar una ubicación

**Desde el panel**: botón «Actualizar ahora» del mapa. Llega al móvil al momento por la conexión de comandos, o
cuando se conecte si no tiene red.

**Desde el servidor**, lo mismo que el botón:

```sh
curl -s -X POST http://127.0.0.1:8081/locations/<device-id>/refresh   # status "sent" = entregado ya
```

**Desde el PC**, directamente en el móvil:

```sh
adb shell "su -c 'am start-foreground-service -n $P/.LocationService'"
```

En los tres casos aparece «Obteniendo la ubicación» durante como mucho 30 s. El fix se encola y se envía en el
acto, junto con lo que quedara en la cola. Al terminar, `last.json`, «Último envío al server» y el mapa cambian.

## 6. Problemas frecuentes

| Síntoma | Causa y arreglo |
| --- | --- |
| Hay elementos en cola y no bajan | Si falló un envío, el siguiente reintento espera 30 s, 1, 2, 4, 8 y hasta 15 min. Forzar una ubicación (sección 5) lo envía ya. Comprueba antes «Conexión de comandos». |
| «Conexión de comandos: desconectada, reconectando» con red | El servidor rechaza el certificado: falta el `device add`, o la huella no coincide. Mira `curl …/status/<device-id>` en el T310. |
| «sin alta» o «detenido hasta completar el alta» | Falta algún paso de la sección 2 en el móvil. |
| El mapa dice «El device no existe.» | El id de la URL no está dado de alta: elígelo desde el listado, en `/`. |
| `403` en `<host-api>` | Correcto sin certificado. El móvil lo presenta él solo. |
| Un permiso aparece «no concedido» | El agente lo vuelve a conceder en ≤ 5 min. Si no, mira `agent.log` y que el módulo esté instalado. |
| Tras reinstalar el locator con `uninstall` | La clave se perdió: repite la sección 2 y `device set-fingerprint` con la huella nueva. |

## 7. Pruebas sin red

```sh
adb shell cmd connectivity airplane-mode enable    # «desconectada, reconectando»; los fixes se encolan
adb shell cmd connectivity airplane-mode disable   # reconecta al momento y envía la cola
```

Un «Actualizar ahora» pedido sin red queda pendiente en el servidor y se ejecuta una vez al reconectar.

## 8. Retirar un device

**Suprimir** un device en el panel (solo se ofrece si lleva más de 7 días sin conexión) borra el device y todos sus
datos del servidor, pero **no revoca su certificado de cliente en Cloudflare**: el servidor no tiene credenciales de
Cloudflare. Mientras no lo revoques, el certificado sigue pasando el mTLS del edge (el servidor ya no reconoce su
huella y rechaza sus peticiones). Después de suprimirlo, revócalo a mano:

1. En Cloudflare: SSL/TLS › Client Certificates, busca el certificado del device (por su fecha de alta o su huella) y
   pulsa *Revoke*. La regla WAF del API bloquea desde ese momento cualquier petición con él.
2. Sin dashboard, con la API de Cloudflare: `DELETE /zones/<zone-id>/client_certificates/<certificate-id>` revoca el
   certificado.

## 9. Marcación fija en la SIM (FDN), opcional

La marcación fija (FDN, *Fixed Dialing Numbers*) limita las llamadas y los SMS salientes a los números de una lista
guardada en la propia SIM. Como la lista vive en la SIM, sigue valiendo aunque la SIM se ponga en otro móvil.

Es una capa **extra e independiente**: Atalaya no la necesita, y el locator, el agente, el server y el panel funcionan
igual con ella activada o sin ella. **No se gestiona en remoto**: ni el server, ni el panel, ni el locator, ni el agente
la activan, la desactivan, cambian su lista o muestran su estado. Cualquier cambio se hace a mano en el device.

### Antes de empezar

- Necesitas el **PIN2** de la SIM. Es distinto del PIN de la SIM. Tras varios intentos fallidos se bloquea, y entonces
  hace falta el **PUK2** del operador. Guarda el PIN2 y el PUK2 fuera del repositorio y no los escribas en issues.
- Decide qué números añadir: todos aquellos a los que el device tenga que llamar o enviar SMS. Una llamada o un SMS a un
  número que no está en la lista **no sale**.
- El nombre de los menús puede variar según la versión de Android, y la SIM o el operador pueden no admitir la marcación
  fija.

### Activarla (a mano, una sola vez)

1. En el device, abre la app Teléfono › Ajustes › Llamadas (o Ajustes de llamada) › Marcación fija (FDN). Con dos SIM,
   elige la SIM.
2. Entra en la lista de números de marcación fija y añade cada número permitido (`<nombre>`, `<número>`). Cada alta pide
   el PIN2.
3. Vuelve al menú de marcación fija y pulsa «Activar marcación fija». Escribe el PIN2.

### Comprobarla

No llames a un número de emergencia para probarla.

1. Llama a un número de la lista: la llamada sale.
2. Llama a un número que no está en la lista: la llamada no sale.
3. Con datos móviles, la pantalla de estado del locator sigue mostrando «Conexión de comandos: conectada».

### Deshacerla

En el mismo menú (Marcación fija), pulsa «Desactivar marcación fija» y escribe el PIN2. La lista queda guardada en la
SIM y se puede volver a activar.

## 10. Releases

Cada merge a `main` que toca `server/`, `apps/locator/` o `agent/` publica una release de GitHub `v<fecha>` (workflow
`Release`) con todo construido desde el mismo commit:

- `atalaya-server-x86_64-linux-<fecha>`: el binario estático del server.
- `atalaya-locator-<fecha>.apk`: el locator.
- `atalaya-agent-<versión>.zip`: el módulo Magisk.
- `SHA256SUMS`.

También se lanza a mano desde la pestaña Actions → Release → Run workflow.

### La clave de firma del locator

Android solo instala una actualización firmada con la misma clave que la app instalada, y desinstalar el locator
destruye su clave mTLS (hay que volver a darlo de alta). El locator instalado está firmado con la clave debug del PC de
desarrollo, `~/.android/debug.keystore`, así que la release usa esa misma clave, guardada como secret del repositorio.
Sin el secret, el workflow falla en lugar de publicar un APK firmado con otra clave.

Una vez, desde el PC de desarrollo:

```sh
base64 -w0 ~/.android/debug.keystore | gh secret set LOCATOR_DEBUG_KEYSTORE_B64 --repo redjhawk/atalaya
```

Guarda también una copia del fichero fuera del PC (gestor de contraseñas o USB): si se pierde, ninguna actualización
se instala encima del locator actual.

### Instalar una release

1. Comprueba los ficheros: `sha256sum -c SHA256SUMS`.
2. Server: pruébalo contra una copia de la base de datos en otros puertos antes de sustituir el servicio.
3. Locator: `adb install -r atalaya-locator-<fecha>.apk` (se instala encima y conserva el alta).
4. Agente: instala el ZIP desde Magisk y reinicia.
