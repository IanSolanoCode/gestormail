# Progreso de Gestormail

Estado del proyecto a 26 de diciembre de 2026. Todo lo descrito aquí corresponde al código que existe en el repositorio.

## Hecho

- **Base del proyecto**: Tauri 2 + Vue 3 + TypeScript + Vite. Repositorio Git con rama `main` y remoto `origin` en GitHub (`IanSolanoCode/gestormail`).
- **Interfaz de dos columnas: barra lateral fija + área principal**:
  - `SidebarCuentas`: opción Cuentas arriba del botón Redactar, **carpetas reales de Gmail** en orden fijo en español (Bandeja de entrada, Destacados, Enviados, Borradores, Spam, Papelera, Importantes, Todos los mensajes) y debajo las etiquetas propias; contadores de no leídos a la derecha en Bandeja de entrada, Spam, Borradores, Importantes y etiquetas; carpeta activa resaltada; error discreto con Bandeja de entrada visible si falla la carga. Después Contactos, Grupos, Plantillas y Ajustes.
  - **Bandeja estilo Gmail (una sola vista a la vez)**: `modoCorreos` (`"lista" | "leyendo"`) en `App.vue`.
    - **Marcar leído/favorito**: `marcar_leido` y `marcar_favorito` usan `SELECT` + `UID STORE +/-FLAGS.SILENT` solo sobre `\Seen` o `\Flagged` (lista blanca `BanderaPermitida`); si Gmail rechaza devuelven "Gmail no permitió el cambio.".
    - `App.vue` aplica interfaz optimista en la lista cargada y en el contador de no leídos (+1/-1), revirtiendo el campo correcto por cuenta + carpeta + uid si falla y mostrando un aviso discreto. Tras cambiar favorito refresca contadores con `estado_carpetas` en segundo plano.
    - El visor tiene estrella para alternar favorito y botón "Marcar como no leído" (vuelve a la lista); si `marcar_leido_al_abrir` está activo y el contenido cargó bien, marca como leído una sola vez y avisa al padre con `correoLeido`. La lista tiene estrella clicable por fila sin abrir el correo.
    - Nuevo ajuste `marcar_leido_al_abrir` (`true`/`false`, por defecto `true`) con segundo interruptor en Ajustes.
    - En `"lista"`, `ListaCorreos` ocupa todo el ancho: cada fila muestra remitente a la izquierda, asunto en el centro con ellipsis y fecha corta a la derecha (hoy: hora; este año: día y mes; antes: fecha completa); negrita en no leídos y estrella en favoritos; botón Actualizar arriba.
    - Al hacer clic en un correo se pasa a `"leyendo"`: `VisorCorreo` ocupa todo el ancho con una barra superior (flecha `←` con `aria-label="Volver a la bandeja"` y asunto) y debajo la cabecera y el cuerpo seguros (ver más abajo).
    - La flecha, el evento `volver` o la tecla Esc (en la ventana o dentro del iframe) vuelven a `"lista"`. `ListaCorreos` se mantiene montada con `v-show` y App guarda/restaura su `scrollTop` (`guardarScroll`/`restaurarScroll`) para no recargar ni perder la posición.
    - Si cambia la cuenta activa o la vista (p. ej. a Contactos y volver), `modoCorreos` vuelve a `"lista"` y no queda ningún correo seleccionado.
  - **Carpetas reales y paginación**: `App.vue` carga `listar_carpetas` y `estado_carpetas` al tener cuenta activa, guarda `carpetaActiva` (por defecto `INBOX`) y la pasa a `ListaCorreos` y `VisorCorreo`; al cambiar cuenta, carpeta o vista vuelve a `"lista"` sin selección y recarga. `ListaCorreos` muestra el nombre de la carpeta y el rango "1–50 de N", botón "Cargar más" (50 más sin duplicar UIDs, "Cargando…" deshabilitado, oculto si `hayMas` es false), mensaje "Esta carpeta está vacía", y "Actualizar" recarga desde el inicio y refresca contadores. Se ignoran respuestas atrasadas comparando secuencia, cuenta y carpeta. Los correos cargados y el scroll se conservan al volver de un correo abierto.
  - Navegación entre vistas controlada por `vistaActual` en `App.vue`; las cuentas reales se cargan en `App.vue` con `listar_cuentas` y se pasan por props a `VistaCuentas` y `VistaRedactar`. Las vistas Contactos, Grupos, Plantillas, Cuentas y Redactar conservan su diseño.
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
  - Sección temporal "Carpetas de Gmail" en el modo `ver` con botón "Cargar carpetas" que llama a `listar_carpetas` y muestra nombre y tipo.
- **IMAP de Gmail (solo listar carpetas)**:
  - Módulo `src-tauri/src/correo_imap.rs` con comando `listar_carpetas(cuenta_id)` y struct `Carpeta` (`nombre`, `rutaImap`, `tipo`, con `camelCase`).
  - Conexión TLS a `imap.gmail.com:993` con `async-imap` (runtime tokio), `tokio-rustls` (proveedor `ring`) y certificados raíz del sistema (`rustls-native-certs`); autenticación `AUTHENTICATE XOAUTH2` con correo y access token.
  - El tipo de carpeta se deduce de los atributos IMAP (`\Inbox`/INBOX, `\Sent`, `\Drafts`, `\Trash`, `\Junk`, `\Flagged`, `\All`, `\Important`); el resto es `"etiqueta"`; se ignoran las `\Noselect`. Se hace `LOGOUT` al terminar.
  - `google_auth.rs`: `obtener_access_token` (función interna, no comando) con caché en memoria `EstadoTokens` (`Mutex<HashMap<correo, token + caducidad>>`), margen de renovación de 5 minutos y renovación con el refresh token de `keyring`; ante `invalid_grant` devuelve "La sesión de Google caducó. Elimina la cuenta y vuelve a conectarla.".
  - **Corrección del almacén de credenciales**: `keyring = { version = "3", features = ["windows-native"] }` para usar el Administrador de credenciales de Windows de forma persistente (la versión 3 sin features usa un almacén mock en memoria). `guardar_refresh_token` verifica leyendo de vuelta y devuelve "No se pudo guardar la sesión de forma segura en este equipo." si falla o no coincide.
  - Todavía no se descargan correos (cuerpos).
- **Bandeja de entrada real (solo cabeceras)**:
  - `correo_imap.rs`: comando `listar_correos(cuenta_id, ruta_imap, desplazamiento, limite)` -> `PaginaCorreos { correos, total, hayMas }` y struct `CorreoResumen` (`uid`, `remitente`, `remitenteEmail`, `asunto`, `fecha` ISO 8601, `leido`, `favorito`, con `camelCase`).
  - `EXAMINE` da el total (`EXISTS`); calcula el rango de números de secuencia de los últimos `limite` desde `desplazamiento` y pide solo ese rango con `FETCH` (no `UID FETCH`, porque el rango son números de secuencia) incluyendo `UID FLAGS INTERNALDATE BODY.PEEK[HEADER.FIELDS (FROM SUBJECT DATE)]`; decodifica con `mail-parser`, ordena por UID descendente y hace `LOGOUT` siempre. Sin `UID SEARCH ALL`. Carpeta vacía o desplazamiento >= total -> lista vacía sin error.
  - `correo_imap.rs`: comando `estado_carpetas(cuenta_id, rutas)` -> `Vec<EstadoCarpeta>` (`rutaImap`, `total`, `noLeidos`). Abre UNA conexión, hace `STATUS (MESSAGES UNSEEN)` de cada ruta (no abre la carpeta ni cambia banderas), omite las rutas que fallan sin abortar las demás y hace `LOGOUT` siempre.
  - `listar_carpetas` añade `nombreVisible` decodificado de UTF-7 modificado de IMAP (función `decodificar_utf7_modificado`, RFC 3501) solo para mostrar; `rutaImap` conserva siempre el nombre original.
  - `App.vue`: `cuentaActiva` (por ahora la primera cuenta), `carpetas`, `carpetaActiva`, `cargarCorreos` paginado, "Cargar más" y "Actualizar" refrescando contadores; sin cuentas muestra "Conecta una cuenta en Cuentas". `VisorCorreo` usa la `rutaImap` recibida, no una fija.
  - Se eliminó el comando `correos_de_prueba` y sus datos de ejemplo.
- **Lectura del contenido de un correo (visor seguro)**:
  - Backend `correo_imap.rs`: comando `obtener_correo(cuenta_id, ruta_imap, uid)` y structs `CorreoCompleto` (uid, remitente, remitenteEmail, para, cc, asunto, fecha, textoPlano, html, adjuntos) y `AdjuntoInfo` (nombre, tipo, tamano), con `camelCase`.
  - Flujo solo lectura: `EXAMINE`, consulta `RFC822.SIZE` (si supera 25 MB devuelve "Este correo es demasiado grande para mostrarlo todavía."), descarga con `UID FETCH (INTERNALDATE BODY.PEEK[])` y analiza con `mail-parser`. Solo devuelve cuerpo y HTML reales; si no hay ninguno, `textoPlano` es "(Este correo no tiene contenido de texto.)". Los adjuntos son solo metadatos (sin contenido). `LOGOUT` siempre.
  - Frontend `VisorCorreo.vue`: pide el contenido con `obtener_correo` (`INBOX`, cuenta activa), muestra "Cargando…" y errores, e ignora respuestas atrasadas comparando el `uid`. Cabecera con remitente (nombre y email), Para, Cc, fecha larga y asunto.
  - Seguridad del cuerpo: si hay HTML se limpia con **DOMPurify** (sin scripts, formularios, iframes ni objetos; solo http, https, mailto y data:image) y se pinta en un `<iframe sandbox="allow-same-origin" srcdoc>` con CSP `default-src 'none'; img-src data:; style-src 'unsafe-inline'`. Si no hay HTML, el texto plano va en un `<pre>`. Nunca se usa `v-html`.
  - **Ajuste de imágenes remotas** (`cargar_imagenes_remotas`, por defecto `true` si no existe): si está activo, la CSP permite `img-src data: https:` desde el inicio (nunca `http:`) y no hay aviso ni botón. Si está desactivado, las imágenes remotas quedan bloqueadas (`img-src data:`) y, si el HTML las contiene, se muestra "Se bloquearon las imágenes remotas para proteger tu privacidad" y el botón "Mostrar imágenes de este correo" que permite `https:` solo para ese correo.
  - **Vista Ajustes** (`VistaAjustes.vue`): panel "Privacidad" con interruptor "Cargar imágenes remotas en los correos" y texto de ayuda sobre píxeles de rastreo; guarda con `guardar_ajuste` y avisa a `App.vue` con `@actualizar`. Errores en pantalla con `try/catch`.
  - **Backend de ajustes** (`db.rs`): tabla `ajustes` (clave TEXT PRIMARY KEY, valor TEXT NOT NULL) y comandos `obtener_ajuste(clave)` (devuelve `Option<String>`) y `guardar_ajuste(clave, valor)`. Solo se acepta la clave `cargar_imagenes_remotas` con valor `"true"` o `"false"`; cualquier otra cosa devuelve un error claro.
  - Enlaces: el padre escucha los clics del iframe (`allow-same-origin`), evita la navegación y abre la URL con `openUrl` del plugin opener solo si es `http`, `https` o `mailto`.
  - Adjuntos: lista de nombre y tamaño legible con "Descarga disponible próximamente".
  - `capabilities/default.json`: se sustituyó `opener:default` por `opener:allow-open-url` con scope explícito solo para `http://*`, `https://*` y `mailto:*` (permiso mínimo; ya no se incluye `reveal-item-in-dir`).
- **Documentación**: `AGENTS.md`, `docs/PROGRESO.md` y `README.md`.

## Pendiente (orden sugerido)

1. **Descargar adjuntos** desde el visor (por ahora solo se muestran nombre y tamaño).
2. **Imágenes incrustadas `cid:`** en el visor (por ahora no se resuelven).
3. **SMTP para Gmail** y **envío real**: enviar desde "Redactar" con la cuenta de origen, leer y adjuntar de verdad los archivos elegidos, y limpiar los campos solo tras un envío exitoso.
4. **Microsoft y Yahoo** como proveedores adicionales.
5. **Ejecutable e instalador** publicados en GitHub Releases.

## Decisiones de diseño tomadas y su motivo

- **Tauri en vez de Electron**: binario mucho más ligero al usar el WebView del sistema, backend en Rust y mayor seguridad por defecto; encaja con el objetivo de aprender Rust.
- **SQLite local con `rusqlite` (`bundled`)**: base de datos en un solo archivo sin servidor externo; `bundled` compila SQLite dentro de la app y evita depender de librerías del sistema. Solo guarda datos propios (contactos, grupos, plantillas y, en el futuro, cuentas); los correos viven en los buzones reales.
- **Marcadores `{{campo}}` como texto plano**: no son entidades con identidad ni se consultan por separado; guardarlos dentro de `asunto`/`cuerpo` mantiene el modelo simple y la sustitución se hace en el frontend.
- **Tabla intermedia `grupo_contactos`**: resuelve la relación muchos a muchos entre contactos y grupos; la clave primaria compuesta `(grupo_id, contacto_id)` evita duplicados y `ON DELETE CASCADE` limpia las relaciones huérfanas.
- **Deduplicar destinatarios por email normalizado (`trim` + `toLowerCase`)**: un mismo contacto puede llegar a la vez desde un chip directo y desde un grupo; normalizar evita duplicados por mayúsculas o espacios y conservar el orden mantiene la lista predecible.
- **Resolución de grupos en el frontend al añadir el chip** (`contactos_de_grupo` guardado en un `Map`): permite calcular el contador de destinatarios únicos en vivo con un `computed`; el coste es que esa caché puede quedar desactualizada mientras la pantalla está abierta.
- **Un solo ref de estado para vistas y modos**: evita combinaciones imposibles entre booleanos (p. ej. editar y ver a la vez, o lista y visor de correos a la vez con `modoCorreos`).
- **Lista de correos con `v-show` y scroll guardado/restaurado**: evita recargar la bandeja o perder estado al leer; como `display:none` puede resetear `scrollTop`, App guarda la posición antes de ocultar y la restaura en `nextTick` al volver.
- **Errores como `Result<T, String>`**: los comandos devuelven mensajes claros en español y el frontend los captura con `try/catch` y los muestra en pantalla.
- **Cuentas cargadas en `App.vue` y pasadas por props**: `App.vue` es la única fuente de verdad de las cuentas conectadas; así `VistaCuentas` y `VistaRedactar` ven siempre la misma lista y, cuando una vista agrega o elimina, avisa con `cuentasCambiadas` y el padre recarga desde SQLite. Evita listas duplicadas y desincronizadas entre vistas.
- **OAuth de Google con loopback en 127.0.0.1, puerto aleatorio, PKCE S256 y `state`**: es el flujo recomendado por Google para apps de escritorio; evita registrar un esquema propio y protege el código de autorización frente a interceptación local (PKCE) y CSRF (state).
- **Refresh token en el almacén del sistema y no en SQLite**: es una credencial de larga duración; Windows Credential Manager (vía `keyring` con la feature `windows-native`) la protege con el usuario del sistema, mientras SQLite es un archivo legible por cualquiera que acceda a él. SQLite solo guarda email y proveedor.
- **Verificación de guardado leyendo de vuelta**: tras `set_password` se llama a `get_password` y se compara en memoria; así un fallo silencioso del almacén (como el mock en memoria) se detecta en el momento y no al reiniciar la app.
- **Access token solo en memoria de Rust (`EstadoTokens`)**: es de corta duración (~1 hora); guardarlo en disco no aporta nada y amplía la superficie de fuga. La caché con `Mutex` y hora de caducidad evita pedir tokens nuevos en cada operación y se renueva con el refresh token cuando falta poco. Ningún comando de Tauri lo devuelve al frontend.
- **Detección de carpetas por atributos IMAP y no por nombre**: los nombres cambian según el idioma o el proveedor (por ejemplo "[Gmail]/Enviados" frente a "[Gmail]/Sent Mail"); los atributos especiales (`\Sent`, `\Drafts`, `\Trash`, `\Junk`, `\Flagged`, `\All`, `\Important`, `\Inbox`) son la información que da el servidor. Solo INBOX se reconoce por su nombre especial de RFC.
- **Librerías IMAP**: `async-imap` encaja con el runtime tokio que ya usa Tauri; `tokio-rustls` con `ring` y `rustls-native-certs` dan TLS sin OpenSSL validando contra el almacén de certificados del sistema.
- **`EXAMINE` + `BODY.PEEK` + `STATUS` para leer sin modificar el buzón**: `EXAMINE` abre la carpeta en solo lectura, `STATUS` consulta contadores sin abrirla ni tocar banderas y `BODY.PEEK` no activa `\Seen`; así leer no marca nada. Solo `marcar_leido` y `marcar_favorito` usan `SELECT` porque necesitan modificar banderas.
- **Lista blanca estricta (`BanderaPermitida`)**: solo se pueden modificar `\Seen` y `\Flagged`; los comandos reciben un `bool`, nunca un nombre de bandera desde el frontend. Evita que un comando pueda borrar (`\Deleted`), etiquetar o exponer `EXPUNGE`/mover/copiar.
- **`+FLAGS.SILENT` / `-FLAGS.SILENT`**: añade o quita la bandera sin devolver la lista completa de banderas por cada mensaje; aun así se consume el flujo hasta el OK/NO del servidor. Si Gmail rechaza (carpeta de solo lectura u otro motivo) se devuelve "Gmail no permitió el cambio.".
- **Interfaz optimista con reversión identificada**: al marcar leído/no leído o favorito se actualiza al instante la lista y el contador de no leídos; si el servidor rechaza, se revierte solo el campo intentado (comprobando cuenta + carpeta + uid) y se muestra un aviso discreto. Tras favorito se refrescan contadores con `estado_carpetas` en segundo plano (Destacados incluido).
- **Marcar leído solo tras cargar bien el contenido**: el visor marca como leído únicamente cuando `obtener_correo` terminó correctamente, el ajuste está activo, el correo no estaba leído y sigue siendo el seleccionado (mismo uid, cuenta y carpeta); si la carga falla no se marca nada.
- **Identificar correos por UID (único solo dentro de cada carpeta)**: el UID es estable dentro de su carpeta (los números de secuencia cambian cuando se borran mensajes), pero dos carpetas pueden tener el mismo UID para correos distintos. Por eso App pasa la `rutaImap` activa al visor y se invalida la selección al cambiar de carpeta; evita abrir otro correo o mostrar contenido equivocado.
- **Paginación por rango de secuencia en vez de `UID SEARCH ALL`**: con el `EXISTS` de `EXAMINE` se calcula el rango de números de secuencia de la página (p. ej. 71:120) y se pide solo ese rango con `FETCH` incluyendo el ítem `UID`; evita traer todos los UIDs de la carpeta y reduce datos transferidos.
- **Decodificar UTF-7 modificado solo para mostrar (`decodificar_utf7_modificado`)**: Gmail codifica tildes/espacios en nombres de etiquetas con UTF-7 modificado de IMAP; se decodifica a texto visible para la barra lateral, pero se guarda el nombre original como `rutaImap` para todos los comandos.
- **Solo cabeceras necesarias**: pedir `FROM SUBJECT DATE` reduce mucho los bytes transferidos frente a descargar el mensaje completo o todos los encabezados.
- **`mail-parser`**: librería mantenida (Stalwart Labs) que decodifica palabras codificadas MIME (`=?UTF-8?...?=`), direcciones, fechas y charsets con la feature `full_encoding`; evita implementar a mano la decodificación de cabeceras.
- **Nunca `v-html` con HTML de correos**: el HTML de un correo es contenido no confiable; se muestra en capas: DOMPurify elimina scripts/formularios/iframes/objetos y URLs peligrosas, el `<iframe sandbox="allow-same-origin">` sin `allow-scripts` aísla el documento, y la CSP dentro del `srcdoc` bloquea toda carga remota por defecto (`default-src 'none'`). El texto plano se pinta como texto.
- **Imágenes remotas cargadas por defecto y ajuste de privacidad**: `cargar_imagenes_remotas` vale `true` si no existe en SQLite, por lo que la CSP admite `img-src data: https:` (nunca `http:`) desde el inicio. Riesgo asumido: con el ajuste activo se cargan píxeles de rastreo que confirman apertura, hora y conexión; el usuario puede desactivarlo en Ajustes > Privacidad y entonces se bloquean por defecto y se permiten correo por correo con un botón.
- **Claves de ajustes validadas en Rust con lista fija**: el frontend solo puede leer/escribir claves y valores permitidos (`cargar_imagenes_remotas` = `true`/`false`); así no se pueden inyectar claves arbitrarias ni valores inválidos aunque el frontend se modifique.
- **Ignorar respuestas atrasadas comparando el `uid`**: si el usuario cambia de correo mientras se descarga el anterior, la respuesta vieja se descarta para no mostrar contenido equivocado.
- **Permiso mínimo de opener**: `opener:allow-open-url` con scope `http://*`, `https://*`, `mailto:*`; el frontend además valida el protocolo antes de llamar a `openUrl`.
- **Límite de 25 MB para descargar un correo**: evita descargar mensajes enormes en memoria; se comprueba `RFC822.SIZE` antes de pedir el cuerpo.

## Problemas conocidos

- En "Redactar", si se edita el asunto o el cuerpo a mano y después se escribe en un input de marcador, los campos se recalculan desde el texto original de la plantilla y esa edición manual se reemplaza.
- La caché `contactosPorGrupo` de "Redactar" no se invalida si los miembros de un grupo cambian mientras la vista sigue montada; el contador y el resumen podrían quedar desactualizados hasta recargar.
- No hay pruebas automatizadas (ni unitarias ni de integración) todavía.
- El visor ya muestra el contenido del correo, pero las imágenes incrustadas con `cid:` no se muestran todavía (se bloquean por la CSP) y los adjuntos solo listan nombre y tamaño (sin descarga).
- Riesgo de privacidad: por defecto las imágenes remotas están permitidas (`cargar_imagenes_remotas = true`); si no se desactiva en Ajustes, los remitentes pueden detectar la apertura mediante píxeles de rastreo.
- Los correos de más de 25 MB no se pueden abrir todavía.
- La bandeja usa siempre la primera cuenta conectada (`cuentaActiva`); aún no hay selector de cuenta (sí de carpeta real).
- Para conectar Gmail hace falta colocar `google_client.json` (cliente OAuth de escritorio) en `app_data_dir`; si falta, el comando devuelve un error claro. Si el usuario ya autorizó la app y Google no devuelve `refresh_token`, hay que revocar el acceso en la cuenta de Google y reintentar.
- La sección "Ajustes de la cuenta" es solo un espacio reservado ("Próximamente").
- La sección "Carpetas de Gmail" de `VistaCuentas.vue` es una prueba temporal; está pensada para sustituirse cuando la bandeja use carpetas reales.
- Los contadores pueden quedar desactualizados hasta pulsar Actualizar (se refrescan al cambiar de cuenta/carpeta o con el botón); las acciones de leído/favorito ajustan el contador de forma optimista.
- Si se marca "no leído" mientras el marcado automático de leído sigue en vuelo, el orden de llegada al servidor podría dejar el estado final distinto al de la interfaz; poco probable y sin resolver todavía.
- Las cuentas conectadas antes de activar `windows-native` en `keyring` no tienen refresh token persistido: hay que eliminarlas y volver a conectarlas para que `listar_carpetas` funcione tras reiniciar.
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
- **2026-12-23 — IMAP de Gmail (listar carpetas)**: `correo_imap.rs` con TLS y XOAUTH2, comando `listar_carpetas` con detección de tipo por atributos IMAP, caché de access token solo en memoria (`EstadoTokens`) con renovación vía refresh token, botón temporal "Cargar carpetas" en `VistaCuentas`. Sin descargar correos todavía.
- **2026-12-23 — Arreglo del almacén de credenciales de Windows**: `keyring` pasa a tener la feature `windows-native` (antes usaba el mock en memoria y el refresh token se perdía al reiniciar); `guardar_refresh_token` verifica el guardado leyendo de vuelta y devuelve un error claro si falla.
- **2026-12-23 — Bandeja real de Gmail (solo cabeceras)**: comando `listar_correos` con `EXAMINE`, `UID FETCH`, `BODY.PEEK[HEADER.FIELDS (FROM SUBJECT DATE)]` y `mail-parser`; `App.vue` carga `INBOX` (límite 50) para la primera cuenta con estados de carga/error y botón Actualizar; `ListaCorreos` con fecha corta y estrella de favorito; eliminado `correos_de_prueba`; visor con aviso de siguiente paso.
- **2026-12-24 — Lectura del contenido del correo**: comando `obtener_correo` con límite de 25 MB y `BODY.PEEK[]`, structs `CorreoCompleto`/`AdjuntoInfo`; visor con DOMPurify + iframe sandbox + CSP, texto plano en `<pre>`, imágenes remotas bloqueadas con botón por correo, enlaces interceptados hacia opener y lista de adjuntos sin descarga; permiso mínimo `opener:allow-open-url` con scope http/https/mailto.
- **2026-12-26 — Bandeja de una sola vista (estilo Gmail)**: `modoCorreos` (`lista`/`leyendo`), lista a todo el ancho con remitente/asunto/fecha en una fila, visor a todo el ancho con barra de volver y Esc, `v-show` + guardado/restauración de scroll, reseteo al cambiar de cuenta o vista y limpieza del layout de tres columnas (commit `efb8c1b`, subido a `main`).
- **2026-12-26 — Ajustes y carga de imágenes remotas**: tabla `ajustes`, comandos `obtener_ajuste`/`guardar_ajuste` con clave y valores validados en Rust, opción Ajustes en la barra lateral, `VistaAjustes.vue` con el interruptor de privacidad, `App.vue` carga el ajuste (por defecto `true`) y lo pasa a `VisorCorreo`; con el ajuste activo la CSP permite `img-src data: https:` desde el inicio sin aviso, y desactivado se bloquean con botón por correo.
- **2026-12-26 — Carpetas reales en la barra lateral y paginación**: comando `estado_carpetas` (una conexión, `STATUS (MESSAGES UNSEEN)`, omite fallos), `listar_correos` paginado con `PaginaCorreos` por rango de secuencia (`FETCH` con `UID`, sin `UID SEARCH ALL`), decodificación UTF-7 modificada para `nombreVisible`, carpetas reales ordenadas en español con contadores, `carpetaActiva` pasada a lista y visor, y "Cargar más"/"Actualizar" con respuestas atrasadas ignoradas (commit `b219ce4`, subido a `main`).
- **2026-12-26 — Marcar leído y favorito en Gmail**: comandos `marcar_leido`/`marcar_favorito` con `SELECT` + `UID STORE +/-FLAGS.SILENT`, lista blanca `BanderaPermitida` (`\Seen`/`\Flagged`) y error "Gmail no permitió el cambio."; ajuste `marcar_leido_al_abrir` (por defecto `true`) con segundo interruptor en Ajustes; estrella clicable en cada fila de la lista; botones de favorito y "Marcar como no leído" en el visor; marcado automático solo tras cargar bien el contenido; interfaz optimista con reversión por cuenta/carpeta/uid y refresco de contadores en segundo plano.
