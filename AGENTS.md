# AGENTS.md — Contexto para futuras sesiones

Este archivo resume lo que hay que saber antes de tocar **Gestormail**. Está basado en el código real del repositorio; si algo cambia, actualiza también este archivo y `docs/PROGRESO.md`.

## Qué es Gestormail

Gestormail es un **cliente de correo de escritorio** (Tauri 2 + Vue 3 + TypeScript) pensado para **unificar varias cuentas** (Gmail, Microsoft, Yahoo), con **plantillas de correo con variables `{{nombre}}` que se rellenan en un formulario al usar la plantilla** y **contactos organizados en grupos**.

Punto clave del diseño:

- Gestormail **no guarda los correos en su propia base de datos**. La idea es que lea y modifique los buzones reales de cada proveedor (protocolos/servicios del proveedor, p. ej. IMAP/SMTP), que serán la fuente de verdad.
- La base **SQLite local solo guarda datos propios** de la app: contactos, grupos (y sus miembros), plantillas y las cuentas conectadas (email y proveedor, sin tokens).
- Estado actual: las **cuentas son reales** (OAuth2 de Google y SQLite), la **barra lateral muestra las carpetas reales de Gmail** con contadores de no leídos (`STATUS`), la **bandeja lista correos reales paginados** de 50 en 50 por carpeta (`EXAMINE` + `FETCH`/`BODY.PEEK`) y el **visor descarga y muestra el contenido** del correo seleccionado de la carpeta activa (texto plano o HTML saneado en iframe, más metadatos de adjuntos sin descargarlos). Se puede **marcar leído/no leído (`\Seen`) y favorito (`\Flagged`)** reflejado en Gmail (con interfaz optimista); la lectura sigue siendo `EXAMINE` + `BODY.PEEK` + `STATUS`, solo los dos comandos de cambio abren con `SELECT` y `UID STORE`. No se borran/mueven/copian correos y no se descargan adjuntos. El envío real por SMTP ya está conectado: el botón Enviar de Redactar valida los campos finales (sin `{{`/`}}`), muestra una confirmación en pantalla con asunto, cuerpo, opción CCO y llama a `enviar_correo`; el borrador solo se limpia si Gmail acepta el envío. En Plantillas, `{{nombre}}` es una variable con nombre; al elegir una plantilla en Redactar aparece el panel "Usar plantilla" con una casilla por variable y el botón "Aplicar valores" (luego "Editar valores") que escribe el texto ya rellenado en Asunto y Cuerpo. `correos_de_prueba` ya no existe.

## Stack y estructura

- **Frontend**: Vue 3 (`<script setup lang="ts">`), TypeScript, Vite. API de Tauri en `@tauri-apps/api/core` (`invoke`).
- **Backend**: Rust en `src-tauri/`, Tauri 2, `serde` (derive), `rusqlite` con feature `bundled` (SQLite compilado dentro de la app).
- **Ventana**: configuración en `src-tauri/tauri.conf.json`, identificador `com.ian.gestormail`.

Carpetas y archivos importantes:

```
src/
  main.ts                 Arranque de Vue (createApp(App).mount("#app")).
  App.vue                 Composición (≈307 líneas): conserva las cuentas reales (listar_cuentas; se
                          recargan al recibir cuentasCambiadas de VistaCuentas), la vistaActual, versionesRecarga,
                          el ref de ListaCorreos, los ajustes con useAjustes, el aviso con useAvisoError, la
                          bandeja con useBandeja y las acciones optimistas con useAccionesCorreo; conecta las
                          vistas por props/emits y mantiene template y estilos. La vista de correos muestra una
                          sola cosa a la vez: en "lista" ListaCorreos ocupa todo el ancho; al hacer clic pasa a
                          "leyendo" y VisorCorreo ocupa todo el ancho con barra de volver. La flecha, @volver o
                          Esc vuelven a "lista"; al cambiar de cuenta, carpeta o vista se resetea a "lista" sin
                          selección y se recarga (y al cambiar de cuenta se recargan carpetas y contadores).
                          ListaCorreos se mantiene montada con v-show mientras se lee y useBandeja
                          guarda/restaura su scrollTop; los correos ya cargados con "Cargar más" se conservan al
                          volver. Interfaz optimista: al marcar leído/no leído o favorito actualiza de inmediato
                          correos y correoSeleccionado (por cuenta + carpeta + uid) y el contador de no leídos
                          (+1/-1); si Rust falla revierte solo el campo intentado y muestra avisoError fijo abajo
                          a la derecha. Tras favorito refresca contadores con estado_carpetas en segundo plano
                          (incluye Destacados). Reparte props/emits y elige la vista con v-if / v-else-if / v-else,
                          salvo VistaRedactar dentro de <KeepAlive> con v-if="vistaActual === 'redactar'" para
                          que un envío en curso continúe. Pasa cuentas por props a VistaCuentas y VistaRedactar.
                          Recarga de datos: versionesRecarga (contador por vista) se incrementa en cambiarVista
                          aunque se pulse la opción ya activa; cada vista lo recibe por versionRecarga y lo
                          observa. Pulsar la carpeta ya activa equivale a "Actualizar" y vuelve a modo lista.
  composables/            Lógica con estado extraída de App.vue (sin plantilla):
                          useAjustes.ts        Los dos ajustes (true por defecto si no existen), carga con
                                               obtener_ajuste y handlers para VistaAjustes.
                          useAvisoError.ts     avisoError temporal de 5 s y limpieza del temporizador.
                          useBandeja.ts        Recibe cuentas, vistaActual y la ref de ListaCorreos; mantiene
                                               cuentaActiva (primera cuenta), carpetas, estadosCarpetas,
                                               carpetaActiva, correos paginados de 50, total/hayMas, estados
                                               de carga/error, selección, modoCorreos, scroll, Esc y las
                                               secuencias contra respuestas atrasadas; conserva el watch
                                               inmediato de cuenta/carpeta/vista.
                          useAccionesCorreo.ts Recibe por parámetro el estado y las acciones de useBandeja
                                               y useAvisoError; gestiona leído/favorito optimista, reversión
                                               por cuenta+carpeta+uid y refresco de contadores tras favorito.
                                               Contiene los invoke("marcar_leido"/"marcar_favorito") que
                                               antes estaban en App (VisorCorreo conserva su marcar_leido
                                               automático y useRedactar su enviar_correo).
  types.ts                Interfaces compartidas: Correo (uid, remitente, remitenteEmail, asunto, fecha, leido,
                          favorito), CorreoCompleto (uid, remitente, remitenteEmail, para, cc, messageId,
                          references, replyTo, asunto, fecha, textoPlano, html, adjuntos), AdjuntoInfo (nombre,
                          tipo, tamano), Cuenta (id, email, proveedor), Contacto, Grupo, Plantilla, Adjunto,
                          Carpeta (nombre, nombreVisible, rutaImap, tipo), EstadoCarpeta (rutaImap, total,
                          noLeidos), PaginaCorreos (correos, total, hayMas); tipo Vista ("correos" |
                          "contactos" | "grupos" | "plantillas" | "redactar" | "cuentas" | "ajustes").
  utils/marcadores.ts     Funciones puras extraerVariables (nombres únicos normalizando trim,
                          espacios internos colapsados y mayúsculas/minúsculas; conserva la primera
                          forma escrita y el orden), reemplazarVariables (sustituye todas las
                          apariciones con la misma normalización, deja intacta la variable si falta
                          valor y trata el valor como texto literal), variablesSinValor (nombres que
                          faltan o están vacíos) y llavesInvalidas (true con {{}} o {{ }} vacías, {{
                          sin cerrar, }} suelta o llaves anidadas). Sus 23 pruebas (Vitest, npm test)
                          están en utils/marcadores.test.ts (sin montar componentes).
  utils/borrador.ts       Funciones puras de reconciliación del borrador de Redactar con datos
                          recargados: reconciliarPlantillaBorrador (mantener/cerrar si la plantilla
                          cambió o desapareció) y reconciliarGruposBorrador (quitar chips de grupos
                          eliminados, actualizar nombre y devolver ids para refrescar miembros). Pruebas
                          Vitest en utils/borrador.test.ts.
  utils/redactar.ts       Funciones puras de Redactar: LIMITE_ADJUNTOS, formatearTamano, esEmailValido,
                          calcularDestinatariosUnicos, claveVariable, variablesUnicasPlantilla,
                          construirSegmentosPlantilla, hayDatosPlantillaEscritos, resolverTextoPlantilla
                          y validarEnvioRedactar; tipos ConfirmacionEnvio y ConfirmacionPlantilla.
                          11 pruebas en utils/redactar.test.ts (total 98 Vitest).
  utils/correos.ts        Funciones puras de la bandeja: aplicarCambioEnLista,
                          aplicarCambioEnSeleccionado, revertirCampoEnLista, revertirCampoEnSeleccionado,
                          esMismoCorreo, ajustarContadorNoLeidos, combinarPaginaCorreos y
                          formatearRangoCorreos. 14 pruebas en utils/correos.test.ts.
  utils/correoHtml.ts     Funciones puras de seguridad del HTML del visor: sanearHtmlCorreo (DOMPurify
                          con la misma configuración restrictiva), esUrlRemota, detectarImagenesRemotas,
                          construirCsp, construirSrcdoc, obtenerUrlEnlacePermitido y esEnlacePermitido.
                          16 pruebas en utils/correoHtml.test.ts con jsdom en ese archivo.
  utils/correoFormato.ts  formatearFechaLarga para la cabecera del visor.
  utils/respuestas.ts     Funciones puras para responder y reenviar: prefijarAsunto (Re/Fwd sin duplicar
                          prefijos), destinatariosResponder (Reply-To o remitente; si el remitente soy yo,
                          Para originales), destinatariosResponderATodos (añade Para y Cc sin mí, sin
                          repetidos, minúsculas y trim), construirReferencias (References + messageId, sin
                          repetir, máximo 20 o null sin messageId), citarMensaje (cita con "> " o bloque
                          reenviado con dos líneas arriba) y htmlATexto (DOMParser sobre HTML saneado, sin
                          tocar el documento real). 18 pruebas en utils/respuestas.test.ts y 5 en
                          utils/respuestasHtml.test.ts (este último con // @vitest-environment jsdom).
  utils/carpetas.ts       Utilidades puras para la barra lateral: orden de carpetas especiales
                          (inbox, flagged, sent, drafts, junk, trash, important, all), nombres amigables en
                          español por tipo, tipos con contador de no leídos, nombreAmigableCarpeta y
                          nombreCarpetaSegunRuta (nombre de la carpeta activa con fallback INBOX/ruta).
                          4 pruebas en utils/carpetas.test.ts.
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
                          "Ajustes de la cuenta" (Próximamente). Props: cuentas y versionRecarga; al entrar o
                          al cambiar la versión emite cuentasCambiadas para recargar la lista. Conserva la
                          selección si la cuenta sigue existiendo; si desaparece vuelve a "ninguno".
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
    visor/                Subcomponentes presentacionales de VisorCorreo:
                          CuerpoCorreoHtml.vue (HTML ya saneado en <iframe sandbox="allow-same-origin"
                          srcdoc> con CSP, aviso y botón de imágenes bloqueadas, altura ajustada con
                          ResizeObserver y listeners de clic/Esc; props htmlSaneado, cargarImagenesRemotas
                          y permitirImagenesRemotas; emits abrirEnlace, volver y mostrarImagenes),
                          CabeceraCorreo.vue (De, Para, Cc, fecha larga y asunto; props correo, para, cc)
                          y AdjuntosLista.vue (nombre, tamaño legible con formatearTamano y "Descarga
                          disponible próximamente"; prop adjuntos).
    VisorCorreo.vue       Ocupa todo el ancho (grid-column: 2 / -1). Recibe correo, cuentaId, rutaImap
                          (carpeta activa, no fija "INBOX"), cargarImagenesRemotas y marcarLeidoAlAbrir; emite
                          volver, alternarFavorito, marcarNoLeido y correoLeido({cuentaId, rutaImap, uid}).
                          Conserva la carga con invoke("obtener_correo"), la protección contra respuestas
                          atrasadas comparando uid, cuenta y carpeta, el marcado automático como leído,
                          la barra superior (flecha "←" con aria-label "Volver a la bandeja", asunto,
                          estrella de favorito y "Marcar como no leído"), los estados "Cargando…" y de
                          error, el texto plano en <pre> y el permiso de imágenes por correo. Delega la
                          presentación en components/visor/ y la seguridad del HTML en utils/correoHtml.ts.
                          Cuando obtener_correo carga bien, el ajuste marcarLeidoAlAbrir está activo, el
                          correo no estaba leído y sigue siendo el seleccionado (mismo uid, cuenta y
                          carpeta), llama a marcar_leido(true) y emite correoLeido; si la carga falla no
                          marca nada. El HTML se limpia con DOMPurify y se muestra en <iframe
                          sandbox="allow-same-origin" srcdoc> con CSP (default-src 'none'; img-src data:
                          [https: si el ajuste está activo o se permitió para este correo]; style-src
                          'unsafe-inline'); nunca usa v-html. Si el ajuste global está activo, img-src
                          data: https: desde el inicio, sin aviso ni botón; si está desactivado, imágenes
                          remotas bloqueadas con aviso y botón por correo. Clics en enlaces se interceptan
                          y se abren con openUrl solo si son http/https/mailto. Esc dentro del iframe
                          también emite "volver". Lista adjuntos con "Descarga disponible próximamente".
    VistaAjustes.vue      Panel "Privacidad" con dos interruptores: "Cargar imágenes remotas en los
                          correos" y "Marcar como leído al abrir un correo". Al cambiarlos guarda con
                          guardar_ajuste y emite actualizar / actualizarMarcarLeido; errores en pantalla.
                          Props: cargarImagenesRemotas, marcarLeidoAlAbrir y versionRecarga; al entrar o
                          al cambiar la versión vuelve a leer ambos ajustes con obtener_ajuste.
                          Emits: actualizar, actualizarMarcarLeido.
    VistaContactos.vue    Formulario y lista de contactos (agregar_contacto, listar_contactos). Recibe
                          versionRecarga y recarga la lista sin borrar el formulario.
    VistaGrupos.vue       Dos paneles: grupos (crear/listar) y contactos del grupo (agregar/quitar).
                          Recibe versionRecarga, recarga grupos/contactos y conserva la selección si el
                          grupo sigue existiendo (si no, vuelve a "ninguno"); no borra el texto del formulario.
    VistaPlantillas.vue   Dos paneles con modos "ninguno" | "ver" | "editar"; CRUD de plantillas.
                          Recibe versionRecarga: al entrar o pulsar de nuevo Plantillas recarga la lista,
                          conserva la selección si existe (si no, "ninguno") y en modo "editar" no toca
                          el texto que se está escribiendo.
                          En "ver" muestra "Variables de esta plantilla" con la lista de nombres únicos
                          detectados en orden (o "Esta plantilla no tiene variables"). En el editor una
                          ayuda con v-pre dice "Escribe {{nombre}} donde quieras un espacio para rellenar
                          al usar la plantilla."; al guardar, si llavesInvalidas detecta llaves vacías, sin
                          cerrar o anidadas muestra "Hay llaves {{ }} vacías o sin cerrar. Pon un nombre
                          dentro de cada par de llaves, por ejemplo {{nombre}}." y no guarda. En la lista
                          de plantillas, las existentes con llaves inválidas llevan el aviso "Revisar llaves".
    redactar/             Subcomponentes presentacionales de VistaRedactar (props + emits, sin estado
                          persistente ni invoke; el estado y la lógica de envío viven en el padre a través
                          de useRedactar.ts, sin usar defineModel):
                          DestinatariosCampo.vue (chips, selectores, email manual y lista de únicos),
                          PlantillaFormulario.vue (selector, bloques fijos, formulario/lista de variables y
                          botón Aplicar/Editar), AdjuntosCampo.vue (lista, botón, total y aviso de 25 MB) y
                          PanelConfirmacion.vue (panel previo al envío con CCO, asunto, cuerpo y adjuntos).
                          useRedactar.ts conserva todo el estado del borrador, invoke y validaciones;
                          useRecargaRedactar.ts gestiona la recarga sin borrar el borrador.
    VistaRedactar.vue     Redacción (≈245 líneas; composición de los hijos; estado en useRedactar.ts):
                          Desde (cuentas reales por props; si no hay, aviso y Enviar deshabilitado),
                          chips de destinatarios (contacto, grupo o email a mano), plantilla opcional,
                          contador de destinatarios únicos y adjuntos (selector del sistema; guarda rutas y
                          metadatos y las envía al backend al confirmar).
                          - Al elegir una plantilla NO se toca Asunto ni Cuerpo y sus campos <input>/
                            <textarea> se ocultan: en su lugar aparecen dos bloques fijos de solo lectura
                            (elementos de texto como <div>/<p>/<span>, no controles de formulario, sin foco
                            ni escritura) con el asunto y el cuerpo de la plantilla, texto atenuado,
                            white-space: pre-wrap y la etiqueta "Plantilla «nombre»: se rellena con el
                            formulario de abajo". Los bloques se calculan con computed desde la plantilla y
                            los valores: las variables con valor se muestran sin llaves y resaltadas, y las
                            vacías conservan sus llaves tal como se escribieron. Debajo está el panel "Usar
                            plantilla" con una casilla de texto por variable única (detectada en asunto y
                            cuerpo, en orden de aparición; repetidas o con mayúsculas/espacios distintos
                            son una sola) y un único estado `estadoPlantilla` (`"rellenando"` | `"aplicada"`):
                            en "rellenando" hay cajas y el botón "Aplicar valores" (deshabilitado si falta
                            alguna variable, con aviso "Faltan por rellenar: nombre1, nombre2"); al pulsar
                            "Aplicar valores" (con confirmación en pantalla si Asunto/Cuerpo ya tenían texto)
                            pasa a "aplicada", sustituye las cajas por una lista de solo lectura
                            "variable: valor" y el botón pasa a "Editar valores", que vuelve a "rellenando"
                            conservando los valores. Cambiar de plantilla o elegir "Sin plantilla" pide
                            confirmación en pantalla si había valores escritos y reinicia a "rellenando"
                            vaciando las casillas; "Sin plantilla" no borra el texto de Asunto/Cuerpo.
                          - "Enviar" valida en orden: cuenta de origen; 1–100 destinatarios; si hay plantilla
                            activa en estado "rellenando" no avanza ("Faltan por rellenar: ..." si faltan
                            variables, si no "Pulsa «Aplicar valores» para confirmar los datos de la
                            plantilla."); asunto no vacío; que Asunto y Cuerpo finales no contengan "{{" ni
                            "}}" ("Quedan llaves {{ }} en el asunto o el cuerpo. Rellénalas o bórralas.").
                            Al primer fallo muestra el error y no avanza. Nunca incluye el contenido del correo
                            en el error.
                          - Si pasa, muestra un panel de confirmación en pantalla (sin confirm()): Desde,
                            número de destinatarios con desplegable, ASUNTO y CUERPO completos (el cuerpo en
                            un recuadro con scroll y saltos de línea respetados), número y tamaño de adjuntos,
                            casilla "Ocultar destinatarios entre sí (CCO)" activada por defecto si hay más
                            de uno (ayuda: cada persona no ve las direcciones de las demás; tú recibes copia)
                            y botones "Confirmar y enviar"/"Volver a editar". Usa <div> y no mete <details>
                            dentro de un <p>.
                          - "Confirmar y enviar" llama a invoke("enviar_correo", { cuentaId, destinatarios,
                            ocultarDestinatarios, asunto, cuerpo, adjuntos }) con las rutas de adjuntos.
                            Mientras envía, `enviando` bloquea campos/botones, muestra "Enviando…" y evita
                            dobles llamadas. Si Gmail acepta muestra el mensaje de aceptación/rebote y solo
                            entonces limpia todo el formulario (incluido el cierre del panel de plantilla,
                            sus casillas y estadoPlantilla vuelve a "rellenando"); si falla conserva el
                            borrador y muestra el error.
                          - Recarga al entrar o pulsar de nuevo Redactar (prop versionRecarga + watch,
                            onMounted/onActivated con desduplicado): vuelve a pedir contactos, grupos,
                            plantillas y emite recargarCuentas a App, sin borrar el borrador. Si hay envío
                            en curso no recarga (lo deja pendiente). Reconcilia la plantilla elegida con
                            reconciliarPlantillaBorrador (si cambió/desapareció cierra el panel con aviso)
                            y los chips con reconciliarGruposBorrador (quita eliminados, actualiza nombre)
                            y vuelve a pedir contactos_de_grupo de los grupos que siguen en el borrador.
                            Si la plantilla sigue igual conserva estadoPlantilla y valores; si cambia o
                            desaparece reinicia estadoPlantilla a "rellenando". Guarda
                            ultimaVersionRecarga/versionCarga para evitar recargas dobles y respuestas
                            atrasadas.
  assets/, env.d.ts, etc. Restos del template de Vite/Tauri.

src-tauri/
  Cargo.toml              Dependencias: tauri 2, tauri-plugin-opener, tauri-plugin-dialog, serde, serde_json,
                          rusqlite (bundled), reqwest (rustls), tokio, sha2, base64, rand, url,
                          keyring (con feature "windows-native"), async-imap (runtime-tokio),
                          tokio-rustls (ring), rustls-native-certs, futures-util, mail-parser (full_encoding),
                          lettre (0.11, default-features=false, features builder, hostname, smtp-transport,
                          tokio1 y tokio1-rustls-tls).
  tauri.conf.json         Configuración de la app (productName gestormail, identifier com.ian.gestormail).
  capabilities/default.json  Permisos de Tauri: core:default, dialog:default y opener:allow-open-url con
                          scope solo http://*, https://* y mailto:* (mínimo para abrir enlaces con openUrl).
  src/main.rs             Entrada del binario; llama a gestormail_lib::run().
  src/lib.rs              run(): plugins dialog y opener, setup que inicializa la BD y registra EstadoTokens,
                          generate_handler con todos los comandos, struct InfoArchivo + greet e info_archivo
                          (metadatos de un archivo para adjuntos).
  src/db/                 Módulo SQLite dividido por responsabilidad; mod.rs declara los submódulos y
                          reexporta con pub use lo público para conservar las rutas crate::db::*:
                          conexion.rs   EstadoDb(Mutex<Connection>), ruta_base_datos e inicializar() con
                                        PRAGMA foreign_keys y la creación de tablas en orden.
                          contactos.rs  struct Contacto y comandos agregar_contacto/listar_contactos.
                          grupos.rs     struct Grupo (camelCase) y comandos de grupos y sus miembros.
                          plantillas.rs struct Plantilla y CRUD de plantillas.
                          cuentas.rs    struct Cuenta (camelCase), guardar/obtener/listar/eliminar cuentas
                                        (el borrado limpia credenciales llamando a google_auth).
                          ajustes.rs    validación de la lista fija de claves/valores y comandos
                                        obtener_ajuste/guardar_ajuste ("cargar_imagenes_remotas" y
                                        "marcar_leido_al_abrir", ambas con "true" o "false").
  src/google_auth/        Inicio de sesión con Google dividido por responsabilidad; mod.rs solo declara
                          los submódulos y reexporta con pub use las funciones que usan lib.rs, db y
                          correo_imap (EstadoTokens, registrar_estado, olvidar_token_en_memoria,
                          eliminar_refresh_token, conectar_cuenta_gmail; obtener_access_token con
                          pub(crate) use para conservar su visibilidad original):
                          tokens.rs          Caché de access tokens SOLO en memoria (EstadoTokens:
                                             Mutex<HashMap<correo, token + caducidad>>), margen de
                                             renovación de 5 minutos y registro del estado de Tauri.
                          credenciales.rs    Lectura de google_client.json en tiempo de ejecución, refresh
                                             token en el almacén del sistema (keyring, comprobación
                                             leyendo de vuelta) y renovación del access token mediante
                                             obtener_access_token (función interna, no comando).
                          servidor_local.rs  Listener temporal en 127.0.0.1 con puerto aleatorio, una
                                             sola petición, comprobación de state y timeout de 2 minutos.
                          inicio_sesion.rs   Flujo OAuth 2.0 de escritorio (PKCE S256, state, URLs y
                                             scopes), lectura del correo (id_token o userinfo) y comando
                                             conectar_cuenta_gmail.
  src/correo_imap/        Módulo IMAP de Gmail dividido por responsabilidad; mod.rs solo declara los
                          submódulos y reexporta con pub use los comandos para conservar las rutas
                          crate::correo_imap::... (lib.rs no cambia):
                          conexion.rs   TLS verificado con certificados raíz del sistema (imap.gmail.com:993),
                                        SASL XOAUTH2 con el access token en memoria y `conectar_y_autenticar`
                                        (pub(super), compartida por los submódulos hermanos).
                          carpetas.rs   listar_carpetas y estado_carpetas (atributos IMAP, UTF-7 modificado y
                                        STATUS).
                          listado.rs    listar_correos (página de cabeceras con EXAMINE + FETCH/BODY.PEEK).
                          lectura.rs    obtener_correo (límite de 25 MB, EXAMINE + UID FETCH/BODY.PEEK[]).
                          banderas.rs   marcar_leido y marcar_favorito (lista blanca `BanderaPermitida`:
                                        solo \Seen y \Flagged; SELECT + UID STORE +/-FLAGS.SILENT).
                          Conexión IMAP a imap.gmail.com:993 con TLS (tokio-rustls + certificados raíz del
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
                            remitenteEmail, para, cc, messageId, references, replyTo, asunto, fecha,
                            textoPlano, html, adjuntos). EXAMINE, consulta RFC822.SIZE y si supera 25 MB
                            devuelve "Este correo es demasiado grande para mostrarlo todavía."; si no,
                            UID FETCH (INTERNALDATE BODY.PEEK[]) y analiza con mail-parser. Solo toma partes
                            reales Text/Html; si no hay ninguna devuelve textoPlano "(Este correo no tiene
                            contenido de texto.)". messageId se devuelve con <...> (mail-parser lo da sin
                            ángulos), references es el valor de la cabecera tal cual y replyTo solo emails;
                            cualquier ausencia queda en null o lista vacía. adjuntos = Vec<AdjuntoInfo>
                            (nombre, tipo, tamano) sin contenido. LOGOUT siempre. Los errores y logs nunca
                            incluyen estas cabeceras. Pruebas unitarias en `lectura.rs` (2).
                          - marcar_leido(cuenta_id, ruta_imap, uid, leido) y marcar_favorito(cuenta_id, ruta_imap,
                            uid, favorito) -> Result<(), String>. Son los únicos comandos que abren la
                            carpeta con SELECT (lectura/escritura) y hacen UID STORE con +FLAGS.SILENT o
                            -FLAGS.SILENT sobre \Seen o \Flagged; comprueban la respuesta consumiendo el flujo
                            (error si el servidor responde NO) y hacen LOGOUT siempre. Si Gmail rechaza el
                            cambio devuelven "Gmail no permitió el cambio.". No existe ningún comando para
                            borrar, mover, copiar, hacer EXPUNGE ni aceptar banderas arbitrarias.
                          - Los errores nunca incluyen remitentes, asuntos, contenido, adjuntos ni tokens; el
                            contenido de los correos es privado y no debe imprimirse ni registrarse en logs.
  src/correo_smtp.rs      Envío real por SMTP de Gmail con XOAUTH2 (backend listo; sin pantalla conectada):
                          comando enviar_correo(app, estado, tokens, cuenta_id, destinatarios,
                          ocultar_destinatarios, asunto, cuerpo, adjuntos, en_respuesta_a, referencias) ->
                          Result<(), String>. Los dos últimos son Option<String> (Tauri los trata como
                          opcionales; un envío normal sin ellos no cambia).
                          - Valida en Rust: 1–100 destinatarios, formato de email, sin duplicados normalizando
                            trim/minúsculas, asunto no vacío y rechazo de CR/LF en asunto, destinatarios y
                            nombres de adjuntos (anti-inyección de cabeceras). También valida la dirección de
                            la propia cuenta (`email_valido`) antes de construir el mensaje, con error genérico.
                          - Cabeceras de hilo estrictas: en_respuesta_a debe ser un Message-ID `<algo>` sin
                            espacios/CR/LF y máximo 255 caracteres; referencias son hasta 20 Message-ID
                            separados por un espacio (si llegan más se conserva el primero y los 19 últimos).
                            Cualquier valor inválido devuelve "Los datos de la respuesta no son válidos." y
                            no se envía nada. Con en_respuesta_a se escriben In-Reply-To y References (usando
                            los tipos `InReplyTo`/`References` de lettre); si no hay References se usa el
                            propio en_respuesta_a; sin ambos parámetros no se añade ninguna cabecera.
                          - `repartir_destinatarios` (función pura): con más de un destinatario y
                            ocultar_destinatarios=true, Para = la propia cuenta y Cco = el resto excluyendo la
                            cuenta comparada en minúsculas (no aparece a la vez en Para y Cco). Si la cuenta es
                            el único destinatario, queda solo en Para (sin Cco). Si no se oculta, todos en Para.
                          - Pruebas unitarias en `#[cfg(test)] mod pruebas` (28 pruebas en correo_smtp.rs;
                            total 30 con las 2 de lectura.rs; sin red, BD ni tokens; solo direcciones
                            inventadas `@ejemplo.com`) que cubren `email_valido`, `validar_destinatarios`,
                            `validar_asunto`, `repartir_destinatarios`, validación de Message-ID/References,
                            cabeceras In-Reply-To/References y cabeceras/sobre de `construir_mensaje`
                            (lettre quita la cabecera Bcc del mensaje y deja los destinatarios en el sobre).
                          - Adjuntos: cada ruta debe ser un archivo existente (no carpeta), total máximo 18 MB
                            (comprobado con metadatos y al leer), nombre tomado de file_name y errores sin
                            rutas ni nombres.
                          - TLS implícito verificado con lettre (smtp.gmail.com:465, relay = Tls::Wrapper,
                            rustls + webpki-roots, sin texto plano) y solo Mechanism::Xoauth2 con el access
                            token de google_auth::obtener_access_token (solo en memoria de Rust).
                          - Timeout total de 60 s (transporte y tokio::time::timeout) y un único envío sin
                            reintentos automáticos. No hace APPEND a IMAP (Gmail guarda la copia en Enviados).
                          - Errores genéricos en español sin direcciones, asuntos, cuerpos, nombres de
                            adjuntos ni tokens; 535/534 y invalid_grant usan exactamente "La sesión de Google
                            caducó. Elimina la cuenta y vuelve a conectarla.".
  icons/, build.rs        Iconos y script de build de Tauri.

docs/PROGRESO.md          Estado del proyecto: hecho, pendiente, decisiones, problemas y registro de sesiones.
```

Comandos de Rust registrados hoy en `generate_handler!`: `greet`, `agregar_contacto`, `listar_contactos`, `crear_grupo`, `listar_grupos`, `agregar_contacto_a_grupo`, `quitar_contacto_de_grupo`, `contactos_de_grupo`, `crear_plantilla`, `listar_plantillas`, `actualizar_plantilla`, `eliminar_plantilla`, `info_archivo`, `conectar_cuenta_gmail`, `listar_cuentas`, `eliminar_cuenta`, `listar_carpetas`, `estado_carpetas`, `listar_correos`, `obtener_correo`, `marcar_leido`, `marcar_favorito`, `enviar_correo`, `obtener_ajuste`, `guardar_ajuste`.

`agregar_contacto`/`listar_contactos` están en `db/contactos.rs`; los de grupos en `db/grupos.rs`; los de plantillas en `db/plantillas.rs`; `listar_cuentas`/`eliminar_cuenta` en `db/cuentas.rs`; `obtener_ajuste`/`guardar_ajuste` en `db/ajustes.rs`; `listar_carpetas` y `estado_carpetas` en `correo_imap/carpetas.rs`; `listar_correos` en `correo_imap/listado.rs`; `obtener_correo` en `correo_imap/lectura.rs`; `marcar_leido` y `marcar_favorito` en `correo_imap/banderas.rs`; `enviar_correo` en `correo_smtp.rs`. `correos_de_prueba` fue eliminado. **No existe ningún comando que devuelva un access token o un refresh token.**

Reglas de seguridad del visor de correo:

- **Lista blanca de banderas (`BanderaPermitida`)**: solo `\Seen` (`marcar_leido`) y `\Flagged` (`marcar_favorito`); los comandos reciben un `bool`, nunca una bandera desde el frontend. No hay comandos de borrar, mover, copiar ni `EXPUNGE`.
- **`SELECT` vs `EXAMINE`**: la lectura (`listar_correos`, `obtener_correo`, `listar_carpetas`, `estado_carpetas`) sigue con `EXAMINE`/`STATUS` y `BODY.PEEK`; solo `marcar_leido` y `marcar_favorito` abren con `SELECT` para hacer `UID STORE +FLAGS.SILENT`/`-FLAGS.SILENT`. Si Gmail rechaza, error `"Gmail no permitió el cambio."`.
- **Interfaz optimista**: App actualiza al instante `correos`/`correoSeleccionado` y el contador de no leídos; si falla, revierte solo el campo intentado identificando cuenta + carpeta + uid (el contador por su ruta si la cuenta no cambió) y muestra un aviso discreto. Tras favorito refresca contadores con `estado_carpetas` en segundo plano (incluye Destacados).
- **Nunca usar `v-html`** con contenido de correos. El HTML del correo siempre pasa por DOMPurify y se muestra en `<iframe sandbox="allow-same-origin">` (sin `allow-scripts`) con `srcdoc` que incluye CSP `default-src 'none'; img-src data:[ https:]; style-src 'unsafe-inline'`.
- **Imágenes remotas**: el ajuste `cargar_imagenes_remotas` vale `true` por defecto (si no existe en SQLite), de modo que la CSP permite `img-src data: https:` desde el inicio (nunca `http:`), sin aviso ni botón. Si el usuario lo desactiva, la CSP queda en `img-src data:` y, si el HTML tiene imágenes remotas, se muestra el aviso y el botón "Mostrar imágenes de este correo" (solo para ese correo). Riesgo asumido: con el ajuste activo se cargan píxeles de rastreo; por eso existe el interruptor en Ajustes > Privacidad.
- Los enlaces del iframe se interceptan y solo se abren con el plugin opener si son `http`, `https` o `mailto` (decisión aislada en `obtenerUrlEnlacePermitido`/`esEnlacePermitido` de `utils/correoHtml.ts`).
- La configuración de DOMPurify, la detección de imágenes remotas, la CSP, el `srcdoc` y la validación de protocolos viven en `src/utils/correoHtml.ts` con pruebas en `correoHtml.test.ts`. Comportamiento actual de una imagen `http://`: DOMPurify la conserva (la regex permite `http:`/`https:`), se detecta como remota y la CSP la bloquea siempre porque `img-src` nunca incluye `http:`.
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
- Tablas: `contactos` (id, nombre, email UNIQUE), `grupos` (id, nombre UNIQUE), `grupo_contactos` (grupo_id, contacto_id, PK compuesta, FKs con `ON DELETE CASCADE`), `plantillas` (id, nombre UNIQUE, asunto, cuerpo), `cuentas` (id, email UNIQUE, proveedor) y `ajustes` (clave TEXT PRIMARY KEY, valor TEXT NOT NULL). Los tokens de las cuentas no se guardan en SQLite. Las claves de `ajustes` solo pueden ser las de la lista fija de `db/ajustes.rs` (`cargar_imagenes_remotas` y `marcar_leido_al_abrir`, ambas `"true"`/`"false"`).
- La conexión se comparte como estado de Tauri: `app.manage(EstadoDb(Mutex::new(conexion)))` y los comandos la reciben con `State<'_, EstadoDb>`.

## Comandos útiles

Desde la raíz del proyecto:

- `npm run tauri dev` — lanza la app en desarrollo (Vite + Tauri).
- `npm run build` — `vue-tsc --noEmit && vite build` (comprueba tipos y compila el frontend).
- `npm test` — `vitest run` (pruebas unitarias de funciones puras del frontend; `utils/marcadores.test.ts`, `utils/borrador.test.ts`, `utils/redactar.test.ts`, `utils/correoHtml.test.ts` y `utils/respuestasHtml.test.ts` —estos dos con `// @vitest-environment jsdom`—, `utils/correos.test.ts`, `utils/carpetas.test.ts` y `utils/respuestas.test.ts`).
- `cargo check` — comprobación de Rust; ejecutarlo dentro de `src-tauri/` o con `--manifest-path src-tauri/Cargo.toml`.
- `cargo test` — pruebas unitarias de Rust; ejecutarlo dentro de `src-tauri/` o con `cargo test --manifest-path src-tauri/Cargo.toml`. Las pruebas de `correo_smtp` no usan red, tokens ni la base de datos real (direcciones inventadas `@ejemplo.com`).

## Convenciones del proyecto

- Componentes Vue con `<script setup lang="ts">` y TypeScript; tipos compartidos en `src/types.ts`.
- Datos hacia abajo por **props** y eventos hacia arriba por **emits** (`defineProps`, `defineEmits`). Las vistas de contactos, grupos, plantillas y cuentas hablan directamente con Rust; `App.vue` coordina la vista activa, los correos y las cuentas. Las cuentas se cargan una sola vez en `App.vue` (`listar_cuentas`) y se pasan por props a `VistaCuentas` y `VistaRedactar`; `VistaCuentas` avisa con `cuentasCambiadas` tras agregar o eliminar para que el padre recargue.
- Para pantallas con estados excluyentes, usar **un solo ref de estado** (p. ej. `vistaActual: Vista`, `modo: "ninguno" | "ver" | "editar"`, `modoCorreos: "lista" | "leyendo"` o `estadoPlantilla: "rellenando" | "aplicada"`) en vez de varios booleanos.
- El diseño general es una barra lateral fija (220px) y un área principal (`grid-template-columns: 220px 1fr`). Las vistas ocupan `grid-column: 2 / -1`; la de correos alterna lista o visor, nunca los dos visibles.
- Los comandos que pueden fallar devuelven `Result<T, String>` con mensajes claros en español; el frontend los llama con `invoke` dentro de `try/catch` y muestra `String(e)` en pantalla.
- Los ajustes usan las claves y valores de una lista fija validada en Rust (`validar_clave_ajuste`/`validar_valor_ajuste`); el frontend no decide qué claves son válidas.
- Structs de Rust que se envían a Vue llevan `#[derive(Serialize)]`. Si tienen campos compuestos, usar `#[serde(rename_all = "camelCase")]` (como `Grupo.total_contactos` → `totalContactos`); las interfaces de `types.ts` deben coincidir.
- Todo comando nuevo debe importarse y registrarse en `tauri::generate_handler![...]` en `src-tauri/src/lib.rs`.
- Texto literal con llaves dobles en templates (por ejemplo `{{ campo }}` como ejemplo visible) siempre con `v-pre` en ese elemento; si es un atributo, mover el texto al `<script>` y enlazarlo con `:prop`. No dejar `{{ }}` literales sin protección dentro de texto de template.
- `templates` de plantillas: se guardan como texto plano con variables `{{nombre}}`; en Redactar, `extraerVariables`, `variablesSinValor` y `reemplazarVariables` de `src/utils/marcadores.ts` construyen el formulario y sustituyen las variables al pulsar "Aplicar valores" (con `estadoPlantilla` `"rellenando"` | `"aplicada"`). `llavesInvalidas` impide guardar plantillas con llaves vacías, sin cerrar o anidadas, y Enviar rechaza cualquier `{{` o `}}` que quede en los campos finales.
- Componentes presentacionales: reciben datos por props y avisan por emits; no guardan estado que deba sobrevivir al borrador ni llaman a invoke("enviar_correo"). El padre conserva el estado dentro de KeepAlive y la lógica de envío.
- Lógica con estado de `App.vue` en `src/composables/`: `useAjustes`, `useAvisoError`, `useBandeja` y `useAccionesCorreo`. Si un composable depende de otro se le pasa por parámetro (por ejemplo `useAccionesCorreo` recibe refs y funciones de `useBandeja`/`useAvisoError`) para evitar acoplamiento circular; `App.vue` solo compone, conecta props/emits y conserva template y estilos. Las funciones puras de la bandeja viven en `utils/correos.ts` con pruebas.
- La interfaz está en español y los comentarios del código son breves y en español.
- Las carpetas de Gmail se muestran con nombres amigables según su `tipo` (orden fijo `utils/carpetas.ts`) y las etiquetas con su `nombreVisible`; para comandos se usa siempre `rutaImap` (nombre IMAP original, UTF-7 modificado sin decodificar).
- Frontend: dependencias nuevas `dompurify` (limpieza de HTML de correos) y `@tauri-apps/plugin-opener` (`openUrl` para enlaces externos); `vitest` y `jsdom` como dependencias de desarrollo (`jsdom` se usa solo en `utils/correoHtml.test.ts` y `utils/respuestasHtml.test.ts` con `// @vitest-environment jsdom`; sin @vue/test-utils). El HTML de correos nunca se inserta con `v-html`; solo se usa el atributo `srcdoc` del iframe con HTML ya saneado y el texto plano se muestra como texto en `<pre>`.
- El envío valida el asunto y el cuerpo FINALES (los campos editables que se mandan), no el texto base de la plantilla: así también detecta variables sin rellenar o llaves que el usuario dejó o volvió a escribir a mano.

## Reglas para el asistente

- El usuario está **aprendiendo Tauri y Rust**: explica en español qué hace cada cambio y por qué, sin dar por sabidos conceptos de Tauri, Rust o Vue.
- Escribe **comentarios breves en español** en el código nuevo.
- Trabaja en **pasos pequeños** y verificables; no adelantes funcionalidades que no se pidieron.
- **No hagas commit ni push sin que el usuario lo pida.** Si lo pide, explica antes qué hace cada comando de Git y muestra `git status`.
- **Nunca subas `gestormail.db` ni credenciales** (tokens, contraseñas, secretos OAuth) al repositorio. La BD y `google_client.json` viven en `app_data_dir`; los refresh tokens van al almacén seguro del sistema. No leas ni muestres el contenido de `google_client.json` en el chat.
- Antes de dar una tarea por terminada, verifica con `npm run build` si tocaste el frontend y con `cargo check` si tocaste Rust (o ambos si tocaste los dos). No inventes archivos, comandos ni funciones que no existan en el código.

## Al terminar cada tarea

Actualiza **`docs/PROGRESO.md`**: mueve lo completado a "Hecho", ajusta "Pendiente", añade decisiones o problemas nuevos si aparecieron y agrega una entrada breve con la fecha en el registro de sesiones. Si cambia algo relevante de la estructura o las convenciones, actualiza también este `AGENTS.md`.
