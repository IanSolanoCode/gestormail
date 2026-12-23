# Progreso de Gestormail

Estado del proyecto a 23 de diciembre de 2026. Todo lo descrito aquí corresponde al código que existe en el repositorio.

## Hecho

- **Base del proyecto**: Tauri 2 + Vue 3 + TypeScript + Vite. Repositorio Git con rama `main` y remoto `origin` en GitHub (`IanSolanoCode/gestormail`).
- **Interfaz de tres columnas**:
  - `SidebarCuentas`: opción Cuentas arriba del botón Redactar, carpetas (Bandeja de entrada, Favoritos, Spam, Enviados) y opciones Contactos, Grupos y Plantillas. Sin cuentas de ejemplo.
  - `ListaCorreos` + `VisorCorreo`: correos de ejemplo servidos por el comando Rust `correos_de_prueba` (remitente, asunto, leído, cuerpo). Los no leídos se muestran en negrita; al hacer clic se ven en el visor.
  - Navegación entre vistas controlada por `vistaActual` en `App.vue`; las cuentas reales se cargan en `App.vue` con `listar_cuentas` y se pasan por props a `VistaCuentas` y `VistaRedactar`.
- **Base de datos SQLite local** (`src-tauri/src/db.rs`) con `rusqlite` (`bundled`):
  - Archivo `gestormail.db` en `app_data_dir` (fuera del repo).
  - Conexión compartida como estado de Tauri (`Mutex<Connection>`), `PRAGMA foreign_keys = ON`.
  - Tablas `contactos`, `grupos`, `grupo_contactos` y `plantillas`.
- **Contactos**: vista con formulario y lista; comandos `agregar_contacto` (error claro si el email ya existe) y `listar_contactos`.
- **Grupos con relación muchos a muchos**: vista de dos paneles; comandos `crear_grupo`, `listar_grupos` (con `totalContactos` vía `LEFT JOIN` + `COUNT`), `agregar_contacto_a_grupo`, `quitar_contacto_de_grupo` y `contactos_de_grupo`.
- **Plantillas con CRUD y marcadores**:
  - Comandos `crear_plantilla`, `listar_plantillas`, `actualizar_plantilla` y `eliminar_plantilla`.
  - Vista con modos `ninguno` / `ver` / `editar`, confirmación de borrado en pantalla y sección "Probar la plantilla".
  - Utilidades puras `extraerMarcadores` y `rellenarMarcadores` en `src/utils/marcadores.ts`.
- **Pantalla de redactar** (`VistaRedactar.vue`):
  - Select "Desde" con las cuentas reales conectadas (recibidas por props desde `App.vue`). Si no hay ninguna, muestra el aviso "Conecta una cuenta en la sección Cuentas" y deshabilita Enviar.
  - Destinatarios en chips: desde un contacto, desde un grupo o email escrito a mano con validación de formato.
  - Plantilla opcional que copia asunto y cuerpo y genera inputs por marcador; asunto y cuerpo editables a mano.
  - Contador en vivo de destinatarios únicos (`computed`) y detalle desplegable con los emails.
  - **Adjuntos**: botón "Adjuntar archivos" que abre el selector del sistema con el plugin oficial de diálogos (`open()` con `multiple: true`). Por cada ruta elegida se llama al comando Rust `info_archivo` para obtener nombre y tamaño; se muestran nombre, tamaño legible (B/KB/MB), botón para quitar, número de adjuntos y tamaño total, con aviso (sin bloquear) si se superan 25 MB. Todavía no se lee ni se envía ningún archivo: solo se guardan las rutas elegidas.
  - Botón "Enviar" que **todavía no envía nada**: valida y muestra un resumen en pantalla (incluye los nombres de los adjuntos).
- **Inicio de sesión con Google (solo conexión de cuenta, sin leer ni enviar correos)**:
  - Módulo `src-tauri/src/google_auth.rs` con comando `conectar_cuenta_gmail`.
  - Flujo OAuth 2.0 para apps de escritorio: navegador del sistema (plugin opener), redirect loopback `http://127.0.0.1:<puerto aleatorio>`, PKCE `S256`, parámetro `state` verificado, `access_type=offline` y `prompt=consent`, scopes `openid email https://mail.google.com/`.
  - Servidor local temporal en `127.0.0.1` que atiende una sola petición, con tiempo máximo de 2 minutos y página de confirmación en español.
  - Canje del código por tokens (con `client_secret` leído de `google_client.json` en `app_data_dir`), correo obtenido del `id_token` o de `userinfo`.
  - El **refresh token** se guarda en el almacén de credenciales del sistema (`keyring`, servicio `gestormail`, usuario = correo). Los tokens nunca se guardan en SQLite.
  - Tabla `cuentas` (id, email UNIQUE, proveedor) y comandos `listar_cuentas` y `eliminar_cuenta` (también borra la credencial del almacén).
- **Gestión de cuentas** (`VistaCuentas.vue`):
  - Dos paneles: a la izquierda botón "Agregar cuenta de Gmail" (con estado "Conectando…" y deshabilitado mientras espera) y lista de cuentas reales con email y proveedor; si no hay, "Aún no has conectado ninguna cuenta".
  - Panel derecho con un solo ref `modo` (`ninguno` | `ver` | `confirmando`): en `ver` muestra correo, proveedor, "Eliminar cuenta" con confirmación en pantalla (explica que se borra la sesión guardada en este equipo y enlaza a `myaccount.google.com/permissions`) y la sección "Ajustes de la cuenta" con "Próximamente".
  - Al agregar o eliminar emite `cuentasCambiadas`; `App.vue` recarga `listar_cuentas` y actualiza las props de `VistaCuentas` y `VistaRedactar`.
- **Documentación**: `AGENTS.md`, `docs/PROGRESO.md` y `README.md`.

## Pendiente (orden sugerido)

1. **IMAP y SMTP para Gmail**: usar la cuenta ya conectada para acceder al buzón y enviar (los tokens ya están en el almacén del sistema).
2. **Leer correos reales** de la cuenta conectada en lugar de `correos_de_prueba`.
3. **Marcar como leído y favoritos** reflejados en el buzón real.
4. **Envío real**: enviar desde "Redactar" con la cuenta de origen, leer y adjuntar de verdad los archivos elegidos, y limpiar los campos solo tras un envío exitoso.
5. **Microsoft y Yahoo** como proveedores adicionales.
6. **Ejecutable e instalador** publicados en GitHub Releases.

## Decisiones de diseño tomadas y su motivo

- **Tauri en vez de Electron**: binario mucho más ligero al usar el WebView del sistema, backend en Rust y mayor seguridad por defecto; encaja con el objetivo de aprender Rust.
- **SQLite local con `rusqlite` (`bundled`)**: base de datos en un solo archivo sin servidor externo; `bundled` compila SQLite dentro de la app y evita depender de librerías del sistema. Solo guarda datos propios (contactos, grupos, plantillas y, en el futuro, cuentas); los correos viven en los buzones reales.
- **Marcadores `{{campo}}` como texto plano**: no son entidades con identidad ni se consultan por separado; guardarlos dentro de `asunto`/`cuerpo` mantiene el modelo simple y la sustitución se hace en el frontend.
- **Tabla intermedia `grupo_contactos`**: resuelve la relación muchos a muchos entre contactos y grupos; la clave primaria compuesta `(grupo_id, contacto_id)` evita duplicados y `ON DELETE CASCADE` limpia las relaciones huérfanas.
- **Deduplicar destinatarios por email normalizado (`trim` + `toLowerCase`)**: un mismo contacto puede llegar a la vez desde un chip directo y desde un grupo; normalizar evita duplicados por mayúsculas o espacios y conservar el orden mantiene la lista predecible.
- **Resolución de grupos en el frontend al añadir el chip** (`contactos_de_grupo` guardado en un `Map`): permite calcular el contador de destinatarios únicos en vivo con un `computed`; el coste es que esa caché puede quedar desactualizada mientras la pantalla está abierta.
- **Un solo ref de estado para vistas y modos**: evita combinaciones imposibles entre booleanos (p. ej. editar y ver a la vez).
- **Errores como `Result<T, String>`**: los comandos devuelven mensajes claros en español y el frontend los captura con `try/catch` y los muestra en pantalla.
- **Cuentas cargadas en `App.vue` y pasadas por props**: `App.vue` es la única fuente de verdad de las cuentas conectadas; así `VistaCuentas` y `VistaRedactar` ven siempre la misma lista y, cuando una vista agrega o elimina, avisa con `cuentasCambiadas` y el padre recarga desde SQLite. Evita listas duplicadas y desincronizadas entre vistas.
- **OAuth de Google con loopback en 127.0.0.1, puerto aleatorio, PKCE S256 y `state`**: es el flujo recomendado por Google para apps de escritorio; evita registrar un esquema propio y protege el código de autorización frente a interceptación local (PKCE) y CSRF (state).
- **Refresh token en el almacén del sistema y no en SQLite**: es una credencial de larga duración; Windows Credential Manager (vía `keyring`) la protege con el usuario del sistema, mientras SQLite es un archivo legible por cualquiera que acceda a él. SQLite solo guarda email y proveedor.

## Problemas conocidos

- En "Redactar", si se edita el asunto o el cuerpo a mano y después se escribe en un input de marcador, los campos se recalculan desde el texto original de la plantilla y esa edición manual se reemplaza.
- La caché `contactosPorGrupo` de "Redactar" no se invalida si los miembros de un grupo cambian mientras la vista sigue montada; el contador y el resumen podrían quedar desactualizados hasta recargar.
- No hay pruebas automatizadas (ni unitarias ni de integración) todavía.
- Ya se pueden conectar y eliminar cuentas de Gmail (OAuth2) desde la interfaz, pero todavía no se leen ni se envían correos reales; los correos de la bandeja siguen siendo de ejemplo.
- Para conectar Gmail hace falta colocar `google_client.json` (cliente OAuth de escritorio) en `app_data_dir`; si falta, el comando devuelve un error claro. Si el usuario ya autorizó la app y Google no devuelve `refresh_token`, hay que revocar el acceso en la cuenta de Google y reintentar.
- La sección "Ajustes de la cuenta" es solo un espacio reservado ("Próximamente").
- En Windows, Git avisa de conversión LF → CRLF en algunos archivos; es solo un aviso.

## Registro de sesiones

- **2026-12-20 — Base Tauri + Vue y comunicación Rust → Vue**: proyecto base, comando `correos_de_prueba`, bandeja simple en `App.vue`, primer commit y subida a GitHub.
- **2026-12-20 — Componentes y tres columnas**: `types.ts`, `SidebarCuentas`, `ListaCorreos`, `VisorCorreo`, campo `cuerpo` en Rust, props/emits y commit.
- **2026-12-20 — SQLite y contactos**: `rusqlite`, `db.rs`, estado `Mutex<Connection>`, comandos de contactos, vista `VistaContactos` con `invoke` y `try/catch`, commit.
- **2026-12-20 — Grupos muchos a muchos**: tablas `grupos`/`grupo_contactos`, `PRAGMA foreign_keys = ON`, comandos de grupos, `VistaGrupos`, commit.
- **2026-12-20 — Plantillas y marcadores**: tabla y comandos de plantillas, `utils/marcadores.ts`, `VistaPlantillas` con modos y `v-pre`, commit.
- **2026-12-20 — Redactar y contador en vivo**: `VistaRedactar` con chips, plantillas, `Map` de miembros y `computed` de destinatarios únicos (commit `f71b411`, todavía sin envío real).
- **2026-12-22 — Documentación**: creación de `AGENTS.md`, `docs/PROGRESO.md` y `README.md` a partir del código real.
- **2026-12-22 — Adjuntos (selección)**: plugin `tauri-plugin-dialog` (`dialog:default`), comando `info_archivo`, interface `Adjunto` y sección "Adjuntos" en "Redactar" con selector múltiple, tamaños legibles, total y aviso de 25 MB; sin leer ni enviar archivos todavía.
- **2026-12-22 — Inicio de sesión con Google**: módulo `google_auth.rs` con OAuth2 de escritorio (PKCE S256, state, loopback 127.0.0.1 con puerto aleatorio y timeout de 2 min), refresh token en `keyring`, tabla `cuentas`, comandos `conectar_cuenta_gmail`, `listar_cuentas` y `eliminar_cuenta`, y botón de prueba en la barra lateral. Sin leer ni enviar correos todavía.
- **2026-12-23 — Gestión de cuentas**: `VistaCuentas.vue` con modos `ninguno`/`ver`/`confirmando`, alta y baja de cuentas con confirmación en pantalla, `App.vue` carga las cuentas reales y las reparte por props, barra lateral limpia con opción "Cuentas" y `VistaRedactar` con aviso y Enviar deshabilitado si no hay cuentas.
