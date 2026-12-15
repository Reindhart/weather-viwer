# Ecosistema Meteorológico y Radar de Nubes en Tiempo Real

## 1. Contexto y Visión del Proyecto

Este proyecto consiste en una plataforma meteorológica multiplataforma diseñada bajo principios de **alto rendimiento nativo, bajo consumo de memoria y software 100% open source**. A diferencia de las aplicaciones convencionales basadas en motores web incrustados (Electron, Tauri, Capacitor o React Native), cada cliente utiliza herramientas que compilan a código nativo o renderizan directamente mediante aceleración por hardware (GPU).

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
| **Backend** | Ejecución nativa con `cargo run` (`localhost:8080`) | Contenedor Docker minimalista en **Fly.io** |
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
  * `sqlx` (`features = ["runtime-tokio", "tls-rustls", "postgres"]`): Driver asíncrono de PostgreSQL con verificación de consultas en tiempo de compilación.
  * `redis` (`features = ["tokio-comp", "tls-native-tls"]`): Cliente asíncrono para comunicación con Redis local y Upstash.
  * `tower-http` (`features = ["cors"]`): Middleware HTTP para control de CORS y trazabilidad.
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
* **Open-Meteo (Licencia AGPLv3):** API meteorológica abierta para pronósticos horarios, semanales y calidad del aire sin necesidad de claves propietarias para uso no comercial.
* **RainViewer API / Datos Satelitales NOAA (GOES-16/18):** Proveedores de mosaicos (tiles) de radar de precipitación y nubosidad en tiempo real para superposición sobre MapLibre.
* **OpenFreeMap / OpenStreetMap:** Cartografía base vectorial abierta para los estilos del mapa.

---

## 4. Convenciones de Configuración Local

### Variables de Entorno del Backend (`backend/.env`)
```env
APP_ENV=development

DEV_DATABASE_URL=
DEV_REDIS_URL=

PROD_DATABASE_URL=postgres://user:pass@ep-xyz.us-east-2.aws.neon.tech/neondb?sslmode=require
PROD_REDIS_URL=rediss://default:tu_token@us1-xyz.upstash.io:6379

PORT=8080

```

### Configuración de Gradle para Windows (`mobile/gradle.properties`)
Para evitar advertencias en entornos Windows respecto a tareas de compilación de simuladores iOS:
```properties
kotlin.native.ignoreDisabledTargets=true
```
