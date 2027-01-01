//! Inglés y español. `tr` acepta el texto en cualquiera de los dos; `{}` marca la parte variable.
use std::sync::atomic::{AtomicBool, Ordering};

pub static ENGLISH: AtomicBool = AtomicBool::new(false);

const TEXTS: &str = "Confirm|Confirmar
Harmony|Armonía
Save SWF|Guardar SWF
Manual mode|Modo manual
Saved|Guardado en
More options|Más opciones
Only shapes that change|Solo las que cambian
1. Change colours  2. Untick what should stay  3. Save|1. Cambia los colores  2. Desmarca lo que no quieras tocar  3. Guarda
Tone|Tono
Copy row|Copiar fila
Paste row|Pegar fila
Paste style|Pegar estilo
Complementary|Complementario
Analogous|Análogo
Triad|Tríada
Warmer|Más cálido
Cooler|Más frío
Contrast +|Contraste +
Contrast −|Contraste −
Favourites|Favoritos
Eyedropper|Cuentagotas
Recent|Recientes
Batch recolor|Recolorear en lote
Customize|Personalizar
Titles|Títulos
Background (PNG)|Fondo (PNG)
Font file|Archivo de fuente
No effects|Sin efectos
Fast export|Exportación rápida
Cancel|Cancelar
Target|Destino
Replace color|Reemplazar color
Install palette|Instalar paleta
Update Color Values|Actualizar colores
Installed|Instalados
Palette|Paleta
Install|Instalar
Settings|Ajustes
Instalado|Instalado
Remove|Quitar
Restore backup|Restaurar copia
Reset build|Reiniciar build
GameBanana build|Build para GameBanana
This slot already has a color and will be replaced|Este espacio ya tiene un color y se reemplazará
Double click to rename|Doble clic para renombrar
Tab {}|Pestaña {}
Type|Tipo
Name|Nombre
Save as type|Guardar como tipo
Presets|Preajustes
Game Schemes|Colores del juego
Org Colors|Colores Org
Generate|Generar
Randomise|Aleatorio
Auto Shade|Sombrear
Gradient|Degradado
Shading|Sombreado
Colour blindness|Daltonismo
Protanopia|Protanopia
Deuteranopia|Deuteranopia
Tritanopia|Tritanopia
Achromatopsia|Acromatopsia
Apply to|Aplicar a
Selected|Selección
Row|Fila
All|Todo
Adjust|Ajustar
Show sprite|Ver sprite
Hue −|Tono −
Hue +|Tono +
Bright −|Brillo −
Bright +|Brillo +
Grey|Gris
Invert|Invertir
Tint|Teñir
Swap|Intercambiar
Rows|Filas
Cells|Celdas
Color|Color
Dash|Dash
Gravity Cancel|Cancelar gravedad
Last Jump|Último salto
Hair|Pelo
Body1|Cuerpo 1
Body2|Cuerpo 2
Special|Especial
Cloth|Tela
Weapon|Arma
Very Light|Muy claro
Light|Claro
Base|Base
Dark|Oscuro
Very Dark|Muy oscuro
Accent|Acento
Lock row|Bloquear fila
Undo|Deshacer
Redo|Rehacer
Right click: delete|Clic derecho: borrar
Paste|Pegar
Import file|Importar archivo
Share|Compartir
Copy AZ1|Copiar AZ1
Copy XML|Copiar XML
Save XML|Guardar XML
Save .wcolor|Guardar .wcolor
Image|Imagen
Open|Abrir
PreRenders|PreRenders
Save PNG|Guardar PNG
Copy PNG|Copiar PNG
Add PreRender|Añadir PreRender
Recoloured to Palette|Paleta desde recoloreado
Import template|Importar plantilla
Mark skin|Marcar piel
Export ZIP|Exportar ZIP
Export SWF|Exportar SWF
SWF colours|Colores del SWF
ZIP colours|Colores del ZIP
Save SVG|Guardar SVG
Clear marks|Borrar marcas
Clear|Limpiar
Zoom|Zoom
Fit|Ajustar
Outline|Contorno
Play|Reproducir
Pause|Pausar
Drop a PNG or SVG here|Arrastra aquí un PNG o SVG
Delete|Borrar
No PreRenders yet|Sin PreRenders todavía
Appearance|Apariencia
Animations|Animaciones
Font|Tipografía
Preview|Vista previa
Shift + click to animate several|Shift + clic para animar varios
Clear selection|Quitar selección
Search|Buscar
Select all|Marcar todos
Select none|Desmarcar todos
Text|Texto
Reset|Restablecer
Background image|Imagen de fondo
Light mode|Modo claro
Dark mode|Modo oscuro
Build deleted|Build borrado
Build ready: {}|Build listo: {}
Open the sprite first|Abre primero el sprite
Different size|Tamaño distinto
Done|Listo
AZ1 code copied|Código AZ1 copiado
Colours copied|Colores copiados
Installation cancelled|Instalación cancelada
The installation stopped before finishing|La instalación se interrumpió sin terminar
Restored|Restaurado
The game already had a SWF without colours; the old backup was not restored|El juego ya tenía un SWF sin colores; no se restauró la copia vieja
No backup found|No hay copia de seguridad
Show original|Ver original
GitHub is busy, try again later|GitHub está ocupado, inténtalo más tarde
Could not connect to GitHub|No se pudo conectar con GitHub
Always on top|Siempre visible
Feel lost? Check the tutorial|¿Te perdiste? Mira el tutorial
Export GIF|Exportar GIF
No colours to update|No hay colores que actualizar
Not installed|No está instalado
The game is modified and there is no clean backup; verify the files in Steam|El juego está modificado y no hay copia limpia; verifica los archivos en Steam
The backup also has colours; verify the files in Steam|La copia también tiene colores; verifica los archivos en Steam
Could not write to the game folder: {}|No pude escribir en la carpeta del juego: {}
The main menu lacks the expected class (did the game change?)|El mainmenu no tiene la clase esperada (¿cambió el juego?)
The generated SWF failed verification|El SWF generado no pasó la verificación
SpriteType saved: {}|SpriteType guardado: {}
Type a name|Escribe un nombre
No ZIP is open|No hay ZIP abierto
The ZIP has no SVG|El ZIP no tiene SVG
The ZIP is too large|El ZIP es demasiado grande
{} new PreRenders|{} PreRenders nuevos
{} downloads failed|Fallaron {} descargas
Version {} ready: restart the app|Versión {} lista: reinicia la app
Could not update: {}|No pude actualizar: {}
Use SVG or PNG|Usa SVG o PNG
The file is too large|El archivo es demasiado grande
Only AZ1 or wcolor is accepted|Solo se acepta AZ1 o wcolor
Invalid AZ1 code|Código AZ1 inválido
Invalid link|Enlace inválido
Incomplete pcode|Pcode incompleto
Missing {}|Falta {}";

pub fn tr(s: &str) -> String {
    let english = ENGLISH.load(Ordering::Relaxed);
    let pairs = || TEXTS.lines().filter_map(|l| l.split_once('|'));
    let pick = |en: &'static str, es: &'static str| if english { en } else { es };
    // primero los textos exactos, después los que tienen parte variable
    if let Some((en, es)) = pairs().find(|p| p.0 == s || p.1 == s) { return pick(en, es).to_string(); }
    for (en, es) in pairs() {
        for from in [en, es] {
            let Some((a, b)) = from.split_once("{}") else { continue };
            if let Some(mid) = s.strip_prefix(a).and_then(|r| r.strip_suffix(b)) { return pick(en, es).replace("{}", mid); }
        }
    }
    s.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn translates_both_ways() {
        assert_eq!(tr("Save PNG"), "Guardar PNG");
        assert_eq!(tr("Build listo: C:/x"), "Build listo: C:/x");
        assert_eq!(tr("3 new PreRenders"), "3 PreRenders nuevos");
        assert_eq!(tr("otra cosa"), "otra cosa");
    }
}
