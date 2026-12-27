# AGENTS.md — Contexto para futuras sesiones

Este archivo resume lo que hay que saber antes de tocar **Gestormail**. Está basado en el código real del repositorio; si algo cambia, actualiza también este archivo y `docs/PROGRESO.md`.

## Qué es Gestormail

Gestormail es un **cliente de correo de escritorio** (Tauri 2 + Vue 3 + TypeScript) pensado para **unificar varias cuentas** (Gmail, Microsoft, Yahoo), con **plantillas de correo con marcadores `{{campo}}`** y **contactos organizados en grupos**.

Punto clave del diseño:

- Gestormail **no guarda los correos en su propia base de datos**. La idea es que lea y modifique los buzones reales de cada proveedor (protocolos/servicios del proveedor, p. ej. IMAP/SMTP), que serán la fuente de verdad.
- La base **SQLite local solo guarda datos propios** de la app: contactos, grupos (y sus miembros), plantillas y las cuentas conectadas (email y proveedor, sin tokens).
- Estado actual: las **cuentas son reales** (OAuth2 de Google y SQLite), la **barra lateral muestra las carpetas reales de Gmail** con contadores de no leídos (`STATUS`), la **bandeja lista correos reales paginados** de 50 en 50 por carpeta (`EXAMINE` + `FETCH`/`BODY.PEEK`) y el **visor descarga y muestra el contenido** del correo seleccionado de la carpeta activa (texto plano o HTML saneado en iframe, más metadatos de adjuntos sin descargarlos). Se puede **marcar leído/no leído (`\Seen`) y favorito (`\Flagged`)** reflejado en Gmail (con interfaz optimista); la lectura sigue siendo `EXAMINE` + `BODY.PEEK` + `STATUS`, solo los dos comandos de cambio abren con `SELECT` y `UID STORE`. También se **envían correos reales por SMTP de Gmail con XOAUTH2** desde "Redactar" (texto plano y adjuntos reales leídos de disco). No se borran/mueven/copian correos y no se descargan adjuntos en el visor. `correos_de_prueba` ya no existe.

## Stack y estructura

- **Frontend**: Vue 3 (`<script setup lang="ts">`), TypeScript, Vite. API de Tauri en `@tauri-apps/api/core` (`invoke`).
- **Backend**: Rust en `src-tauri/`, Tauri 2, `serde` (derive), `rusqlite` con feature `bundled` (SQLite compilado dentro de la app).
- **Ventana**: configuración en `src-tauri/tauri.conf.json`, identificador `com.ian.gestormail`.

Carpetas y archivos importantes:

```
src/
  main.ts                 Arranque de Vue (createApp(App).mount("#app")).
  App.vue                 Estado raíz: cuentas reales (listar_cuentas; se recargan al recibir cuentasCambiadas
                          de VistaCuentas), cuentaActiva (por ahora la primera cuenta), carpetas reales
                          (listar_carpetas), estadosCarpetas/errorCarpetas (estado_carpetas), carpetaActiva
                          (ruta IMAP original, por defecto "INBOX"), correos reales paginados de esa carpeta
                          (listar_correos con desplazamiento/limite 50 -> PaginaCorreos: correos, total,
                          hayMas), cargandoCorreos/cargandoMas/errorCorreos/errorCargarMas, correo
                          seleccionado, vistaActual y modoCorreos ("lista" | "leyendo").
                          La vista de correos muestra una sola cosa a la vez: en "lista" ListaCorreos ocupa
                          todo el ancho; al hacer clic pasa a "leyendo" y VisorCorreo ocupa todo el ancho con
                          barra de volver. La flecha, @volver o Esc vuelven a "lista"; al cambiar de cuenta,
                          carpeta o vista se resetea a "lista" sin selección y se recarga (y al cambiar de
                          cuenta se recargan carpetas y contadores). ListaCorreos se mantiene montada con
                          v-show mientras se lee y App guarda/restaura su scrollTop; los correos ya cargados
                          con "Cargar más" se conservan al volver. Las respuestas atrasadas de listar_correos
                          se ignoran comparando secuencia, cuenta y carpeta. "Actualizar" recarga desde 0 y
                          refresca contadores. También guarda cargarImagenesRemotas y marcarLeidoAlAbrir
                          (ambos por defecto true; se cargan al montar con obtener_ajuste) y los pasa por props
                          a VisorCorreo y VistaAjustes; VistaAjustes avisa con @actualizar y
                          @actualizar-marcar-leido. Pasa carpetas, contadores, carpetaActiva y errorCarpetas a
                          SidebarCuentas, y rutaImap a VisorCorreo.
                          Interfaz optimista: al marcar leído/no leído o favorito actualiza de inmediato
                          correos y correoSeleccionado (identificados por cuenta + carpeta + uid) y el
                          contador de no leídos (+1/-1); si Rust falla revierte solo el campo intentado y
                          muestra un aviso discreto (avisoError, fijo abajo a la derecha). Tras cambiar
                          favorito refresca contadores con estado_carpetas en segundo plano (incluye
                          Destacados). Maneja @alternar-favorito (lista y visor), @marcar-no-leido y
                          @correo-leido (marcado automático ya hecho por el visor).
                          Reparte props/emits y elige la vista con v-if / v-else-if / v-else.
                          VistaRedactar se mantiene montada con v-show para que un envío en curso
                          continúe si se cambia de vista y el resultado se vea al volver a Redactar.
                          Pasa cuentas por props a VistaCuentas y VistaRedactar.
  types.ts                Interfaces compartidas: Correo (uid, remitente, remitenteEmail, asunto, fecha, leido,
                          favorito), CorreoCompleto (uid, remitente, remitenteEmail, para, cc, asunto, fecha,
                          textoPlano, html, adjuntos), AdjuntoInfo (nombre, tipo, tamano), Cuenta (id, email,
                          proveedor), Contacto, Grupo, Plantilla, Adjunto, Carpeta (nombre, nombreVisible,
                          rutaImap, tipo), EstadoCarpeta (rutaImap, total, noLeidos), PaginaCorreos (correos,
                          total, hayMas); tipo Vista ("correos" | "contactos" | "grupos" | "plantillas" |
                          "redactar" | "cuentas" | "ajustes").
  utils/marcadores.ts     Funciones puras extraerMarcadores, rellenarMarcadores, marcadoresPendientes
                          (nombres de los {{campo}} que TODAVÍA quedan en un texto final) y
                          tieneMarcadoresVacios (detecta "{{}}" o "{{   }}" sin nombre de campo).
  utils/carpetas.ts       Utilidades puras para la barra lateral: orden de carpetas especiales
                          (inbox, flagged, sent, drafts, junk, trash, important, all), nombres amigables en
                          español por tipo, tipos con contador de no leídos y nombreAmigableCarpeta.
  components/
    SidebarCuentas.vue    Opción Cuentas arriba del botón Redactar; debajo las carpetas REALES de Gmail en
                          orden fijo: Bandeja de entrada, Destacados, Enviados, Borradores, Spam, Papelera,
                          Importantes, Todos los mensajes y después las etiquetas propias. Nombre amigable en
                          español por tipo; contador de no leídos a la derecha en Bandeja de entrada, Spam,
                          Borradores, Importantes y etiquetas. Resalta la carpeta activa. Si falla la carga
                          muestra un error discreto y deja visible al menos Bandeja de entrada (INBOX).
                          Opciones Contactos, Grupos y Plantillas y sección final Ajustes.
                          Props: vistaActual, carpetas, estadosCarpetas, carpetaActiva, errorCarpetas.
                          Emits: cambiarVista, seleccionarCarpeta(rutaImap).
    VistaCuentas.vue      Dos paneles: botón "Agregar cuenta de Gmail" + lista de cuentas reales (email y
                          proveedor) a la izquierda; panel derecho con modos "ninguno" | "ver" | "confirmando".
                          Ver muestra correo, proveedor, Eliminar cuenta (confirmación en pantalla) y
                          "Ajustes de la cuenta" (Próximamente). Props: cuentas. Emit: cuentasCambiadas.
    ListaCorreos.vue      Lista de la carpeta activa a todo el ancho (grid-column: 2 / -1). Encabezado con
                          nombre de la carpeta, rango "1–50 de N" y botón Actualizar. Cada fila: remitente a
                          la izquierda (con estrella si favorito), asunto en el centro con ellipsis y fecha
                          corta a la derecha; negrita si no leído. Al final botón "Cargar más" (o "Cargando…"
                          deshabilitado) solo si hayMas; mensaje "Esta carpeta está vacía"; errores de carga y
                          de cargar más. Expone guardarScroll/restaurarScroll.
                          Cada fila tiene una estrella clicable (★ llena si es favorito; ☆ vacía visible al
                          pasar el cursor si no lo es) que alterna favorito sin abrir el visor (@click.stop).
                          Props: nombreCarpeta, correos, total, hayMas, correoSeleccionadoUid, cargando,
                          cargandoMas, error, errorCargarMas, hayCuenta.
                          Emits: seleccionar, actualizar, cargarMas, alternarFavorito(correo).
    VisorCorreo.vue       Ocupa todo el ancho (grid-column: 2 / -1). Recibe correo, cuentaId, rutaImap
                          (carpeta activa, no fija "INBOX"), cargarImagenesRemotas y marcarLeidoAlAbrir; emite
                          volver, alternarFavorito, marcarNoLeido y correoLeido({cuentaId, rutaImap, uid}).
                          Arriba: barra con flecha "←" (aria-label "Volver a la bandeja"), asunto, botón
                          estrella (alternar favorito, aria-label Añadir/Quitar de destacados) y botón
                          "Marcar como no leído". Cuando obtener_correo carga bien, el ajuste
                          marcarLeidoAlAbrir está activo, el correo no estaba leído y sigue siendo el
                          seleccionado (mismo uid, cuenta y carpeta), llama a marcar_leido(true) y emite
                          correoLeido; si la carga falla no marca nada. Debajo: cabecera (De, Para, Cc, fecha larga,
                          asunto), cuerpo: HTML saneado con DOMPurify dentro de <iframe
                          sandbox="allow-same-origin" srcdoc> con CSP (default-src 'none'; img-src data:
                          [https: si el ajuste está activo o se permitió para este correo]; style-src
                          'unsafe-inline'), o texto plano en <pre>. Nunca usa v-html. Si el ajuste global
                          está activo, img-src data: https: desde el inicio, sin aviso ni botón; si está
                          desactivado, imágenes remotas bloqueadas con aviso y botón por correo. Clics en
                          enlaces se interceptan y se abren con openUrl solo si son http/https/mailto. Esc
                          dentro del iframe también emite "volver". Llama a obtener_correo con la ruta
                          recibida (no fija "INBOX") e ignora respuestas atrasadas comparando uid, cuenta y
                          carpeta. Lista adjuntos (nombre y tamaño) con "Descarga disponible próximamente".
    VistaAjustes.vue      Panel "Privacidad" con dos interruptores: "Cargar imágenes remotas en los
                          correos" y "Marcar como leído al abrir un correo". Al cambiarlos guarda con
                          guardar_ajuste y emite actualizar / actualizarMarcarLeido; errores en pantalla.
                          Props: cargarImagenesRemotas, marcarLeidoAlAbrir.
                          Emits: actualizar, actualizarMarcarLeido.
    VistaContactos.vue    Formulario y lista de contactos (agregar_contacto, listar_contactos).
    VistaGrupos.vue       Dos paneles: grupos (crear/listar) y contactos del grupo (agregar/quitar).
    VistaPlantillas.vue   Dos paneles con modos "ninguno" | "ver" | "editar"; CRUD de plantillas
                          y sección "Probar la plantilla" con marcadores y vista previa.
    VistaRedactar.vue     Redacción: Desde (cuentas reales por props; si no hay, aviso y Enviar deshabilitado),
                          chips de destinatarios (contacto, grupo o email a mano), plantilla con marcadores,
                          contador de destinatarios únicos, adjuntos reales (selector del sistema; guarda
                          rutas y metadatos, Rust los lee al enviar) y envío real por SMTP.
                          Al pulsar Enviar valida cuenta, destinatarios, asunto y que no queden marcadores
                          {{campo}} sin rellenar sobre el asunto y el cuerpo FINALES (con
                          `marcadoresPendientes`: error "Campos sin rellenar: ..."; las llaves "{{}}" o
                          "{{   }}" sin nombre dan "Hay llaves {{ }} sin nombre de campo"); luego muestra un
                          panel de confirmación en pantalla (cuenta origen, nº y lista desplegable de
                          destinatarios, asunto, nº y tamaño de adjuntos) con "Confirmar y enviar" y "Volver
                          a editar". Casilla "Ocultar destinatarios entre sí (CCO)" activada por defecto si
                          hay más de un destinatario. Mientras envía, campos bloqueados y botón "Enviando…"
                          deshabilitado. Solo si el envío tiene éxito limpia el formulario y muestra
                          "Correo enviado correctamente."; si falla, el borrador queda intacto con el error.
                          Los inputs de marcador escuchan `@input` y `@change`, reemplazan el objeto
                          `valores` y actualizan solo el tramo de texto de ese marcador (con posiciones
                          guardadas), así conservan las ediciones manuales y la escritura letra a letra.
                          La plantilla se aplica con un `watch` sobre `plantillaSeleccionadaId` (no con
                          `@change`) y se comparan los ids como texto con `String(...)`.
                          En desarrollo (`import.meta.env.DEV`) muestra arriba un panel monoespaciado
                          `pre.diagnostico` con id/tipo de plantilla, plantillas cargadas, textos base,
                          marcadores, valores, asunto/cuerpo actuales y la condición de casillas; al
                          aplicar plantilla hace `console.log` solo en desarrollo con id, nombre y
                          marcadores (nunca asunto, cuerpo ni datos de correos). Es temporal.
    VistaRedactar.test.ts Pruebas de componente con Vitest + @vue/test-utils + jsdom: mockean
                          `invoke` y cubren plantilla con `{{ caminar }}` (un solo input), la plantilla
                          "denegado" con `{{ caminar  }}` y selección repetida, envío con valor, aviso si
                          falta, edición manual del cuerpo, cambio de plantilla, `change`, foco y
                          escritura letra a letra.
  utils/marcadores.test.ts Pruebas puras de `extraerMarcadores`, `rellenarMarcadores`,
                          `marcadoresPendientes` y `tieneMarcadoresVacios` (varios espacios, llamadas
                          seguidas sin estado de regex y llaves vacías).
  assets/, env.d.ts, etc. Restos del template de Vite/Tauri.

src-tauri/
  Cargo.toml              Dependencias: tauri 2, tauri-plugin-opener, tauri-plugin-dialog, serde, serde_json,
                          rusqlite (bundled), reqwest (rustls), tokio, sha2, base64, rand, url,
                          keyring (con feature "windows-native"), async-imap (runtime-tokio),
                          tokio-rustls (ring), rustls-native-certs, futures-util, mail-parser (full_encoding),
                          lettre (builder, hostname, smtp-transport, tokio1, tokio1-rustls-tls).
  tauri.conf.json         Configuración de la app (productName gestormail, identifier com.ian.gestormail).
  capabilities/default.json  Permisos de Tauri: core:default, dialog:default y opener:allow-open-url con
                          scope solo http://*, https://* y mailto:* (mínimo para abrir enlaces con openUrl).
  src/main.rs             Entrada del binario; llama a gestormail_lib::run().
  src/lib.rs              run(): plugins dialog y opener, setup que inicializa la BD y registra EstadoTokens,
                          generate_handler con todos los comandos, struct InfoArchivo + greet e info_archivo
                          (metadatos de un archivo para adjuntos).
  src/db.rs               Todo lo de SQLite: EstadoDb(Mutex<Connection>), inicializar(), structs Contacto, Grupo
                          (camelCase), Plantilla y Cuenta (camelCase), y los comandos de contactos, grupos,
                          plantillas, cuentas (listar_cuentas, eliminar_cuenta) y ajustes (obtener_ajuste,
                          guardar_ajuste). Las claves de ajuste se validan en Rust contra una lista fija:
                          "cargar_imagenes_remotas" y "marcar_leido_al_abrir", ambas con "true" o "false".
  src/google_auth.rs      Inicio de sesión con Google (OAuth 2.0 para apps de escritorio): PKCE S256, state,
                          callback loopback en 127.0.0.1 con puerto aleatorio y timeout de 2 minutos, canje de
                          tokens, lectura del correo (id_token o userinfo), guardado del refresh token en el
                          almacén del sistema y comando conectar_cuenta_gmail. También guarda el access token
                          SOLO en memoria (EstadoTokens: Mutex<HashMap<correo, token + caducidad>>) y lo renueva
                          con el refresh token mediante la función interna obtener_access_token (no es comando).
  src/correo_imap.rs      Conexión IMAP a imap.gmail.com:993 con TLS (tokio-rustls + certificados raíz del
                          sistema) y autenticación SASL XOAUTH2 (usuario + access token en memoria).
                          - listar_carpetas(cuenta_id) -> Vec<Carpeta> (nombre, nombreVisible, rutaImap, tipo);
                            el tipo se deduce de los atributos IMAP (\Inbox/INBOX, \Sent, \Drafts, \Trash,
                            \Junk, \Flagged, \All, \Important) y no del nombre; las demás son "etiqueta"; se
                            ignoran las \Noselect. El nombre visible se decodifica de UTF-7 modificado de
                            IMAP (RFC 3501) con `decodificar_utf7_modificado`; rutaImap guarda siempre el
                            nombre original para todos los comandos.
                          - estado_carpetas(cuenta_id, rutas) -> Vec<EstadoCarpeta> (rutaImap, total, noLeidos).
                            Abre UNA conexión, hace STATUS (MESSAGES UNSEEN) de cada ruta (no abre la carpeta
                            ni cambia banderas), omite las que fallan sin abortar las demás y hace LOGOUT
                            siempre.
                          - listar_correos(cuenta_id, ruta_imap, desplazamiento, limite) -> PaginaCorreos
                            (correos, total, hayMas). EXAMINE da el total (EXISTS); calcula el rango de
                            números de secuencia de los últimos `limite` desde `desplazamiento` y usa FETCH
                            (no UID FETCH, porque el rango son números de secuencia) pidiendo UID, FLAGS,
                            INTERNALDATE y BODY.PEEK[HEADER.FIELDS (FROM SUBJECT DATE)] (nunca marca leído);
                            sin UID SEARCH ALL. Decodifica cabeceras con mail-parser, ordena del UID mayor al
                            menor y hace LOGOUT siempre. Carpeta vacía o desplazamiento >= total -> lista
                            vacía sin error.
                          - obtener_correo(cuenta_id, ruta_imap, uid) -> CorreoCompleto (uid, remitente,
                            remitenteEmail, para, cc, asunto, fecha, textoPlano, html, adjuntos). EXAMINE,
                            consulta RFC822.SIZE y si supera 25 MB devuelve "Este correo es demasiado grande
                            para mostrarlo todavía."; si no, UID FETCH (INTERNALDATE BODY.PEEK[]) y analiza con
                            mail-parser. Solo toma partes reales Text/Html; si no hay ninguna devuelve
                            textoPlano "(Este correo no tiene contenido de texto.)". adjuntos = Vec<AdjuntoInfo>
                            (nombre, tipo, tamano) sin contenido. LOGOUT siempre.
                          - marcar_leido(cuenta_id, ruta_imap, uid, leido) y marcar_favorito(cuenta_id, ruta_imap,
                            uid, favorito) -> Result<(), String>. Son los únicos comandos que abren la
                            carpeta con SELECT (lectura/escritura) y hacen UID STORE con +FLAGS.SILENT o
                            -FLAGS.SILENT sobre \Seen o \Flagged; comprueban la respuesta consumiendo el flujo
                            (error si el servidor responde NO) y hacen LOGOUT siempre. Si Gmail rechaza el
                            cambio devuelven "Gmail no permitió el cambio.". No existe ningún comando para
                            borrar, mover, copiar, hacer EXPUNGE ni aceptar banderas arbitrarias.
                          - Los errores nunca incluyen remitentes, asuntos, contenido, adjuntos ni tokens; el
                            contenido de los correos es privado y no debe imprimirse ni registrarse en logs.
  src/correo_smtp.rs      Envío real por SMTP de Gmail (smtp.gmail.com:465, TLS implícito con rustls,
                          autenticación SASL XOAUTH2 mediante lettre y obtener_access_token). Comando
                          enviar_correo(cuenta_id, destinatarios, ocultar_destinatarios, asunto, cuerpo,
                          adjuntos) -> Result<(), String>.
                          - Validaciones en Rust: 1..=100 destinatarios, formato de email válido sin CR/LF,
                            sin repetidos (trim + minúsculas), asunto no vacío sin CR/LF, adjuntos existentes
                            y que sean archivos, total de adjuntos <= 18 MB (Base64 ~24 MB, límite Gmail
                            25 MB). Errores genéricos sin incluir direcciones, asunto, cuerpo ni nombres.
                          - MIME: De = correo de la cuenta; si ocultar_destinatarios y >1 destinatario,
                            Para = propia cuenta y el resto en Cco (Bcc); si no, todos en Para. Texto plano
                            UTF-8; con adjuntos multipart/mixed leyendo los archivos y detectando MIME por
                            extensión (application/octet-stream si se desconoce). Lettre codifica asunto y
                            nombres no ASCII.
                          - Timeout total de 60 s; sin reintentos automáticos (evitar duplicados). Si Gmail
                            responde 535/534 al autenticar devuelve exactamente "La sesión de Google caducó.
                            Elimina la cuenta y vuelve a conectarla.". No hace APPEND a IMAP: Gmail ya guarda
                            la copia en Enviados.
  icons/, build.rs        Iconos y script de build de Tauri.

docs/PROGRESO.md          Estado del proyecto: hecho, pendiente, decisiones, problemas y registro de sesiones.
```

Comandos de Rust registrados hoy en `generate_handler!`: `greet`, `agregar_contacto`, `listar_contactos`, `crear_grupo`, `listar_grupos`, `agregar_contacto_a_grupo`, `quitar_contacto_de_grupo`, `contactos_de_grupo`, `crear_plantilla`, `listar_plantillas`, `actualizar_plantilla`, `eliminar_plantilla`, `info_archivo`, `conectar_cuenta_gmail`, `listar_cuentas`, `eliminar_cuenta`, `listar_carpetas`, `estado_carpetas`, `listar_correos`, `obtener_correo`, `marcar_leido`, `marcar_favorito`, `enviar_correo`, `obtener_ajuste`, `guardar_ajuste`.

`listar_cuentas`/`eliminar_cuenta`/`obtener_ajuste`/`guardar_ajuste` están en `db.rs`; `listar_carpetas`, `estado_carpetas`, `listar_correos`, `obtener_correo`, `marcar_leido` y `marcar_favorito` en `correo_imap.rs`; `enviar_correo` en `correo_smtp.rs`. `correos_de_prueba` fue eliminado. **No existe ningún comando que devuelva un access token o un refresh token.**

Reglas de seguridad del visor de correo:

- **Envío SMTP seguro**: `smtp.gmail.com:465` con TLS implícito verificado y solo `Mechanism::Xoauth2`; nunca se registran tokens, destinatarios, asunto, cuerpo ni nombres de adjuntos en logs/errores. Se rechazan CR/LF en asunto y direcciones (inyección de cabeceras). Sin reintentos automáticos y sin APPEND a IMAP (Gmail guarda la copia en Enviados). El frontend valida por usabilidad, pero Rust repite todas las validaciones.
- **Lista blanca de banderas (`BanderaPermitida`)**: solo `\Seen` (`marcar_leido`) y `\Flagged` (`marcar_favorito`); los comandos reciben un `bool`, nunca una bandera desde el frontend. No hay comandos de borrar, mover, copiar ni `EXPUNGE`.
- **`SELECT` vs `EXAMINE`**: la lectura (`listar_correos`, `obtener_correo`, `listar_carpetas`, `estado_carpetas`) sigue con `EXAMINE`/`STATUS` y `BODY.PEEK`; solo `marcar_leido` y `marcar_favorito` abren con `SELECT` para hacer `UID STORE +FLAGS.SILENT`/`-FLAGS.SILENT`. Si Gmail rechaza, error `"Gmail no permitió el cambio."`.
- **Interfaz optimista**: App actualiza al instante `correos`/`correoSeleccionado` y el contador de no leídos; si falla, revierte solo el campo intentado identificando cuenta + carpeta + uid (el contador por su ruta si la cuenta no cambió) y muestra un aviso discreto. Tras favorito refresca contadores con `estado_carpetas` en segundo plano (incluye Destacados).
- **Nunca usar `v-html`** con contenido de correos. El HTML del correo siempre pasa por DOMPurify y se muestra en `<iframe sandbox="allow-same-origin">` (sin `allow-scripts`) con `srcdoc` que incluye CSP `default-src 'none'; img-src data:[ https:]; style-src 'unsafe-inline'`.
- **Imágenes remotas**: el ajuste `cargar_imagenes_remotas` vale `true` por defecto (si no existe en SQLite), de modo que la CSP permite `img-src data: https:` desde el inicio (nunca `http:`), sin aviso ni botón. Si el usuario lo desactiva, la CSP queda en `img-src data:` y, si el HTML tiene imágenes remotas, se muestra el aviso y el botón "Mostrar imágenes de este correo" (solo para ese correo). Riesgo asumido: con el ajuste activo se cargan píxeles de rastreo; por eso existe el interruptor en Ajustes > Privacidad.
- Los enlaces del iframe se interceptan en el padre y solo se abren con el plugin opener si son `http`, `https` o `mailto`.
- Limitación conocida: las imágenes incrustadas con `cid:` no se muestran todavía (el HTML saneado no las resuelve a datos) y la CSP las bloquea.

Plugins de Tauri registrados en `lib.rs`: `tauri-plugin-opener` y `tauri-plugin-dialog`. Permisos en `capabilities/default.json`: `core:default`, `dialog:default` y `opener:allow-open-url` con scope explícito `http://*`, `https://*`, `mailto:*` (mínimo necesario; `conectar_cuenta_gmail` abre el navegador desde Rust sin pasar por capabilities). El diálogo se usa desde el frontend con `open()` de `@tauri-apps/plugin-dialog`; `info_archivo` solo lee metadatos (`std::fs::metadata`), nunca el contenido del adjunto. `VisorCorreo` usa `openUrl` de `@tauri-apps/plugin-opener` para los enlaces de los correos.

Credenciales de Google (reglas de seguridad):

- `google_client.json` (cliente OAuth de escritorio descargado de Google Cloud Console) está en `app_data_dir/google_client.json`, **fuera del repositorio**. Se lee en tiempo de ejecución con serde; **nunca** se copia su contenido al código, al repo, a logs ni al chat. Para comprobar si existe, usar solo `Path::exists`.
- Nunca imprimir, registrar ni mostrar `client_secret`, códigos de autorización, `access_token`, `refresh_token` ni `id_token`.
- El **refresh token** se guarda en el almacén de credenciales del sistema con `keyring` (servicio `gestormail`, usuario = correo de la cuenta). SQLite (`cuentas`) guarda únicamente `id`, `email` y `proveedor`.
- **`keyring` debe declararse con `features = ["windows-native"]`** en `Cargo.toml`: la versión 3 no activa ninguna feature por defecto y, sin esa feature, en Windows usa el almacén *mock* en memoria (el token se pierde al reiniciar y no aparece en `cmdkey /list`). `guardar_refresh_token` lee el token de vuelta tras guardarlo y devuelve "No se pudo guardar la sesión de forma segura en este equipo." si no coincide. La lectura en `obtener_access_token` usa el mismo servicio y el mismo correo como usuario. Si se cambia de feature o de almacén, las cuentas ya conectadas deben volver a conectarse.
- El **access token** solo vive en memoria de Rust, en el estado de Tauri `EstadoTokens` (`Mutex<HashMap<correo, token + caducidad>>`), y **nunca se guarda en disco ni en SQLite**. `obtener_access_token` lo reutiliza si aún tiene margen (5 minutos) o lo renueva con el refresh token. Si Google responde `invalid_grant`, devuelve exactamente: "La sesión de Google caducó. Elimina la cuenta y vuelve a conectarla."
- `eliminar_cuenta` borra la fila de SQLite, la credencial del almacén del sistema y el access token en memoria.
- La conexión IMAP a Gmail verifica TLS normalmente (certificados raíz del sistema, proveedor `ring`); no se desactiva ninguna validación.

Detalles de la base de datos:

- Ruta: `app_data_dir()/gestormail.db`. En Windows: `C:\Users\<usuario>\AppData\Roaming\com.ian.gestormail\gestormail.db`. Está **fuera del repositorio**.
- Al abrir se ejecuta `PRAGMA foreign_keys = ON;`.
- Tablas: `contactos` (id, nombre, email UNIQUE), `grupos` (id, nombre UNIQUE), `grupo_contactos` (grupo_id, contacto_id, PK compuesta, FKs con `ON DELETE CASCADE`), `plantillas` (id, nombre UNIQUE, asunto, cuerpo), `cuentas` (id, email UNIQUE, proveedor) y `ajustes` (clave TEXT PRIMARY KEY, valor TEXT NOT NULL). Los tokens de las cuentas no se guardan en SQLite. Las claves de `ajustes` solo pueden ser las de la lista fija de `db.rs` (`cargar_imagenes_remotas` y `marcar_leido_al_abrir`, ambas `"true"`/`"false"`).
- La conexión se comparte como estado de Tauri: `app.manage(EstadoDb(Mutex::new(conexion)))` y los comandos la reciben con `State<'_, EstadoDb>`.

## Comandos útiles

Desde la raíz del proyecto:

- `npm run tauri dev` — lanza la app en desarrollo (Vite + Tauri).
- `npm test` — ejecuta las pruebas de componentes con Vitest (`vitest run`, DOM simulado jsdom).
- `npx vitest run --reporter=verbose --disable-console-intercept` — muestra también los `console.log` de cada paso de la prueba.
- `npm run build` — `vue-tsc --noEmit && vite build` (comprueba tipos y compila el frontend).
- `cargo check` — comprobación de Rust; ejecutarlo dentro de `src-tauri/` o con `--manifest-path src-tauri/Cargo.toml`.

## Convenciones del proyecto

- Componentes Vue con `<script setup lang="ts">` y TypeScript; tipos compartidos en `src/types.ts`.
- Datos hacia abajo por **props** y eventos hacia arriba por **emits** (`defineProps`, `defineEmits`). Las vistas de contactos, grupos, plantillas y cuentas hablan directamente con Rust; `App.vue` coordina la vista activa, los correos y las cuentas. Las cuentas se cargan una sola vez en `App.vue` (`listar_cuentas`) y se pasan por props a `VistaCuentas` y `VistaRedactar`; `VistaCuentas` avisa con `cuentasCambiadas` tras agregar o eliminar para que el padre recargue.
- Para pantallas con estados excluyentes, usar **un solo ref de estado** (p. ej. `vistaActual: Vista`, `modo: "ninguno" | "ver" | "editar"` o `modoCorreos: "lista" | "leyendo"`) en vez de varios booleanos.
- El diseño general es una barra lateral fija (220px) y un área principal (`grid-template-columns: 220px 1fr`). Las vistas ocupan `grid-column: 2 / -1`; la de correos alterna lista o visor, nunca los dos visibles.
- Los comandos que pueden fallar devuelven `Result<T, String>` con mensajes claros en español; el frontend los llama con `invoke` dentro de `try/catch` y muestra `String(e)` en pantalla.
- Los ajustes usan las claves y valores de una lista fija validada en Rust (`validar_clave_ajuste`/`validar_valor_ajuste`); el frontend no decide qué claves son válidas.
- Structs de Rust que se envían a Vue llevan `#[derive(Serialize)]`. Si tienen campos compuestos, usar `#[serde(rename_all = "camelCase")]` (como `Grupo.total_contactos` → `totalContactos`); las interfaces de `types.ts` deben coincidir.
- Todo comando nuevo debe importarse y registrarse en `tauri::generate_handler![...]` en `src-tauri/src/lib.rs`.
- Texto literal con llaves dobles en templates (por ejemplo `{{ campo }}` como ejemplo visible) siempre con `v-pre` en ese elemento; si es un atributo, mover el texto al `<script>` y enlazarlo con `:prop`. No dejar `{{ }}` literales sin protección dentro de texto de template.
- `templates` de plantillas: los marcadores `{{campo}}` se guardan como texto plano y se procesan solo en el frontend con `src/utils/marcadores.ts`.
- La interfaz está en español y los comentarios del código son breves y en español.
- Las carpetas de Gmail se muestran con nombres amigables según su `tipo` (orden fijo `utils/carpetas.ts`) y las etiquetas con su `nombreVisible`; para comandos se usa siempre `rutaImap` (nombre IMAP original, UTF-7 modificado sin decodificar).
- Frontend: dependencias nuevas `dompurify` (limpieza de HTML de correos) y `@tauri-apps/plugin-opener` (`openUrl` para enlaces externos). El HTML de correos nunca se inserta con `v-html`; el texto plano se muestra como texto en `<pre>`.
- Pruebas de componentes: `vitest`, `@vue/test-utils` y `jsdom` como dependencias de desarrollo; configuración `test.environment = "jsdom"` en `vite.config.ts` (importando `defineConfig` de `vitest/config`). Los tests de vistas montan el componente real y mockean `@tauri-apps/api/core` (`invoke`) y `@tauri-apps/plugin-dialog`; no llaman a Tauri de verdad.

## Reglas para el asistente

- El usuario está **aprendiendo Tauri y Rust**: explica en español qué hace cada cambio y por qué, sin dar por sabidos conceptos de Tauri, Rust o Vue.
- Escribe **comentarios breves en español** en el código nuevo.
- Trabaja en **pasos pequeños** y verificables; no adelantes funcionalidades que no se pidieron.
- **No hagas commit ni push sin que el usuario lo pida.** Si lo pide, explica antes qué hace cada comando de Git y muestra `git status`.
- **Nunca subas `gestormail.db` ni credenciales** (tokens, contraseñas, secretos OAuth) al repositorio. La BD y `google_client.json` viven en `app_data_dir`; los refresh tokens van al almacén seguro del sistema. No leas ni muestres el contenido de `google_client.json` en el chat.
- Antes de dar una tarea por terminada, verifica con `npm run build` si tocaste el frontend y con `cargo check` si tocaste Rust (o ambos si tocaste los dos). No inventes archivos, comandos ni funciones que no existan en el código.

## Al terminar cada tarea

Actualiza **`docs/PROGRESO.md`**: mueve lo completado a "Hecho", ajusta "Pendiente", añade decisiones o problemas nuevos si aparecieron y agrega una entrada breve con la fecha en el registro de sesiones. Si cambia algo relevante de la estructura o las convenciones, actualiza también este `AGENTS.md`.
