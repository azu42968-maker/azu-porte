# Azu Modification: interface guide


## Download

- [Windows](https://github.com/azu42968-maker/azu-porte/releases/latest/download/azu-native.exe)
- [Linux](https://github.com/azu42968-maker/azu-porte/releases/latest/download/azu-native)

On Linux, make it executable: `chmod +x azu-native`.

[Español](README.md) · [Slides](docs/Azu-Modification-Guide.pptx)

## The interface

<img src="docs/img/en/general.png" alt="The interface" width="800">

- Left: Color, Share, Install, Settings. Centre: grid. Right: sprite.
- **+**: New tab with another palette; double-click renames it.
- **×**: Closes the current tab.
- **Light mode**: Switches between light and dark.
- **Customize**: Changes the look of the app.
- **Donate**: Opens the PayPal link.
- **Autosave**: Tabs, palettes and locked rows come back on reopening (not the history or the sprite).

## Scope and picker

<img src="docs/img/en/color.png" alt="Scope and picker" width="340">

- **Selected**: Tools change only the chosen cells.
- **Row**: They change only the chosen row.
- **All**: They change the whole palette except locked rows (default).
- **H / S / B / Hex**: Hue, saturation, brightness or code of the chosen cell. Also edits locked rows.

## Adjust and generate

<img src="docs/img/en/herramientas.png" alt="Adjust and generate" width="340">

- **Hue − / Hue +**: Rotate the hue.
- **Bright − / Bright +**: Darken or lighten.
- **Sat − / Sat +**: Remove or add saturation.
- **Grey**: Turns colours grey.
- **Invert**: Inverts the colours.
- **Tint**: Applies the hue of the colour box next to it.
- **Randomise**: Creates random colours.
- **Auto Shade**: Builds the shades from Base (in Row, from the chosen cell).
- **Shading**: Strength of brightness, saturation, random and shading.
- **Gradient**: Pick two cells in a row; fills the ones between.

## More tools

<img src="docs/img/en/herramientas.png" alt="More tools" width="340">

- **Game Schemes / Org Colors**: Load a preset palette.
- **Colour blindness**: Corrects colours for the chosen type of colour blindness.
- **Rows / Cells**: Click two cells to swap their rows or just the cells.
- **Copy row**: Copies the chosen row.
- **Paste row**: Appears after copying; pastes the same colours.
- **Paste style**: Appears after copying; copies the shading and keeps each row's hue.

## Harmony, tone and favourites

<img src="docs/img/en/herramientas.png" alt="Harmony, tone and favourites" width="340">

- **Complementary**: With All: Special gets the opposite colour, the rest the chosen cell's.
- **Analogous**: Spreads colours next to the chosen one.
- **Triad**: Spreads three evenly spaced colours.
- **Warmer / Cooler**: Redder or bluer.
- **Contrast + / Contrast −**: Raises or lowers the light/dark difference.
- **Favourites +**: Saves the colour; click applies it, right-click removes it.
- **Eyedropper**: Opens a PNG or SVG; click it to pick a colour.

## The grid

<img src="docs/img/en/cuadricula.png" alt="The grid" width="340">

- Click a row name: locks or unlocks it.
- Picks several cells (Ctrl + click).
- Double-click a cell: fills the row (Shift for metallic).
- Drag a cell to move it.
- **Undo / Redo**: Undo or redo.
- Thumbnails: click to go back, right-click to delete.

## Share

<img src="docs/img/en/compartir.png" alt="Share" width="340">

- **Paste**: Loads the AZ1 or wcolor code in the box.
- **Import file**: Opens a .wcolor or .txt.
- **Share**: Copies your palette's AZ1 code.
- **Copy XML / Save XML**: Copies or saves the XML.
- **Save .wcolor**: Saves a .wcolor file.
- **Image**: Saves a picture of the palette.

## Install

<img src="docs/img/en/instalar.png" alt="Install" width="340">

- **Target**: Choose which game colour slot to use.
- **Install palette**: Installs the tab's palette (reads Replace color if the slot is used).
- **Update Color Values**: Re-applies your installed colours; asks to confirm.
- **Installed**: Lists, searches and removes installed colours.
- **Restore backup**: Brings back the backup of the game files.
- **GameBanana build**: Builds the files in a separate folder; Reset build deletes it.

## Sprites

<img src="docs/img/en/sprite.png" alt="Sprites" width="340">

- **Open**: Opens PNG, SVG, ZIP or SWF. Shows a waiting indicator while it works.
- **PreRenders / Add PreRender**: Sprite gallery; add your own PNG.
- **Copy PNG / Recent**: Copies the view; reopens files.
- **Batch recolor**: Recolours several SWFs into a folder without overwriting. Shows a waiting indicator while it works.
- **Fast export**: Opens SWFs to mark shapes and export them.
- **Clear**: Closes the sprite.
- **Show original**: Switches between the original colours and yours.
- **Export GIF**: Shown for animations; saves the GIF to Downloads.
- **Save as type**: Saves the palette as your own type (Type menu).

## With a SWF or ZIP, and Settings

<img src="docs/img/en/ajustes.png" alt="With a SWF or ZIP, and Settings" width="340">

- **Save SWF**: Open a SWF (its colours load if needed), change colours, untick what should stay and save to Downloads.
- **Only shapes that change**: Hides the shapes that don't change.
- **More options**: Holds the next three options and the SWF colours.
- **Changed SVG / Original SVG**: SWF: exports changed shapes, or the originals.
- **Inject into SWF**: Writes changes into another SWF, first saving a copy (.bak, .bak2…) without overwriting earlier ones.
- **SWF colours / ZIP colours**: Loads the file's colours into the grid.
- **Change folder / Auto-detect**: Settings: choose or find the Brawlhalla folder.
- **Open SpriteTypes / Open GameBanana**: Open those folders.
- **Unlock**: Developer mode code.

## Shortcuts and extras

- **Space (hold)**: Shows the palette from before the last change, without editing the current one.
- **Feel lost? Check the tutorial**: At the top; opens this guide.
- **Ctrl + Z / Ctrl + Y**: Undo and redo.
- **Arrows / IJKL**: Move between cells.
- **H / S / B**: Raise hue, saturation and brightness; with Shift they lower them.
- **G / N**: Grey and invert.
- **1 / 2 / 3**: Apply to selection, row or all.
- **Ctrl + C / Ctrl + V**: Copies or pastes the Hex code of the chosen cell.
- **Ctrl + O / Ctrl + P**: Open a file / PreRenders.
- **Ctrl + T / Ctrl + W / Ctrl + Tab**: New tab, close and next.
- **O**: Show original.
- **Highlight and pick**: Click a cell to highlight it on the sprite; click the sprite to pick its colour.
- **Sprite window**: Zoom, Fit and Outline; Show sprite opens it again.
- **Animations**: Choose the frame and FPS, and play it.
- **Language**: Español or English, at the top.
- **Customize**: Text and background colours, background image, font, no effects and reset.
- **Developer mode**: Adds the Default target and the Team colors panel.
