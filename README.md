# Gestormail

Cliente de correo de escritorio para **unificar varias cuentas** (Gmail, Microsoft, Yahoo) en una sola aplicación, con **plantillas de correo con marcadores** `{{campo}}` y **contactos organizados en grupos**.

Está construido con **Tauri 2**, **Vue 3**, **TypeScript** y **Rust**, con una base de datos local **SQLite** para los datos propios de la app (contactos, grupos, plantillas y, más adelante, cuentas configuradas). Los correos no se copian a esa base: la idea es leer y modificar directamente los buzones reales de cada proveedor.

> **Estado: en desarrollo.** Todavía no se conecta a cuentas reales ni envía correos. La interfaz funciona con correos y cuentas de ejemplo.

## Qué hay hecho

- Interfaz con barra lateral fija y bandeja estilo Gmail: la lista de correos o el visor ocupan todo el ancho (una sola vista a la vez), con vuelta a la lista sin perder la posición.
- **Contactos** guardados en SQLite (agregar y listar, con aviso si el email ya existe).
- **Grupos de contactos** con relación muchos a muchos: crear grupos, añadir/quitar contactos y ver cuántos tiene cada grupo.
- **Plantillas de correo** con CRUD completo, marcadores `{{campo}}` y una sección para probar cómo se rellenan.
- **Pantalla de redactar**: cuenta de origen, destinatarios en chips (contacto, grupo o email a mano), aplicación de plantillas, contador en vivo de destinatarios únicos, selección de adjuntos con el diálogo del sistema (solo se guardan las rutas y se muestra su tamaño) y un resumen de envío simulado.
- **Conexión de una cuenta de Gmail** con OAuth 2.0 para aplicaciones de escritorio (PKCE, `state`, callback local en `127.0.0.1`); el refresh token se guarda en el almacén de credenciales del sistema y el access token solo vive en memoria.
- **Listado de carpetas reales de Gmail por IMAP con XOAUTH2** (prueba inicial en la vista de cuentas).
- **Carpetas reales de Gmail en la barra lateral** con contadores de no leídos, y **bandeja paginada** de 50 en 50 con las cabeceras de los correos de la carpeta activa (remitente, asunto, fecha, leído, favorito), en modo solo lectura, más **visor de contenido** con HTML saneado en un iframe aislado y adjuntos listados sin descarga.
- **Marcar leído y favorito** reflejado en Gmail (estrella en la lista, botones en el visor y ajuste para marcar como leído al abrir).
- **Ajustes**: las imágenes remotas se cargan por defecto y se pueden desactivar para bloquearlas y mostrarlas correo por correo (los píxeles de rastreo pueden delatar la apertura); también se puede desactivar el marcado automático como leído al abrir.
- Documentación interna del proyecto en [`AGENTS.md`](AGENTS.md) y [`docs/PROGRESO.md`](docs/PROGRESO.md).

## Funciones planeadas

- Descargar adjuntos, mostrar imágenes incrustadas `cid:` y SMTP para Gmail usando la cuenta ya conectada.
- Marcar como leído y gestionar favoritos reflejados en el buzón.
- Envío real de correos, incluidos los adjuntos seleccionados (limpiando el formulario solo tras un envío correcto).
- Soporte para Microsoft y Yahoo.
- Publicar ejecutable e instalador en GitHub Releases.

## Ejecutar en desarrollo

Requisitos: Node.js, Rust y los [requisitos de Tauri 2](https://tauri.app/start/prerequisites/) para tu sistema. SQLite no hace falta instalarlo aparte: `rusqlite` lo compila dentro de la app.

```bash
npm install
npm run tauri dev
```

Otros comandos útiles:

```bash
npm run build     # comprueba tipos de TypeScript y compila el frontend
cargo check       # dentro de src-tauri/, comprueba el backend Rust
```

La base de datos local se crea sola al arrancar la app en la carpeta de datos de la aplicación (en Windows: `%APPDATA%\com.ian.gestormail\gestormail.db`) y no forma parte del repositorio.

## Descargas

**Aún no hay ningún ejecutable ni instalador publicado.** Cuando exista, se publicará en la sección de *Releases* de este repositorio.
