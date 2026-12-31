# Azu Modification: guía de la interfaz


## Descargar

- [Windows](https://github.com/azu42968-maker/azu-porte/releases/latest/download/azu-native.exe)
- [Linux](https://github.com/azu42968-maker/azu-porte/releases/latest/download/azu-native)

En Linux, da permiso de ejecución: `chmod +x azu-native`.

[English](README.en.md) · [Presentación](docs/Guia-Azu-Modification.pptx)

## La interfaz

<img src="docs/img/general.png" alt="La interfaz" width="800">

- Izquierda: Color, Compartir, Instalar y Ajustes. Centro: cuadrícula. Derecha: sprite.
- **+**: Crea una pestaña con otra paleta; doble clic la renombra.
- **×**: Cierra la pestaña actual.
- **Modo claro**: Cambia entre claro y oscuro.
- **Personalizar**: Cambia el aspecto de la app.
- **Donate**: Abre el enlace de PayPal.
- **Autoguardado**: Al reabrir vuelven las pestañas, paletas y filas bloqueadas (no el historial ni el sprite).

## Alcance y selector

<img src="docs/img/color.png" alt="Alcance y selector" width="340">

- **Selección**: Las herramientas cambian solo las celdas elegidas.
- **Fila**: Cambian solo la fila elegida.
- **Todo**: Cambian toda la paleta salvo filas bloqueadas (por defecto).
- **H / S / B / Hex**: Tono, saturación, brillo o código de la celda elegida. También cambia filas bloqueadas.

## Ajustar y generar

<img src="docs/img/herramientas.png" alt="Ajustar y generar" width="340">

- **Tono − / Tono +**: Giran el tono.
- **Brillo − / Brillo +**: Oscurecen o aclaran.
- **Sat − / Sat +**: Quitan o añaden intensidad.
- **Gris**: Pasa los colores a gris.
- **Invertir**: Invierte los colores.
- **Teñir**: Aplica el tono del cuadro de color contiguo.
- **Aleatorio**: Crea colores al azar.
- **Sombrear**: Genera las sombras a partir de Base (en Fila, de la celda elegida).
- **Sombreado**: Fuerza de brillo, saturación, aleatorio y sombreado.
- **Degradado**: Elige dos celdas de una fila y rellena las intermedias.

## Más herramientas

<img src="docs/img/herramientas.png" alt="Más herramientas" width="340">

- **Colores del juego / Colores Org**: Cargan una paleta predefinida.
- **Daltonismo**: Corrige los colores según el tipo de daltonismo elegido.
- **Filas / Celdas**: Haz clic en dos celdas para intercambiar sus filas o solo las celdas.
- **Copiar fila**: Copia la fila elegida.
- **Pegar fila**: Aparece tras copiar; pega los mismos colores.
- **Pegar estilo**: Aparece tras copiar; copia el sombreado y conserva el tono de cada fila.

## Armonía, tono y favoritos

<img src="docs/img/herramientas.png" alt="Armonía, tono y favoritos" width="340">

- **Complementario**: Con Todo: Especial toma el color opuesto y el resto el de la celda elegida.
- **Análogo**: Reparte colores vecinos al elegido.
- **Tríada**: Reparte tres colores equidistantes.
- **Más cálido / Más frío**: Más rojizo o más azulado.
- **Contraste + / Contraste −**: Sube o baja la diferencia entre claros y oscuros.
- **Favoritos +**: Guarda el color; clic lo aplica y clic derecho lo borra.
- **Cuentagotas**: Abre un PNG o SVG; haz clic en él para tomar un color.

## La cuadrícula

<img src="docs/img/cuadricula.png" alt="La cuadrícula" width="340">

- Clic en el nombre de una fila: la bloquea o desbloquea.
- **Ctrl + clic**: Elige varias celdas.
- Doble clic en una celda: rellena la fila (con Shift, metálico).
- Arrastra una celda para moverla.
- **Deshacer / Rehacer**: Deshace o rehace.
- Miniaturas: clic vuelve a ese paso, clic derecho lo borra.

## Compartir

<img src="docs/img/compartir.png" alt="Compartir" width="340">

- **Pegar**: Carga el código AZ1 o wcolor escrito en la caja.
- **Importar archivo**: Abre un .wcolor o .txt.
- **Compartir**: Copia el código AZ1 de tu paleta.
- **Copiar XML / Guardar XML**: Copia o guarda el XML.
- **Guardar .wcolor**: Guarda un archivo .wcolor.
- **Imagen**: Guarda una imagen de la paleta.

## Instalar

<img src="docs/img/instalar.png" alt="Instalar" width="340">

- **Destino**: Elige qué color del juego vas a ocupar.
- **Instalar paleta**: Instala la paleta de la pestaña (dice «Reemplazar color» si el hueco está ocupado).
- **Actualizar colores**: Vuelve a aplicar tus colores instalados; pide confirmar.
- **Instalados**: Lista, busca y quita colores instalados.
- **Restaurar copia**: Recupera la copia de los archivos del juego.
- **Build para GameBanana**: Genera los archivos en una carpeta aparte; «Reset build» la borra.

## Sprites

<img src="docs/img/sprite.png" alt="Sprites" width="340">

- **Abrir**: Abre PNG, SVG, ZIP o SWF (PNG y SVG también se arrastran). Mientras trabaja muestra un indicador de espera.
- **PreRenders / Añadir PreRender**: Galería de sprites; añade tu PNG.
- **Copiar PNG / Recientes**: Copia la vista; reabre archivos.
- **Recolorear en lote**: Recolorea varios SWF a una carpeta sin sobrescribir. Mientras trabaja muestra un indicador de espera.
- **Exportación rápida**: Abre SWF para marcar shapes y exportarlas.
- **Limpiar**: Cierra el sprite.
- **Ver original**: Alterna entre los colores originales y los tuyos.
- **Exportar GIF**: Aparece con animaciones; guarda el GIF en Descargas.
- **Guardar como tipo**: Guarda la paleta como tipo propio (menú Tipo).

## Con un SWF o ZIP, y Ajustes

<img src="docs/img/ajustes.png" alt="Con un SWF o ZIP, y Ajustes" width="340">

- **Guardar SWF**: Abre un SWF (carga sus colores si hace falta), cambia los colores, desmarca lo que no quieras y guarda en Descargas.
- **Solo las que cambian**: Oculta las shapes que no cambian.
- **Más opciones**: Contiene las tres opciones siguientes y los colores del SWF.
- **Changed SVG / Original SVG**: SWF: exporta las shapes que cambian, o las originales.
- **Inject into SWF**: Escribe los cambios en otro SWF y guarda una copia antes (.bak, .bak2…) sin sobrescribir las anteriores.
- **Colores del SWF / Colores del ZIP**: Carga los colores del archivo en la cuadrícula.
- **Change folder / Auto-detect**: Ajustes: elige o busca la carpeta de Brawlhalla.
- **Abrir SpriteTypes / Abrir GameBanana**: Abren esas carpetas.
- **Unlock**: Código del modo desarrollador.

## Atajos y extras

- **Espacio (mantener)**: Muestra la paleta de antes del último cambio, sin modificar la actual.
- **¿Te perdiste? Mira el tutorial**: Arriba; abre esta guía.
- **Ctrl + Z / Ctrl + Y**: Deshacer y rehacer.
- **Flechas / IJKL**: Cambian de celda.
- **H / S / B**: Suben tono, saturación y brillo; con Shift los bajan.
- **G / N**: Gris e invertir.
- **1 / 2 / 3**: Aplicar a selección, fila o todo.
- **Ctrl + C / Ctrl + V**: Copia o pega el código Hex de la celda elegida.
- **Ctrl + O / Ctrl + P**: Abrir archivo / PreRenders.
- **Ctrl + T / Ctrl + W / Ctrl + Tab**: Nueva pestaña, cerrar y siguiente.
- **O**: Ver original.
- **Resaltado y selección**: Clic en una celda la resalta en el sprite; clic en el sprite elige su color.
- **Ventana del sprite**: Zoom, Ajustar y Contorno; Ver sprite la vuelve a abrir.
- **Animaciones**: Elige el cuadro, los FPS y reprodúcela.
- **Idioma**: Español o English, arriba.
- **Personalizar**: Colores de texto y fondo, imagen de fondo, fuente, sin efectos y restablecer.
- **Modo desarrollador**: Añade el destino Default y el panel de Team colors.
