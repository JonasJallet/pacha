// Ce qui diffère entre les deux moteurs JavaScript des essais : gjs (celui de GNOME,
// où tourne l'extension) et node (un second moteur, pour prouver que le noyau ne
// doit rien à celui de GNOME). Le noyau partagé doit passer les mêmes essais sur
// les deux ; seuls la lecture d'un fichier, la liste
// d'un dossier, l'affichage d'une ligne, le code de sortie et le rappel différé
// changent. Tout ce qui dépend de l'hôte dans les essais du noyau est ici : c'est
// le seul fichier à compléter pour les jouer sur un troisième moteur.
//
// Le troisième moteur existe : l'interpréteur embarqué dans le programme natif
// (QuickJS). Il a son propre fichier, env.embedded.js, que son lanceur
// (natif/lib/tests/noyau.rs) charge à la place de celui-ci : QuickJS ne sait pas
// réimporter un module qui dépend d'un module à « await » de premier niveau, ce
// que ce fichier-ci est forcément (imports conditionnels de node ou de gjs).
export const isNode = typeof process !== 'undefined' && Boolean(process.versions?.node);

let host;
if (isNode) {
    const fs = await import('node:fs');
    const path = await import('node:path');
    const {fileURLToPath, pathToFileURL} = await import('node:url');
    host = {
        engine: `node ${process.versions.node}`,
        args: process.argv.slice(2),
        folderOf: url => path.dirname(fileURLToPath(url)),
        readText: file => fs.readFileSync(file, 'utf8'),
        list: folder => fs.readdirSync(folder),
        toUrl: file => pathToFileURL(file).href,
        out: line => console.log(line),
        exit: code => process.exit(code),
    };
} else {
    const {default: GLib} = await import('gi://GLib');
    const {default: Gio} = await import('gi://Gio');
    const {default: System} = await import('system');
    host = {
        engine: `gjs ${String(System.version).replace(/^(\d)(\d\d)(\d\d)$/, (all, a, b, c) => `${a}.${Number(b)}.${Number(c)}`)}`,
        args: [...ARGV],
        folderOf: url => GLib.path_get_dirname(GLib.filename_from_uri(url)[0]),
        readText: file => new TextDecoder().decode(GLib.file_get_contents(file)[1]),
        list: folder => {
            const names = [];
            const listing = Gio.File.new_for_path(folder).enumerate_children('standard::name', Gio.FileQueryInfoFlags.NONE, null);
            for (let info = listing.next_file(null); info; info = listing.next_file(null))
                names.push(info.get_name());
            return names;
        },
        toUrl: file => GLib.filename_to_uri(file, null),
        out: line => print(line),
        exit: code => System.exit(code),
    };
}

/** Nom et version du moteur JavaScript en cours. */
export const engineName = host.engine;
/** Arguments passés au lanceur (le filtre de noms d'essais). */
export const args = host.args;
export const out = host.out;
export const exit = host.exit;
export const toUrl = host.toUrl;
export const list = host.list;

/** Rappelle `callback` au prochain tour de la boucle, une fois toutes les promesses en attente vidées. */
export function defer(callback) {
    setTimeout(callback, 0);
}

/** Dossier du module dont on passe `import.meta.url`. */
export function folderOf(metaUrl) {
    return host.folderOf(metaUrl);
}

/** Lit un fichier texte désigné par rapport au module appelant. */
export function readText(metaUrl, relative) {
    return host.readText(`${host.folderOf(metaUrl)}/${relative}`);
}
