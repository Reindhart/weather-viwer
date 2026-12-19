# Licencia / License

Este proyecto es de código disponible para uso no comercial (Source-Available) y está licenciado íntegramente bajo PolyForm Noncommercial 1.0.0 (ver LICENSE):
- Permitido: Estudiar, modificar, compilar y ejecutar el backend y los clientes (Web, Móvil y Escritorio) exclusivamente para fines personales, educativos o sin fines de lucro.
- No permitido: Vender el software, ofrecerlo como servicio comercial, monetizarlo mediante anuncios o suscripciones, ni publicar clones comerciales en tiendas de aplicaciones sin autorización expresa del autor.
- Dependencias de terceros: Las librerías de código abierto incluidas en los ejecutables se detallan en THIRD_PARTY_NOTICES.md.

## Fuentes de Datos Meteorológicos y Cartográficos

- Open-Meteo (CC BY 4.0): Datos meteorológicos y de calidad del aire (pronósticos horarios, semanales y bloques de 15 minutos) bajo licencia Creative Commons Attribution 4.0 (requiere atribución visible en la interfaz de cada aplicación).
- NOAA / NHC / NASA GIBS (Dominio Público): Imágenes satelitales (GOES-16/18) y capas GIS oficiales de trayectoria y radios de viento de ciclones tropicales.
- RainViewer API: Mosaicos (tiles) de radar de precipitación sujetos a los términos de uso de su API.
- OpenFreeMap / OpenMapTiles / OpenStreetMap (ODbL): Cartografía base vectorial abierta para los estilos del mapa (© OpenMapTiles, © colaboradores de OpenStreetMap).
- OpenWeather (CC BY-SA 4.0): Capas opcionales del mapa (nubes, temperatura, viento y presión) vía el backend, sujetas a los términos de su plan gratuito.

# Ecosistema Meteorológico y Radar de Nubes en Tiempo Real

## 1. Contexto y Visión del Proyecto

Este proyecto consiste en una plataforma meteorológica multiplataforma diseñada bajo principios de **alto rendimiento nativo, bajo consumo de memoria y dependencias open source**. A diferencia de las aplicaciones convencionales basadas en motores web incrustados (Electron, Tauri, Capacitor o React Native), cada cliente utiliza herramientas que compilan a código nativo o renderizan directamente mediante aceleración por hardware (GPU).

### Objetivos Principales
* **Pronóstico Completo:** Visualización de condiciones actuales, pronóstico por hora, pronóstico semanal e índices de calidad del aire (PM2.5, PM10, ozono, etc.).
* **Mapa de Nubes y Radar en Tiempo Real:** Visualización interactiva acelerada por GPU con animación de capas de radar meteorológico y nubosidad.
* **Alertas Inteligentes de Precipitación (Nowcasting):** Detección de aproximación de lluvias o tormentas hacia la ubicación del usuario, calculando trayectoria, tiempo estimado de llegada, intensidad (reflectividad/mm por hora) y duración estimada.
* **Cero Dependencias Pesadas:** Eliminación de navegadores intermedios en escritorio y móvil, garantizando arranque instantáneo y consumo mínimo de RAM.

---

## 2. Arquitectura del Sistema

El proyecto se organiza como un **monorepo** donde un backend centralizado en Rust gestiona la ingesta de datos meteorológicos, el almacenamiento en caché, el cálculo de trayectorias de tormentas y la entrega de información hacia tres clientes especializados.

```text
weather-radar-ecosystem/
├── backend/           # API REST/SSE en Rust (Axum + Tokio)
├── web/               # Cliente Web ligero en SvelteKit
├── mobile/            # Cliente Móvil nativo en Kotlin Multiplatform (KMP)
├── desktop/           # Cliente de Escritorio nativo en Rust (Iced)
└── README.md          # Documentación principal del repositorio
```

### Flujo de Datos e Infraestructura

1. **Ingesta y Procesamiento (Backend):**
   * Consulta periódica a proveedores abiertos de clima y radar (Open-Meteo, RainViewer / datos satelitales NOAA GOES).
   * Cálculo de vectores de desplazamiento de nubes (flujo óptico) para estimar llegada, fuerza y duración de precipitaciones.
2. **Capa de Caché y Persistencia:**
   * **Redis (Local en WSL / Upstash en Producción):** Almacena respuestas de pronósticos y metadatos de radar con tiempos de expiración (TTL) cortos (5 a 10 minutos) para reducir latencia a milisegundos y evitar límites de peticiones externas.
   * **PostgreSQL (Local en Windows / Neon.tech en Producción):** Almacena configuraciones de usuario, ubicaciones guardadas, historial de alertas y consultas geoespaciales.
3. **Clientes Multiplataforma:**
   * Consumen los endpoints JSON del backend y renderizan mapas vectoriales más capas raster de nubes directamente sobre la GPU de cada dispositivo.

### Entornos de Despliegue

| Componente | Entorno de Desarrollo (Local) | Entorno de Producción (Nube) |
| :--- | :--- | :--- |
| **Backend** | Ejecución nativa con `cargo run` (`localhost:8000`) | Contenedor Docker en **Koyeb** (0.1 vCPU, 512 MB, Washington D.C.) |
| **Base de Datos** | PostgreSQL local | **Neon.tech** (Serverless Postgres) |
| **Caché** | Redis ejecutándose en WSL2 | **Upstash Redis** (TLS `rediss://`) |
| **Web** | Servidor local Vite (`pnpm dev`) | Hosting estático / Edge (Vercel, Cloudflare Pages o Fly.io) |
| **Escritorio** | Binario nativo compilado con Cargo | Binarios nativos para Windows, Linux y macOS |
| **Móvil** | Emulador / Dispositivo físico vía Android Studio | Paquete nativo Android (APK/AAB) y soporte iOS (KMP) |

---

## 3. Stack Tecnológico y Dependencias Open Source

### A. Backend (`backend/` — Rust)
Encargado de la lógica de negocio, concurrencia, caché y procesamiento meteorológico.

* **Lenguaje:** Rust (Edición 2021/2024)
* **Dependencias Principales (`Cargo.toml`):**
  * `axum`: Framework web ergonómico y de alto rendimiento construido sobre Tokio.
  * `tokio` (`features = ["full"]`): Runtime asíncrono para manejar peticiones concurrentes.
  * `reqwest` (`features = ["json", "rustls"]`): Cliente HTTP asíncrono sin dependencias de OpenSSL del sistema.
  * `serde` & `serde_json`: Serialización y deserialización rápida de estructuras JSON.
  * `redis` (`features = ["tokio-rustls-comp", "tls-rustls-webpki-roots", "connection-manager"]`): Cliente asíncrono para Redis local y Upstash (`rediss://` con rustls, sin OpenSSL).
  * `sqlx` y `tower-http` (CORS) se agregarán cuando haya base de datos y la web se sirva desde otro dominio.
  * `dotenvy`: Carga de variables de entorno desde `.env` en desarrollo.
  * `tracing` & `tracing-subscriber`: Registro estructurado de logs y diagnósticos.

### B. Cliente Web (`web/` — SvelteKit)
Interfaz web reactiva sin Virtual DOM, compilada a JavaScript puro altamente optimizado.

* **Framework:** SvelteKit + TypeScript (gestor de paquetes `pnpm`)
* **Dependencias Principales (`package.json`):**
  * `maplibre-gl`: Motor de renderizado de mapas vectoriales y capas raster (radar de nubes) acelerado por WebGL, fork 100% open source de Mapbox.
  * `@types/maplibre-gl`: Definiciones de tipos para TypeScript.

### C. Cliente de Escritorio (`desktop/` — Rust + Iced)
Aplicación de escritorio multiplataforma que renderiza la interfaz directamente sobre la GPU mediante `wgpu` (Vulkan, Metal, DirectX) sin motores de navegador.

* **Lenguaje:** Rust
* **Dependencias Principales (`Cargo.toml`):**
  * `iced` (`features = ["tokio", "image", "canvas", "wgpu"]`): Framework GUI nativo inspirado en Elm, con soporte para dibujo personalizado en `Canvas` para mosaicos de mapas y animaciones de radar.
  * `reqwest` (`features = ["json", "rustls"]`): Comunicación con el backend en Rust.
  * `serde` & `serde_json`: Parseo de modelos de clima y alertas.

### D. Cliente Móvil (`mobile/` — Kotlin Multiplatform)
Aplicación móvil nativa con lógica y UI compartida mediante Compose Multiplatform, compilando a código nativo sin puentes de JavaScript.

* **Lenguaje:** Kotlin
* **Dependencias Principales (`build.gradle.kts`):**
  * **Compose Multiplatform:** Framework declarativo de interfaz de usuario acelerado por hardware (Skia/Android Canvas).
  * `io.ktor:ktor-client-core`: Cliente HTTP multiplataforma basado en corrutinas.
  * `io.ktor:ktor-client-okhttp`: Motor de red nativo para Android.
  * `io.ktor:ktor-client-content-negotiation` & `ktor-serialization-kotlinx-json`: Serialización JSON nativa en Kotlin.
  * `org.jetbrains.kotlinx:kotlinx-coroutines-core`: Programación asíncrona estructurada.
  * `org.maplibre.gl:android-sdk`: SDK nativo de MapLibre para Android con renderizado OpenGL/Vulkan de mapas y capas meteorológicas.

### E. Fuentes de Datos Meteorológicos y Cartográficos (Open Source / Abiertos)
* **Open-Meteo (datos CC BY 4.0):** API meteorológica abierta para pronósticos horarios, semanales y calidad del aire sin necesidad de claves propietarias para uso no comercial.
* **RainViewer API / Datos Satelitales NOAA (GOES-16/18):** Proveedores de mosaicos (tiles) de radar de precipitación y nubosidad en tiempo real para superposición sobre MapLibre.
* **OpenFreeMap / OpenMapTiles / OpenStreetMap:** Cartografía base vectorial abierta para los estilos del mapa.
* **OpenWeather (CC BY-SA 4.0):** Capas opcionales de nubes, temperatura, viento y presión (requiere API key en el backend).

---

## 4. Convenciones de Configuración Local

### Variables de Entorno del Backend (`backend/.env`)
```env
APP_ENV=development

# Postgres en Neon: en desarrollo, una rama de prueba (puede ser temporal).
DEV_POSTGRES_URL=
DEV_REDIS_URL=

PROD_POSTGRES_URL=postgres://user:pass@ep-xyz.us-east-2.aws.neon.tech/neondb?sslmode=require
PROD_REDIS_URL=rediss://default:tu_token@us1-xyz.upstash.io:6379

# Opcional: capas de nubes, temperatura, viento y presión del mapa (OpenWeather, plan gratuito).
OPENWEATHER_API_KEY=

# Web Push (avisos con el navegador cerrado). Un par P-256 para dev y prod; la privada nunca sale del backend.
VAPID_PUBLIC_KEY=
VAPID_PRIVATE_KEY=
# Contacto que ven los servicios push (mailto: o https://). Vacío: el primer origen de CORS_ORIGINS.
VAPID_SUBJECT=

# Orígenes de la web que pueden llamar a la API desde el navegador, separados por coma. Vacío en desarrollo
# (Vite hace proxy); en producción, el dominio de la web, p. ej. https://clima.tudominio.com
CORS_ORIGINS=

PORT=8080

```
Redis y la API key son opcionales: sin Redis el backend funciona sin caché y sin la key esas capas del mapa
se ocultan. `backend/.env` nunca se sube al repo.

**Migraciones.** Viven en `backend/migrations/` (archivos numerados, idempotentes). `cargo run -- migrate`
las aplica a `DEV_POSTGRES_URL`; para producción, con `APP_ENV=production`, hace falta `cargo run -- migrate --yes`. sqlx guarda cuáles ya corrieron, así que repetirlo no hace nada.

**Web Push.** Con la base y las llaves VAPID, el backend revisa cada 15 min el pronóstico de cada celda con
suscriptores y manda los avisos nuevos (`src/alerts.rs` + `src/push.rs`). `cargo run -- push-test` manda una
notificación de prueba a todas las suscripciones de `DEV_POSTGRES_URL` (en producción se niega).

**Caché.** Hay dos niveles: memoria del proceso (tope de 48 MB) y Redis. Lo que se lee de Redis se queda 60 s en
memoria, así que las peticiones repetidas no gastan el ancho de banda de Upstash (plan gratuito: 250 MB y
10 GB al mes). Los tiles de OpenWeather (~45 KB cada uno) solo se guardan en memoria. Medidas de referencia:
`/api/weather` ~23 KB (10 min de TTL), `/api/astro` ~6 KB.

**URL del backend en cada cliente.** Producción: `https://limited-clarine-penguinapple-6c2982b8.cloud.mistral.run`.

| Cliente | Desarrollo | Producción | Dónde se cambia |
| :--- | :--- | :--- | :--- |
| Web | relativa (`/api`, proxy de Vite) | `pnpm build` usa `VITE_API_BASE` | `web/.env.production` |
| Android | build *debug* → `localhost:8000` (`adb reverse`) | build *release* → producción | `API_PROD` en `mobile/shared/.../Api.kt` |
| Escritorio | `cargo run` → `localhost:8000` | `cargo build --release` → producción | `desktop/src/api.rs`, o `WEATHER_API_BASE` al compilar |

La imagen escucha en el puerto `8000` (`ENV PORT=8000` en el `Dockerfile`), que es al que reenvía el servidor.

**Despliegue en Koyeb.** *Dockerfile location* = `backend/Dockerfile`. Funciona con el contexto en la raíz del
repo (lo que usa Koyeb; el `.dockerignore` de la raíz deja pasar solo `backend/`) o en `backend/`.
La imagen ya define `APP_ENV=production`; en Koyeb solo faltan los secretos `PROD_REDIS_URL` y
`OPENWEATHER_API_KEY` como variables del servicio. `PORT` lo pone Koyeb. `.env` y `target/` quedan fuera de la
imagen por `.dockerignore`. Conviene que Upstash esté en `us-east-1`, cerca de Washington.

### Configuración de Gradle para Windows (`mobile/gradle.properties`)
Para evitar advertencias en entornos Windows respecto a tareas de compilación de simuladores iOS:
```properties
kotlin.native.ignoreDisabledTargets=true
```

## 5. Cómo Ejecutar Cada Parte

Cada carpeta tiene su propio toolchain: los comandos se corren **desde esa carpeta**. No hay scripts en la raíz.

| Parte | Requisitos | Carpeta | Arrancar | Pruebas |
|---|---|---|---|---|
| Backend | Rust (edición 2024) | `backend/` | `cargo run` | `cargo test` |
| Web | Node 22.18+ y pnpm | `web/` | `pnpm install` · `pnpm dev` | `node --test src/lib/weather.test.ts` · `pnpm check` |
| Móvil Android | JDK 21, Android SDK (Android Studio) | `mobile/` | ver abajo | `.\gradlew.bat :shared:testAndroidHostTest` |
| Móvil iOS | macOS con Xcode | `mobile/iosApp` | abrir en Xcode | `./gradlew :shared:iosSimulatorArm64Test` |
| Escritorio | Rust | `desktop/` | `cargo run` | `cargo test` |

### Backend (`backend/`)
1. Crea `backend/.env` con las variables de la sección 4. Basta con `APP_ENV=development` y `PORT=8080`.
2. `cargo run` → escucha en `http://localhost:8000`.
3. Comprobación rápida: `http://localhost:8000/api/weather?lat=20.67&lon=-103.35` debe devolver JSON.

Endpoints: `/api/weather`, `/api/astro`, `/api/nearby`, `/api/storms`, `/api/places?q=` (buscador de lugares, geocodificador abierto de Open-Meteo) y `/api/tiles/{capa}/{z}/{x}/{y}`.

### Web (`web/`)
1. Con el backend corriendo: `pnpm install` (solo la primera vez) y `pnpm dev`.
2. Abre `http://localhost:5173`. Vite reenvía `/api` al backend en `127.0.0.1:8000`. Si el pronóstico marca
   error, casi siempre es que el backend no está encendido.
3. Build de producción: `pnpm build`.

### Móvil (`mobile/`)
La app pide los datos al backend en `http://localhost:8000`. En el teléfono o el emulador, ese `localhost` se
redirige a tu PC con **`adb reverse tcp:8000 tcp:8000`** (hay que repetirlo cada vez que se reconecta el
dispositivo). Sin backend, la app muestra el error con «Reintentar»; el radar de lluvia y el satélite siguen
funcionando porque se piden directo a RainViewer y a NASA.

**Pantalla "Ahora":** el pingüino (mascota propia, dibujada en `shared/androidMain/.../Art.kt`) cambia con el
clima: fondo según cielo, paraguas con lluvia, lentes con sol, gorro con frío o nieve, cubrebocas con ICA > 150 y
dormido de noche. Debajo: 24 h con temperatura y viento, 5 días con barras de rango, medidores (UV, humedad,
sensación, brújula de viento, amanecer/atardecer, presión) y "Ajustes" (unidades de temperatura, viento y presión,
tema, actualizar widgets de noche, notificaciones), guardados en `filesDir/settings.txt`.

**Widgets de pantalla de inicio (Android):** 14 tipos con `RemoteViews` (sin Glance ni WorkManager):
pronóstico completo, resumen, compacto, por horas, por días, transparente (dos tamaños), fase de la luna, sol y
luna, pingüino, pingüino y horas, glaciar, glaciar y horas, y radar con botones de zoom, reproducir y actualizar
(MapLibre `MapSnapshotter` + tiles de RainViewer). Se refrescan cada 30 min y cada vez que la app descarga datos;
sin red usan la última respuesta guardada. Los de clima van sobre un cielo según el clima y la hora (degradados
`res/drawable/wbg_*.xml`, mismos colores que `Art.widgetSky`); el pingüino y el glaciar se dibujan en código
(`Art.kt`). Sol y luna sigue el modo claro/oscuro del sistema. En el selector de widgets cada uno muestra una vista
previa con datos de ejemplo: celdas de muestra en los layouts (el código las reemplaza) e imágenes
`res/drawable-nodpi/pv_*.png` generadas con el mismo `Art`. En Xiaomi/HyperOS conviene activar *Inicio
automático* para la app, o el sistema puede frenar las actualizaciones en segundo plano.

**Android en un teléfono físico (depuración inalámbrica):**
1. En el teléfono, activa *Opciones de desarrollador → Depuración inalámbrica* y vincúlalo desde Android Studio
   (*Pair Devices Using Wi-Fi*) o con `adb pair IP:PUERTO`.
2. En Xiaomi/HyperOS activa también *Instalar vía USB* y *Depuración USB (ajustes de seguridad)*.
   Sin la primera, la instalación se cancela; sin la segunda, adb no puede tocar la pantalla.
3. Comprueba que aparece con `adb devices` y ejecuta `adb reverse tcp:8000 tcp:8000`.
4. Desde `mobile/`: `.\gradlew.bat :androidApp:installDebug`, o el botón ▶ de Android Studio con el módulo
   `androidApp`.

**Emulador Android:** abre uno desde *Device Manager* de Android Studio (o `emulator -avd <nombre>`) y usa el
mismo `installDebug`. Si hay varios dispositivos conectados, elige uno con `adb -s <serial> install -r
androidApp/build/outputs/apk/debug/androidApp-debug.apk`.

**Rendimiento:** la build *debug* de Compose es mucho más lenta que la final: en el Redmi abre en ~3 s, contra
~1 s en *release*. Para juzgar la fluidez, prueba una release firmada con la clave de depuración (solo para pruebas
locales, nunca para publicar):
```powershell
.\gradlew.bat :androidApp:assembleRelease "-Pandroid.injected.signing.store.file=$env:USERPROFILE\.android\debug.keystore" `
  "-Pandroid.injected.signing.store.password=android" "-Pandroid.injected.signing.key.alias=androiddebugkey" `
  "-Pandroid.injected.signing.key.password=android"
adb install -r androidApp/build/outputs/apk/release/androidApp-release.apk
```

**iOS:** Apple solo permite compilar y simular iOS en macOS con Xcode. Desde Windows no hay simulador oficial.
Las opciones son una Mac, una Mac en la nube o un runner macOS de CI. Con macOS: abre `mobile/iosApp` en Xcode
y ejecuta el esquema `iosApp`.

### Escritorio (`desktop/`)
Con el backend corriendo en `:8000`, `cargo run` abre la ventana con datos reales de `/api/weather`, `/api/astro`
y `/api/storms` (se refrescan cada 10 min): pestañas Ahora / Por horas / Por días / Sol y luna y tema
automático/claro/oscuro. Sin backend muestra "No se pudo cargar el clima" con "Reintentar".

- **Ubicación:** en Windows usa la ubicación del sistema (Configuración → Privacidad y seguridad → Ubicación,
  con "Permitir que las aplicaciones de escritorio accedan a tu ubicación" activado). Si está apagada usa
  Guadalajara y lo indica. Al hacer clic en el nombre del lugar se abre el buscador (`/api/places`); el lugar
  elegido se recuerda en `%APPDATA%\weather-viwer\location.json` y "Usar mi ubicación" vuelve a la del sistema.
  En Linux y macOS, sin ubicación del sistema, el buscador se abre solo al arrancar.
- **Radar:** mapa base de OpenFreeMap (tiles vectoriales dibujados en el canvas), radar de RainViewer, satélite
  NASA GIBS y capas de OpenWeather vía `/api/tiles`. Arrastra para mover, rueda para zoom. RainViewer permite
  100 peticiones por minuto por IP, así que la app pide primero el cuadro en vivo y precarga los demás al
  reproducir o mover la línea de tiempo, con un máximo de 80 por minuto. Cada tile del mapa base se dibuja una
  vez por nivel de zoom y al arrastrar solo se desplaza (60 fps).
- **Segundo plano y bandeja (Windows):** al cerrar la ventana la app sigue en la bandeja del sistema (icono con
  menú: abrir, widgets, salir), refresca cada 10 min y manda notificaciones del sistema con las mismas reglas que
  la web: lluvia que empieza o termina en la próxima hora, lluvia cerca (`/api/nearby`), clima extremo y ciclones.
  Se configuran en "Avisos y widgets"; quedan en `%APPDATA%\weather-viwer\notify.json`.
- **Widgets (Windows):** clima en la barra de tareas (temperatura y sensación), clima, fases de la luna y radar
  interactivo. Son ventanas sin título que se arrastran para moverlas y se redimensionan desde la esquina; cada
  uno tiene fondo normal (tema claro, oscuro o automático), transparente (solo texto e iconos) o acrílico (blur del
  sistema), opacidad de 20 a 100 % y opción de quedar encima. Se activan desde "Avisos y widgets" o el menú de la
  bandeja y se recuerdan en `%APPDATA%\weather-viwer\widgets.json`.

`cargo test` prueba la lógica portada de `web/src/lib/weather.ts` (`desktop/src/weather.rs`), los parsers del
backend (`desktop/src/api.rs`), el decodificador de tiles vectoriales (`mvt.rs`), la proyección del mapa (`map.rs`) y
las reglas de repetición de notificaciones (`notify.rs`). Los iconos Meteocons (MIT) están en
`desktop/assets/icons`. La primera compilación tarda varios minutos porque compila Iced/wgpu.

### Orden recomendado para probar todo
```
1. backend   →  cargo run
2. web       →  pnpm dev        (http://localhost:5173)
3. móvil     →  .\gradlew.bat :androidApp:installDebug
4. escritorio →  cd desktop; cargo run
```