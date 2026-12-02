// Le même contrat que env.js, pour l'interpréteur embarqué dans le programme natif
// (QuickJS). Son lanceur (natif/lib/tests/noyau.rs) fournit les quelques fonctions
// d'hôte sous le nom __chatMemeTestHost et charge ce fichier à la place de env.js.
// Aucun « await » de premier niveau ici : voir l'en-tête de env.js.
const host = globalThis.__chatMemeTestHost;

export const isNode = false;
export const engineName = host.engine;
export const args = host.args ?? [];
export const out = line => host.out(line);
export const exit = code => host.exit(code);
export const toUrl = file => file;
export const list = folder => host.list(folder);

/** Rappelle `callback` au prochain tour de la boucle, une fois toutes les promesses en attente vidées. */
export function defer(callback) {
    host.defer(callback);
}

/** Dossier du module dont on passe `import.meta.url`. */
export function folderOf(metaUrl) {
    return metaUrl.slice(0, Math.max(0, metaUrl.lastIndexOf('/')));
}

/** Lit un fichier texte désigné par rapport au module appelant. */
export function readText(metaUrl, relative) {
    return host.readText(`${folderOf(metaUrl)}/${relative}`);
}
