---
title: "Notas de versión de Moonpool y cambios recientes"
description: "Consulta qué ha cambiado en las últimas versiones de Moonpool, los requisitos para ejecutarlo y dónde encontrar las notas de versión completas en GitHub."
---

Las notas completas de cada versión están en la
[página de Releases](https://github.com/kjustinkeener/Moonpool/releases) del proyecto. Esta ayuda se
distribuye dentro de Moonpool, así que siempre describe la versión que usas. Moonpool se actualiza solo;
consulta [Actualización](/es/data/updating/).

## 0.3.32

- Corregido: la esquina guardada podía olvidarse si la ventana se movía con un botón del ratón o la tecla Windows pulsados, por ejemplo con Win+D. Ahora solo la cambian arrastrar, redimensionar o Win+flechas.

## 0.3.31

- La ventana se ajusta a los bordes de la pantalla mientras la arrastras, recuerda el borde o la esquina donde la dejas y vuelve allí tras reiniciar o cambiar de tamaño. Queda siempre dentro de la pantalla.
- Corregido: mostrar la ventana desde la bandeja podía llevarla al centro y perder la posición guardada.

## 0.3.30

- Corregido: tras actualizar o instalar, las apps iniciadas por Moonpool podían heredar su carpeta de datos de WebView2, y las apps WebView2 no arrancaban.

## 0.3.29

- Iniciar Moonpool al iniciar sesión: ajuste global y una pestaña Inicio por app con retraso.
- Keep running: política de reinicio (nunca, en fallo, siempre) con retraso y límite, y comprobaciones de estado que reinician una app bloqueada.
- Run when: programa una app cada N minutos o a ciertas horas; opcionalmente recupera una ejecución perdida.
- Notificaciones de escritorio ante un fallo, una comprobación fallida o un reinicio abandonado.
- Una pestaña Historial por app registra inicios, paradas, salidas, reinicios y eventos de estado, y se conserva al reiniciar.
- El panel de edición ahora tiene pestañas y búsqueda.
- Nuevo ajuste: líneas de desplazamiento del terminal (10.000 por defecto).
- El servidor MCP puede leer el historial y editar apps; list_apps muestra el estado de reinicio y salud.

## 0.3.28

- apps.json ahora lista cada app dentro de su grupo. Los archivos antiguos se convierten automáticamente y el original se conserva como apps.json.pre-groups.
- Arrastra el encabezado de un grupo en la barra lateral para reordenar los grupos. Alt+Arriba y Alt+Abajo hacen lo mismo con el teclado.
- Los grupos pueden estar vacíos. Usa Nuevo grupo en el menú de la barra lateral y Eliminar grupo en uno vacío.

## 0.3.27

- El botón de cierre de la tarjeta de agradecimiento ahora se muestra como una x sencilla.

## 0.3.26

- El aviso de actualización ahora aparece arriba en la barra lateral y la tarjeta de la estrella espera a que desaparezca. La tarjeta de la estrella aparece tras 10 minutos de uso desde el inicio, contando solo el tiempo con la ventana visible.
- La tarjeta de agradecimiento de la estrella tiene un botón para cerrarla.

## 0.3.23

- El mensaje de la tarjeta de la estrella ahora es más brillante y fácil de leer.

## 0.3.22

- **Temas Star Supporter.** Una pequeña tarjeta pide una vez una estrella en GitHub. Cuando indiques que la diste, se desbloquean nueve temas Star Supporter nuevos en el explorador de temas.
- Se quitó el botón del lápiz de la fila. Renombrar, Establecer icono y el resto están en el menú contextual, que ahora tiene iconos.

## 0.3.21

- **Estado más rápido.** Los iconos de las apps cambian en cuanto una app se inicia o se detiene, detener una app web ya no espera alrededor de un segundo y las comprobaciones de estado ya no se ralentizan por cada app web detenida.
- El botón de iniciar, detener o reiniciar que pulsaste parpadea hasta que termina la acción.

## 0.3.20

- **Actualizaciones e instalaciones más seguras.** Actualizar y desinstalar solo actúan sobre la copia instalada, una actualización fallida se revierte y, si hay una versión más nueva instalada, se ofrece abrirla en lugar de sobrescribirla.
- Acerca de ahora indica por qué falló una comprobación de actualizaciones o una instalación.

## 0.3.19

- **Reinstalar funciona aunque se esté ejecutando un servidor MCP de Moonpool.**
- El acceso directo se crea en tu escritorio real, también si OneDrive lo ha movido, y un acceso
  directo que no se puede crear ya no detiene la instalación.

## 0.3.18

- **La actualización ya no falla con "Acceso denegado"** mientras sigue en ejecución un
  servidor MCP de Moonpool iniciado antes de la actualización anterior.

## 0.3.17

- **Ayuda en 14 idiomas.** La ayuda se abre en el idioma de Moonpool: inglés, alemán, español,
  francés, italiano, neerlandés, polaco, portugués de Brasil, ruso, turco, japonés, coreano y
  chino simplificado y tradicional.
- **Nuevas guías y páginas de soporte** sobre servidores de desarrollo, puertos, inicio al
  iniciar sesión, agentes MCP, scripts de Python y mensajes de error habituales.
- **`mcpProcessName`.** Un patrón comodín para el nombre de proceso del servidor MCP de una app,
  para servidores que se ejecutan con otro nombre. Consulta [mcpProcessName](/es/apps/fields/#mcpprocessname).
- **macOS ya no es compatible.** No hay compilaciones para macOS. Windows y Linux no cambian.

## 0.3.16

- **Varios Moonpool a la vez.** El Moonpool instalado y cualquier número de copias portables pueden
  ejecutarse en paralelo, una por carpeta, cada una con sus propias apps, su icono en la bandeja y su
  canal de control. Consulta [Modo portable](/es/data/portable-mode/#varias-copias-a-la-vez).
- **Explorador de temas.** 68 temas, cada uno con una vista previa en sus propios colores. Consulta
  [Temas, idioma y transparencia](/es/using/themes-and-language/).
- **Ejemplos ejecutables.** Un `apps.json` nuevo contiene apps de ejemplo que se ejecutan tal cual.
  Los paneles de ejemplo ahora están en una carpeta `dashboards/examples` propiedad de la app, que se
  actualiza con Moonpool. Consulta [Paneles de ejemplo](/es/getting-started/example-dashboards/).
- **Se muestran los errores de apps.json.** Un aviso sobre la barra lateral muestra el error, y un
  Recargar fallido conserva la última lista que se cargó. Consulta
  [Cuando apps.json tiene un error](/es/using/hub-window/#cuando-appsjson-tiene-un-error).
- **Canal de control en Linux**, mediante un socket Unix, además del verbo `list`. Consulta
  [Verbos de control](/es/automation/control-verbs/).
- Acerca de y el editor de apps siguen en vivo los cambios de tema e idioma. La opción de menú
  **Instalar Moonpool…** está oculta fuera de Windows.

## 0.3.15

- Una app reiniciada conserva su salida anterior, con un separador «reiniciada» con fecha. Consulta
  [Pestañas de terminal](/es/using/terminal-tabs/#reiniciar).
- Cada app tiene su propia carpeta `cli-output`, de modo que la poda de registros nunca toca los
  registros de otra app.
- `killMode` y `stopCommand` están en el editor de apps. Consulta
  [Detener y reiniciar](/es/apps/stop-and-restart/).
- Las apps iniciadas ya no heredan el perfil de WebView2 de Moonpool.

## 0.3.14

- Los registros de sesión se pueden conservar entre sesiones, con un límite de tamaño por app. Consulta
  [Registros](/es/data/logs/).
- Botones Abrir y Copiar para las carpetas de registros en Ajustes.
- Correcciones en la barra de título de la ventana de Ayuda.

## Requisitos

- Windows 10 u 11 con WebView2 (consulta [Windows](/es/platforms/windows/)).
- Linux con WebKitGTK 4.1 y una biblioteca AppIndicator (consulta [Linux](/es/platforms/linux/)).
