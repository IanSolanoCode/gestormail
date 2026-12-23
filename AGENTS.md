# AGENTS.md — Contexto para futuras sesiones

Este archivo resume lo que hay que saber antes de tocar **Gestormail**. Está basado en el código real del repositorio; si algo cambia, actualiza también este archivo y `docs/PROGRESO.md`.

## Qué es Gestormail

Gestormail es un **cliente de correo de escritorio** (Tauri 2 + Vue 3 + TypeScript) pensado para **unificar varias cuentas** (Gmail, Microsoft, Yahoo), con **plantillas de correo con marcadores `{{campo}}`** y **contactos organizados en grupos**.

Punto clave del diseño:

- Gestormail **no guarda los correos en su propia base de datos**. La idea es que lea y modifique los buzones reales de cada proveedor (protocolos/servicios del proveedor, p. ej. IMAP/SMTP), que serán la fuente de verdad.
- La base **SQLite local solo guarda datos propios** de la app: contactos, grupos (y sus miembros), plantillas y, en el futuro, las cuentas configuradas.
- Estado actual: todo lo de correo es de prueba (`correos_de_prueba`, cuentas de ejemplo en `App.vue`). **Todavía no se conecta a ninguna cuenta real ni se envía nada.**

## Stack y estructura

- **Frontend**: Vue 3 (`<script setup lang="ts">`), TypeScript, Vite. API de Tauri en `@tauri-apps/api/core` (`invoke`).
- **Backend**: Rust en `src-tauri/`, Tauri 2, `serde` (derive), `rusqlite` con feature `bundled` (SQLite compilado dentro de la app).
- **Ventana**: configuración en `src-tauri/tauri.conf.json`, identificador `com.ian.gestormail`.

Carpetas y archivos importantes:

```
src/
  main.ts                 Arranque de Vue (createApp(App).mount("#app")).
  App.vue                 Estado raíz: cuentas de ejemplo, correos de prueba, correo seleccionado y vistaActual.
                          Reparte props/emits y elige la vista con v-if / v-else-if / v-else.
  types.ts                Interfaces compartidas: Correo, Cuenta, Contacto, Grupo, Plantilla; tipo Vista.
  utils/marcadores.ts     Funciones puras extraerMarcadores y rellenarMarcadores.
  components/
    SidebarCuentas.vue    Cuentas, botón Redactar, carpetas y opciones Contactos/Grupos/Plantillas.
                          Props: cuentas, vistaActual. Emit: cambiarVista.
    ListaCorreos.vue      Lista de correos (v-for, negrita si no leído, resaltado del seleccionado).
                          Props: correos, correoSeleccionadoId. Emit: seleccionar.
    VisorCorreo.vue       Muestra remitente, asunto y cuerpo del correo seleccionado. Prop: correo.
    VistaContactos.vue    Formulario y lista de contactos (agregar_contacto, listar_contactos).
    VistaGrupos.vue       Dos paneles: grupos (crear/listar) y contactos del grupo (agregar/quitar).
    VistaPlantillas.vue   Dos paneles con modos "ninguno" | "ver" | "editar"; CRUD de plantillas
                          y sección "Probar la plantilla" con marcadores y vista previa.
    VistaRedactar.vue     Redacción: Desde, chips de destinatarios (contacto, grupo o email a mano),
                          plantilla con marcadores, contador de destinatarios únicos, adjuntos
                          (selector del sistema; solo se guardan las rutas y metadatos) y resumen simulado.
  assets/, env.d.ts, etc. Restos del template de Vite/Tauri.

src-tauri/
  Cargo.toml              Dependencias: tauri 2, tauri-plugin-opener, tauri-plugin-dialog, serde, serde_json,
                          rusqlite (bundled).
  tauri.conf.json         Configuración de la app (productName gestormail, identifier com.ian.gestormail).
  capabilities/default.json  Permisos de Tauri: core:default, opener:default y dialog:default.
  src/main.rs             Entrada del binario; llama a gestormail_lib::run().
  src/lib.rs              run(): plugins dialog y opener, setup que inicializa la BD, generate_handler con todos
                          los comandos, structs Correo/InfoArchivo + comandos de prueba correos_de_prueba, greet
                          e info_archivo (metadatos de un archivo para adjuntos).
  src/db.rs               Todo lo de SQLite: EstadoDb(Mutex<Connection>), inicializar(), structs Contacto, Grupo
                          (camelCase) y Plantilla, y los comandos de contactos, grupos y plantillas.
  icons/, build.rs        Iconos y script de build de Tauri.

docs/PROGRESO.md          Estado del proyecto: hecho, pendiente, decisiones, problemas y registro de sesiones.
```

Comandos de Rust registrados hoy en `generate_handler!`: `greet`, `correos_de_prueba`, `agregar_contacto`, `listar_contactos`, `crear_grupo`, `listar_grupos`, `agregar_contacto_a_grupo`, `quitar_contacto_de_grupo`, `contactos_de_grupo`, `crear_plantilla`, `listar_plantillas`, `actualizar_plantilla`, `eliminar_plantilla`, `info_archivo`.

Plugins de Tauri registrados en `lib.rs`: `tauri-plugin-opener` (`opener:default`) y `tauri-plugin-dialog` (`dialog:default`). El diálogo se usa desde el frontend con `open()` de `@tauri-apps/plugin-dialog`; `info_archivo` solo lee metadatos (`std::fs::metadata`), nunca el contenido del adjunto.

Detalles de la base de datos:

- Ruta: `app_data_dir()/gestormail.db`. En Windows: `C:\Users\<usuario>\AppData\Roaming\com.ian.gestormail\gestormail.db`. Está **fuera del repositorio**.
- Al abrir se ejecuta `PRAGMA foreign_keys = ON;`.
- Tablas: `contactos` (id, nombre, email UNIQUE), `grupos` (id, nombre UNIQUE), `grupo_contactos` (grupo_id, contacto_id, PK compuesta, FKs con `ON DELETE CASCADE`) y `plantillas` (id, nombre UNIQUE, asunto, cuerpo).
- La conexión se comparte como estado de Tauri: `app.manage(EstadoDb(Mutex::new(conexion)))` y los comandos la reciben con `State<'_, EstadoDb>`.

## Comandos útiles

Desde la raíz del proyecto:

- `npm run tauri dev` — lanza la app en desarrollo (Vite + Tauri).
- `npm run build` — `vue-tsc --noEmit && vite build` (comprueba tipos y compila el frontend).
- `cargo check` — comprobación de Rust; ejecutarlo dentro de `src-tauri/` o con `--manifest-path src-tauri/Cargo.toml`.

## Convenciones del proyecto

- Componentes Vue con `<script setup lang="ts">` y TypeScript; tipos compartidos en `src/types.ts`.
- Datos hacia abajo por **props** y eventos hacia arriba por **emits** (`defineProps`, `defineEmits`). Las vistas de contactos, grupos, plantillas y redactar hablan directamente con Rust; `App.vue` coordina la vista activa y los correos.
- Para pantallas con estados excluyentes, usar **un solo ref de estado** (p. ej. `vistaActual: Vista` o `modo: "ninguno" | "ver" | "editar"`) en vez de varios booleanos.
- Los comandos que pueden fallar devuelven `Result<T, String>` con mensajes claros en español; el frontend los llama con `invoke` dentro de `try/catch` y muestra `String(e)` en pantalla.
- Structs de Rust que se envían a Vue llevan `#[derive(Serialize)]`. Si tienen campos compuestos, usar `#[serde(rename_all = "camelCase")]` (como `Grupo.total_contactos` → `totalContactos`); las interfaces de `types.ts` deben coincidir.
- Todo comando nuevo debe importarse y registrarse en `tauri::generate_handler![...]` en `src-tauri/src/lib.rs`.
- Texto literal con llaves dobles en templates (por ejemplo `{{ campo }}` como ejemplo visible) siempre con `v-pre` en ese elemento; si es un atributo, mover el texto al `<script>` y enlazarlo con `:prop`. No dejar `{{ }}` literales sin protección dentro de texto de template.
- `templates` de plantillas: los marcadores `{{campo}}` se guardan como texto plano y se procesan solo en el frontend con `src/utils/marcadores.ts`.
- La interfaz está en español y los comentarios del código son breves y en español.

## Reglas para el asistente

- El usuario está **aprendiendo Tauri y Rust**: explica en español qué hace cada cambio y por qué, sin dar por sabidos conceptos de Tauri, Rust o Vue.
- Escribe **comentarios breves en español** en el código nuevo.
- Trabaja en **pasos pequeños** y verificables; no adelantes funcionalidades que no se pidieron.
- **No hagas commit ni push sin que el usuario lo pida.** Si lo pide, explica antes qué hace cada comando de Git y muestra `git status`.
- **Nunca subas `gestormail.db` ni credenciales** (tokens, contraseñas, secretos OAuth) al repositorio. La BD vive en `app_data_dir`; las credenciales futuras deberán ir al almacén seguro del sistema.
- Antes de dar una tarea por terminada, verifica con `npm run build` si tocaste el frontend y con `cargo check` si tocaste Rust (o ambos si tocaste los dos). No inventes archivos, comandos ni funciones que no existan en el código.

## Al terminar cada tarea

Actualiza **`docs/PROGRESO.md`**: mueve lo completado a "Hecho", ajusta "Pendiente", añade decisiones o problemas nuevos si aparecieron y agrega una entrada breve con la fecha en el registro de sesiones. Si cambia algo relevante de la estructura o las convenciones, actualiza también este `AGENTS.md`.
