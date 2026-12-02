// Rend un SVG en PNG : gjs -m render.js entree.svg sortie.png LARGEUR [couleur_de_fond]
// Avec une couleur de fond (ex. 35,60,110), le dessin est posé sur un fond uni : pratique pour juger le contour.
import GdkPixbuf from 'gi://GdkPixbuf';
const [source, target, width, background] = ARGV;
const drawing = GdkPixbuf.Pixbuf.new_from_file_at_scale(source, Number(width), -1, true);
if (background) {
    const [r, g, b] = background.split(',').map(Number);
    const canvas = GdkPixbuf.Pixbuf.new(GdkPixbuf.Colorspace.RGB, true, 8, drawing.get_width(), drawing.get_height());
    canvas.fill(((r << 24) | (g << 16) | (b << 8) | 0xff) >>> 0);
    drawing.composite(canvas, 0, 0, drawing.get_width(), drawing.get_height(), 0, 0, 1, 1, GdkPixbuf.InterpType.BILINEAR, 255);
    canvas.savev(target, 'png', [], []);
} else {
    drawing.savev(target, 'png', [], []);
}
print(`${target} : ${drawing.get_width()}x${drawing.get_height()}`);
