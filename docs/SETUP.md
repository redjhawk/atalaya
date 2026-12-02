# Setup — pasos manuales

Pasos que solo puede hacer una persona, con acceso al panel de Cloudflare, al T310 o al device. Cada
apartado corresponde a una issue `ready-for-human`.

No se guarda nada sensible en el repo: certificados, claves, hostnames reales y tokens se quedan
fuera. Los ejemplos usan `api-test.tudominio`.


El manejo diario (ver qué ha enviado el móvil, forzar una ubicación, diagnosticar) está en `docs/OPERATIONS.md`.

## 1. Comprobar el mTLS en Cloudflare (issue #9)

Confirma que el plan actual de Cloudflare permite lo que exige
`docs/adr/0003-device-mtls-behind-cloudflare.md`: emitir certificados de cliente, exigir mTLS en un
hostname y reenviar la huella del certificado al origen. Bloquea casi todos los tickets del server.

Los nombres de los menús de Cloudflare pueden cambiar; hay que guiarse por el nombre de la función.

### 1.1 Hostname de prueba hacia el T310

En Zero Trust → Networks → Tunnels, abrir el túnel y añadir un *Public Hostname*, por ejemplo
`api-test.tudominio`, apuntando a `http://localhost:8080`.

### 1.2 Crear el certificado de cliente

En el panel del dominio: SSL/TLS → Client Certificates → *Create Certificate*.

- Dejar que Cloudflare genere la clave privada y el CSR. Para la prueba vale; en el device real la
  clave la genera el móvil y no sale de él.
- Guardar el certificado y la clave como `prueba.pem` y `prueba.key`, fuera del repo. La clave solo
  se muestra una vez.

### 1.3 Activar mTLS en el hostname

En la misma página, sección *Hosts*, pulsar *Edit* y añadir `api-test.tudominio`.

### 1.4 Regla que bloquea sin certificado

En la misma página de Client Certificates, pulsar *Create mTLS rule*. Abre una regla WAF ya
rellenada: elegir el hostname `api-test.tudominio` y dejar la acción en *Block*.

Antes de guardar, revisar la expresión que genera. Debe bloquear tanto la falta de certificado
válido como un certificado revocado; si solo comprueba lo primero, editarla hasta que quede así:

```
(http.host eq "api-test.tudominio" and (not cf.tls_client_auth.cert_verified or cf.tls_client_auth.cert_revoked))
```

Sin la parte de `cert_revoked`, el paso 1.9 falla: un certificado revocado seguiría entrando.

La regla también se puede crear a mano en Security → WAF → Custom rules → *Create rule*.

### 1.5 Regla que reenvía la huella

Dentro del dominio (no en la vista de cuenta ni en Zero Trust): Rules → Overview → *Create rule* →
*Request Header Transform Rule*. En paneles antiguos es Rules → Transform Rules → *Modify Request
Header*.

- Cuándo: hostname igual a `api-test.tudominio`.
- Acción: *Set dynamic*, cabecera `X-Client-Cert-Sha256`, valor
  `cf.tls_client_auth.cert_fingerprint_sha256`.

Alternativa si no aparece ese tipo de regla: Rules → Settings → *Managed Transforms* y activar
*Add TLS client auth headers*. Añade varias cabeceras `cf-cert-*`; la de la huella debería ser
`cf-cert-fingerprint-sha256`. Se aplica a todo el dominio, no solo al hostname de prueba.

Sea cual sea la vía, anotar el nombre exacto de la cabecera que llega en el paso 1.7: es el que se
configura en el server.

Si no hay forma de reenviar la huella, no está disponible en el plan y hay que replantear el
ADR 0003.

### 1.6 Escuchar en el T310

```sh
nc -l -p 8080
```

Imprime la petición tal como llega. Según la variante de `nc` puede ser `nc -l 8080`.

`nc` no responde, así que Cloudflare acaba devolviendo un error. Si se prefiere un origen que imprima
las cabeceras y conteste 200:

```sh
python3 -c '
import http.server
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        print(self.headers)
        self.send_response(200); self.end_headers(); self.wfile.write(b"ok\n")
http.server.HTTPServer(("127.0.0.1", 8080), H).serve_forever()'
```

### 1.7 Probar desde otro equipo

```sh
curl -v --max-time 5 https://api-test.tudominio/
curl -v --max-time 5 --cert prueba.pem --key prueba.key https://api-test.tudominio/
```

- La primera debe dar **403** y no aparecer en `nc`.
- La segunda debe aparecer en `nc` con la cabecera `X-Client-Cert-Sha256`. El `curl` se queda
  esperando o da error porque `nc` no responde; es normal.

Cómo leer el resultado de la segunda petición:

- **403**: Cloudflare no da el certificado por válido. Revisar el paso 1.3 y la regla del 1.4; en
  Security → Events aparece la regla que bloqueó.
- **502**: el certificado ha pasado y el fallo está después, entre el túnel y el origen. No hay nada
  escuchando en el puerto, o `cloudflared` corre en otra máquina o en un contenedor y su `localhost`
  no es el del T310. Probar con `http://127.0.0.1:8080` o con la IP del equipo en la configuración
  del túnel.

### 1.8 Comparar la huella

```sh
openssl x509 -in prueba.pem -noout -fingerprint -sha256 | tr -d ':' | tr 'A-F' 'a-f'
```

Debe coincidir con el valor de la cabecera.

### 1.9 Revocar y repetir

En Client Certificates, revocar el certificado de prueba, volver a lanzar `nc` y repetir la segunda
petición: ahora debe dar **403**.

### 1.10 Resultado

La comprobación está superada si:

- [ ] se pudo crear el certificado y activar mTLS en el hostname,
- [ ] sin certificado la petición recibe 403,
- [ ] con certificado llega al origen con la huella correcta,
- [ ] tras revocar vuelve a recibir 403.

Anotar el resultado y el nombre de la cabecera en el ADR 0003, marcar la casilla de prerrequisitos
del README y cerrar la issue #9. Si algo falla, reabrir el ADR 0003 antes de implementar la
autenticación.

Al terminar, borrar el hostname de prueba y sus reglas, o renombrarlos al hostname definitivo de la
API. Borrar `prueba.pem` y `prueba.key`.

## 2. Poner en marcha la fábrica de agentes

La fábrica (`.factory/`, referencia en `.factory/core/docs/WORKFLOW.md`) necesita dos secretos del
repositorio y un interruptor. Los secretos solo los puede crear el propietario.

### 2.1 Secreto `CLAUDE_CODE_OAUTH_TOKEN`

```sh
claude setup-token
gh secret set CLAUDE_CODE_OAUTH_TOKEN
```

### 2.2 Secreto `FACTORY_TOKEN`

Es un token personal del propietario. La fábrica lo usa para subir ramas, comentar, abrir y fusionar
PR; los agentes nunca lo ven.

1. En GitHub: Settings → Developer settings → Personal access tokens → Fine-grained tokens →
   *Generate new token*.
2. *Repository access*: *Only select repositories*, solo este repositorio.
3. *Repository permissions*, en lectura y escritura: **Contents**, **Issues**, **Pull requests** y
   **Actions**. Los tres primeros los pide la fábrica; *Actions* lo usan el supervisor y la
   reparación para leer los runs y relanzarse.
4. Copiar el valor, que solo se muestra una vez, y guardarlo:

   ```sh
   gh secret set FACTORY_TOKEN
   ```

El token caduca en la fecha elegida al crearlo. Cuando caduque, la fábrica deja de funcionar hasta
renovarlo y volver a guardar el secreto.

### 2.3 Encender y apagar el supervisor

El supervisor lanza la siguiente issue de la cola y reanuda los runs interrumpidos. Está apagado
solo cuando la variable del repositorio `FACTORY_SUPERVISOR` vale exactamente `off`; con cualquier
otro valor, o sin la variable, está encendido.

```sh
gh variable set FACTORY_SUPERVISOR --body off   # apagar
gh variable delete FACTORY_SUPERVISOR           # encender
gh workflow run factory-supervisor.yml          # lanzarlo ya, sin esperar los 15 minutos
```

Otros frenos:

- `gh variable set FACTORY_MAX_ACTIVE --body 0`: no lanza issues nuevas, pero sigue reanudando las
  que ya están en curso.
- Etiqueta `factory-hold` en una issue: el supervisor no la coge. Debe llevarla toda issue que sea
  una spec con sub-issues, que necesite a una persona o que no esté lista.

### 2.4 Lanzar una issue a mano

Poner la etiqueta `ai-dev` a una issue escrita por el propietario. Un comentario del propietario en
esa issue reanuda un run que se paró a preguntar.

## 3. Comprobar el Keystore del XCover 5 (issue #10)

Comprueba que una clave generada en Android Keystore queda en hardware aunque Knox esté quemado, de lo que
depende el mTLS del ADR 0003. Hace falta el móvil físico con la depuración USB activada.

### 3.1 Herramientas

En el equipo que compila (Debian):

1. JDK, no solo el JRE: `sudo apt install openjdk-21-jdk-headless`. Comprobar con `javac -version`.
2. Command-line tools del Android SDK, de https://developer.android.com/studio#command-line-tools-only,
   descomprimidas para que exista `$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager`.
3. Variables, en `~/.bashrc`:
   ```sh
   export ANDROID_HOME=$HOME/src/androidSdk
   export PATH=$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$PATH
   ```
4. Plataforma y build-tools (el aviso de que `sdkmanager` está obsoleto no impide usarlo):
   ```sh
   sdkmanager --licenses
   sdkmanager "platforms;android-35" "build-tools;35.0.0"
   ```
5. Gradle 8.10.2 (binary-only, de https://gradle.org/releases/), solo para generar el wrapper.

### 3.2 Comprobación sin app

```sh
adb shell pm list features | grep -i keystore
```

Debe aparecer `android.hardware.hardware_keystore`. Si no aparece, hay que replantear el ADR 0003.

### 3.3 App de prueba

Una app desechable, fuera del repositorio (por ejemplo en `~/src/keystore-probe`), con estos ficheros.

`settings.gradle.kts`:

```kotlin
pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "keystore-probe"
include(":app")
```

`build.gradle.kts`:

```kotlin
plugins {
    id("com.android.application") version "8.7.3" apply false
    id("org.jetbrains.kotlin.android") version "2.0.21" apply false
}
```

`gradle.properties`:

```properties
android.useAndroidX=true
org.gradle.jvmargs=-Xmx2g
```

`app/build.gradle.kts`:

```kotlin
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "probe.keystore"
    compileSdk = 35
    defaultConfig {
        applicationId = "probe.keystore"
        minSdk = 30
        targetSdk = 35
        versionCode = 1
        versionName = "1"
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
}
```

`app/src/main/AndroidManifest.xml`:

```xml
<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <application android:label="Keystore probe">
        <activity android:name=".MainActivity" android:exported="true">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
    </application>
</manifest>
```

`app/src/main/java/probe/keystore/MainActivity.kt`:

```kotlin
package probe.keystore

import android.app.Activity
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyInfo
import android.security.keystore.KeyProperties
import android.util.Base64
import android.util.Log
import android.widget.ScrollView
import android.widget.TextView
import java.security.KeyFactory
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.Signature

/** Generates an EC key in AndroidKeyStore, reports where it lives, signs with it and dumps the attestation chain. */
class MainActivity : Activity() {
    private val out = StringBuilder()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        runCatching { probe() }.onFailure { report("ERROR: $it") }
        setContentView(ScrollView(this).apply {
            addView(TextView(this@MainActivity).apply { text = out; setPadding(32, 32, 32, 32); setTextIsSelectable(true) })
        })
    }

    private fun report(line: String) {
        Log.i(TAG, line)
        out.appendLine(line)
    }

    private fun probe() {
        report("Device: ${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})")
        val pm = packageManager
        report("feature hardware_keystore: ${pm.hasSystemFeature(PackageManager.FEATURE_HARDWARE_KEYSTORE)}")
        report("feature strongbox_keystore: ${pm.hasSystemFeature(PackageManager.FEATURE_STRONGBOX_KEYSTORE)}")

        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        ks.deleteEntry(ALIAS)
        val kpg = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, "AndroidKeyStore")
        kpg.initialize(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_SIGN)
                .setDigests(KeyProperties.DIGEST_SHA256)
                .setAttestationChallenge("atalaya-probe".toByteArray())
                .build()
        )
        val kp = kpg.generateKeyPair()

        val info = KeyFactory.getInstance(kp.private.algorithm, "AndroidKeyStore")
            .getKeySpec(kp.private, KeyInfo::class.java)
        if (Build.VERSION.SDK_INT >= 31) {
            val level = when (info.securityLevel) {
                KeyProperties.SECURITY_LEVEL_SOFTWARE -> "SOFTWARE"
                KeyProperties.SECURITY_LEVEL_TRUSTED_ENVIRONMENT -> "TRUSTED_ENVIRONMENT"
                KeyProperties.SECURITY_LEVEL_STRONGBOX -> "STRONGBOX"
                else -> "UNKNOWN (${info.securityLevel})"
            }
            report("securityLevel: $level")
        } else {
            @Suppress("DEPRECATION")
            report("isInsideSecureHardware: ${info.isInsideSecureHardware} (API < 31, no securityLevel)")
        }

        val data = "hola atalaya".toByteArray()
        val sig = Signature.getInstance("SHA256withECDSA").run { initSign(kp.private); update(data); sign() }
        val ok = Signature.getInstance("SHA256withECDSA").run { initVerify(kp.public); update(data); verify(sig) }
        report("signature: ${sig.size} bytes, verifies: $ok")

        val chain = ks.getCertificateChain(ALIAS)
        report("attestation chain: ${chain.size} certificates (PEM in logcat, tag $TAG-chain)")
        chain.forEachIndexed { i, cert ->
            val pem = "-----BEGIN CERTIFICATE-----\n" +
                Base64.encodeToString(cert.encoded, Base64.DEFAULT) + "-----END CERTIFICATE-----"
            pem.lines().forEach { Log.i("$TAG-chain", "[$i] $it") }
        }
        report("DONE")
    }

    companion object {
        const val TAG = "probe"
        const val ALIAS = "atalaya-probe"
    }
}
```

### 3.4 Compilar y ejecutar

```sh
cd ~/src/keystore-probe
~/src/gradle-8.10.2/bin/gradle wrapper --gradle-version 8.10.2
echo "sdk.dir=$ANDROID_HOME" > local.properties
./gradlew installDebug
```

Abrir «Keystore probe» en el móvil y leer el resultado en pantalla o con `adb logcat -s probe`. La cadena de
atestación sale en PEM con `adb logcat -d -s probe-chain`, por si se quiere pasar por un parser de atestación.
Al terminar: `adb uninstall probe.keystore`.

Resultado esperado:

- `feature hardware_keystore: true`.
- `securityLevel: TRUSTED_ENVIRONMENT` o `STRONGBOX`. Con `SOFTWARE`, el mTLS sigue siendo viable, pero root
  podría copiar la clave, y hay que anotarlo en el ADR 0003.
- `signature: … verifies: true`.

### 3.5 Resultado

Comprobado el 2026-11-30 en el SM-G525F (Android 14, Knox quemado):

```text
feature hardware_keystore: true
feature strongbox_keystore: false
securityLevel: TRUSTED_ENVIRONMENT
signature: 72 bytes, verifies: true
attestation chain: 4 certificates
```

Anotado en el ADR 0003 y en la casilla de prerrequisitos del README.

## 4. Primer despliegue del servidor en el T310 (issue #19)

Es una operación manual de producción. La ejecuta una persona y debe hacerse después de haber completado
las pruebas de mTLS (#9), el panel (#14) y el resto de prerequisitos. No añadas certificados, claves,
huellas, nombres de host ni datos reales a Git.

Los nombres siguientes son ficticios; sustitúyelos solo en la configuración del equipo y de Cloudflare.

### 4.0 Secuencia completa de ejecución

El despliegue se ejecutará en este orden:

1. Recibirás acceso SSH al T310 y confirmarás una cuenta que pueda usar `sudo`.
2. En este PC revisaré el estado limpio del repositorio, la arquitectura objetivo y las herramientas Rust.
3. Elegiremos juntos una versión UTC `YYYYMMDDHHMMSS`, por ejemplo `20261130230155`.
4. Compilaré en este PC el binario estático `x86_64-unknown-linux-musl` y ejecutaré los tests del server.
5. Generaré el checksum SHA-256, crearé el tag `server-v<versión>` y publicaré una GitHub Release con el
   binario y `SHA256SUMS`. No usaré `latest` ni sobrescribiré un tag existente.
6. Sobre el T310 comprobaré la distribución, arquitectura, systemd, puertos libres, usuario y rutas actuales.
7. Haré copias numeradas en `/var/backups/atalaya` de la base SQLite y del binario instalado, si existe.
8. Descargaré únicamente la release exacta elegida y comprobaré su arquitectura y SHA-256.
9. Instalaré el binario en `/opt/atalaya/bin/atalaya-server` y crearé o actualizaré el usuario y directorios.
10. Crearé o actualizaré `/etc/systemd/system/atalaya-server.service`, apuntando a
    `/var/lib/atalaya/atalaya.db`, puerto API `8080`, puerto panel `8081` y
    `x-client-cert-sha256` como cabecera de huella.
11. Activaré `atalaya-server`, comprobaré los health checks locales y probaré que reinicia después de una
    parada controlada.
12. Verificaré el estado existente de `cloudflared` y sus puertos, sin leer secretos, copiar
    `/etc/cloudflared/config.yml` ni modificar el servicio. Confirmaré separadamente con el operador que
    el hostname API ya apunta a `127.0.0.1:8080`, el panel a `127.0.0.1:8081`, y que siguen activos mTLS,
    login, cabecera de huella y WebSocket.
13. Registraré el device por CLI usando su huella SHA-256 real; no copiaré su certificado privado ni su
    clave al servidor ni al repositorio.
14. Ejecutaré la prueba sin certificado, con el certificado inscrito y con el panel autenticado.
15. Verificaré reinicio del T310 o reinicio del server según el alcance acordado, dejaré journalctl y
    comprobaciones documentadas y te entregaré el resultado exacto.

No se realizarán cambios irreversibles sin una confirmación previa. No se revocará el certificado actual,
no se borrará la base existente, no se abrirán puertos públicos y no se tocará la configuración privada
de Cloudflare.

No hay una configuración temporal que haya que tirar después.

### 4.1 Crear la release y descargarla en el T310

La compilación se hará en este PC, no en el T310. La instalación se hará desde una GitHub Release exacta,
nunca desde `latest`. La versión se decide en UTC y sigue el formato de `YYYYMMDDHHMMSS`, registrado en
`docs/adr/0004-server-release-versioning.md`. Por ejemplo: `20261130230155`.

El operador elige la versión una sola vez y confirma que no existe aún como tag. Desde la raíz del
repositorio ejecuta:

```sh
VERSION=20261130230155
TAG="server-v${VERSION}"
ASSET="atalaya-server-x86_64-linux-${VERSION}"

cargo test --manifest-path server/Cargo.toml --locked
cargo build --manifest-path server/Cargo.toml --release --locked \
  --target x86_64-unknown-linux-musl

cp "server/target/x86_64-unknown-linux-musl/release/atalaya-server" "$ASSET"
sha256sum "$ASSET" > SHA256SUMS
cat SHA256SUMS
```

Si el tag todavía no existe, crea la release desde el commit revisado:

```sh
git diff --check
git rev-parse HEAD
gh release create "$TAG" "$ASSET" SHA256SUMS \
  --repo redjhawk/atalaya \
  --title "Atalaya server $VERSION" \
  --notes "Static server release for x86_64-unknown-linux-musl."
```

No publiques ningún artefacto a partir de una copia no revisada ni reutilices un tag existente.
El contenido de SHA256SUMS debe corresponder al asset antes de continuar.

En el T310, con acceso SSH autenticado y antes de cambiar el binario instalado, haz una copia de seguridad:

```sh
sudo install -d -o root -g root /var/backups/atalaya
sudo cp -a /var/lib/atalaya/atalaya.db "/var/backups/atalaya/atalaya.db.$(date -u +%Y%m%d%H%M%S)"
if [[ -f /opt/atalaya/bin/atalaya-server ]]; then
  sudo cp -a /opt/atalaya/bin/atalaya-server "/var/backups/atalaya/atalaya-server.$(date -u +%Y%m%d%H%M%S)"
fi
```

Descarga y verifica exactamente la release elegida:

```sh
VERSION=20261130230155
TAG="server-v${VERSION}"
ASSET="atalaya-server-x86_64-linux-${VERSION}"

cd /tmp
gh release download "$TAG" --repo redjhawk/atalaya --pattern "$ASSET" --pattern SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
file "$ASSET"
```

El resultado de `file` debe identificar un binario ELF 64 bits para x86-64 y `sha256sum --check` debe
terminar con `: OK`. Solo entonces se instala:

```sh
sudo useradd --system --home /var/lib/atalaya --shell /usr/sbin/nologin atalaya \
  2>/dev/null || true
sudo install -d -o atalaya -g atalaya /var/lib/atalaya
sudo install -d -o root -g root /opt/atalaya/bin
sudo install -o root -g root -m 0755 "/tmp/$ASSET" /opt/atalaya/bin/atalaya-server
sudo /opt/atalaya/bin/atalaya-server --help >/dev/null
```

No se copia en el repositorio ni se cambia la base SQLite. La ubicación, el usuario y los permisos anteriores
se conservan. Si el binario ya estaba instalado, esta operación reemplaza únicamente `/opt/atalaya/bin/atalaya-server`.

### 4.2 Crear la unidad systemd

Crea `/etc/systemd/system/atalaya-server.service` con valores de ejemplo:

```ini
[Unit]
Description=Atalaya server
After=network.target

[Service]
Type=simple
User=atalaya
Group=atalaya
Environment=ATALAYA_DATABASE_PATH=/var/lib/atalaya/atalaya.db
Environment=ATALAYA_DEVICE_PORT=8080
Environment=ATALAYA_PANEL_PORT=8081
Environment=ATALAYA_FINGERPRINT_HEADER=x-client-cert-sha256
ExecStart=/opt/atalaya/bin/atalaya-server
Restart=always
RestartSec=5

[Install]
WantedBy=multi-user.target
```

Arranca y verifica el servicio:

```sh
sudo systemctl daemon-reload
sudo systemctl enable --now atalaya-server
sudo systemctl status atalaya-server
curl -i http://127.0.0.1:8080/healthz
curl -i http://127.0.0.1:8081/healthz
```

Ambos health checks deben responder `200` mientras SQLite funciona. La unidad reinicia el proceso si cae;
comprueba el reinicio provocando una parada controlada solo durante la instalación:

```sh
sudo systemctl stop atalaya-server
sudo systemctl start atalaya-server
sudo systemctl is-active atalaya-server
```

### 4.3 Verificar el túnel existente

No se crea, copia ni modifica `/etc/cloudflared/config.yml`. Ya existe un servicio cloudflared en el
T310 y se mantiene como está. Solo se necesita que los dos Public Hostnames ya configurados apunten a los
listeners locales correctos:

- El hostname API, que exige mTLS, apunta a `http://127.0.0.1:8080`.
- El hostname panel, protegido por Cloudflare Access, apunta a `http://127.0.0.1:8081`.

Antes de probar, verifica únicamente el estado del servicio existente:

```sh
systemctl status cloudflared --no-pager
journalctl -u cloudflared -n 50 --no-pager
ss -ltnp | grep -E ':(8080|8081)\b'
```

La primera línea debe mostrar `active (running)`, o el estado equivalente configurado en el equipo.
Debe existir una escucha en `127.0.0.1:8080` y otra en `127.0.0.1:8081`, y ambas deben pertenecer a
`atalaya-server`. No se añade ningún listener en una dirección pública.

En Cloudflare se conservan las siguientes reglas ya previstas:

1. El hostname API usa mTLS y bloquea certificados no verificados o revocados.
2. Una Transform Rule escribe `X-Client-Cert-Sha256` con
   `cf.tls_client_auth.cert_fingerprint_sha256`.
3. El hostname panel usa Cloudflare Access con login interactivo.
4. `/ws/*` admite upgrades WebSocket y tiene un idle timeout superior a 30 segundos.

El agente no abre ni modifica el panel de Cloudflare. Estos requisitos se muestran al operador para que los
confirme antes de la prueba. Después de reiniciar el T310, comprobar se puede ejecutar sin modificar:

```sh
systemctl is-active cloudflared
systemctl is-active atalaya-server
```
