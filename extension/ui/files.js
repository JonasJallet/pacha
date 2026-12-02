// Accès aux fichiers pour l'extension : asynchrones et bornés, pour ne jamais
// retenir le programme qui dessine le bureau. Aucune fonction d'ici n'attend le disque.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

const PRIORITY = GLib.PRIORITY_DEFAULT;
const decoder = new TextDecoder();
const encoder = new TextEncoder();

function isMissing(error) {
    return error instanceof GLib.Error &&
        (error.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.NOT_FOUND) ||
         error.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.NOT_DIRECTORY));
}

const CHUNK = 8192;

function closeQuietly(stream) {
    stream.close_async(PRIORITY, null, (closing, closed) => {
        try {
            closing.close_finish(closed);
        } catch {
            // Sans conséquence : la lecture a déjà rendu son résultat.
        }
    });
}

/**
 * Lit au plus `max` octets d'un fichier, comme texte. Rend null si le fichier n'existe pas.
 * La lecture se fait par petits morceaux : la mémoire réservée suit la taille
 * réelle du fichier, pas le plafond. Un fichier plus long est simplement coupé.
 */
export async function readBounded(path, max, cancellable = null) {
    const bytes = await readBytes(path, max, cancellable);
    return bytes === null ? null : decoder.decode(bytes);
}

/** Lit au plus `max` octets d'un fichier (Uint8Array). Rend null si le fichier n'existe pas. */
export function readBytes(path, max, cancellable = null) {
    return new Promise((resolve, reject) => {
        const file = Gio.File.new_for_path(path);
        file.read_async(PRIORITY, cancellable, (source, opened) => {
            let stream;
            try {
                stream = source.read_finish(opened);
            } catch (error) {
                if (isMissing(error))
                    resolve(null);
                else
                    reject(error);
                return;
            }
            const parts = [];
            let total = 0;
            const next = () => {
                const wanted = Math.min(CHUNK, max - total);
                stream.read_bytes_async(wanted, PRIORITY, cancellable, (input, read) => {
                    let part;
                    try {
                        part = input.read_bytes_finish(read).toArray();
                    } catch (error) {
                        closeQuietly(stream);
                        reject(error);
                        return;
                    }
                    parts.push(part);
                    total += part.length;
                    // Une lecture plus courte que demandé marque la fin du fichier.
                    if (part.length === wanted && total < max) {
                        next();
                        return;
                    }
                    closeQuietly(stream);
                    let whole = parts[0];
                    if (parts.length > 1) {
                        whole = new Uint8Array(total);
                        let offset = 0;
                        for (const piece of parts) {
                            whole.set(piece, offset);
                            offset += piece.length;
                        }
                    }
                    resolve(whole);
                });
            };
            next();
        });
    });
}

/** Lit un petit fichier JSON. Rend null s'il est absent ou illisible. */
export async function readJson(path, max, cancellable = null) {
    const text = await readBounded(path, max, cancellable);
    if (text === null)
        return null;
    try {
        return JSON.parse(text);
    } catch {
        return null;
    }
}

/** Écrit (remplace) un fichier texte. */
export function writeText(path, text, cancellable = null) {
    return new Promise((resolve, reject) => {
        const file = Gio.File.new_for_path(path);
        file.replace_contents_bytes_async(new GLib.Bytes(encoder.encode(text)), null, false,
            Gio.FileCreateFlags.REPLACE_DESTINATION, cancellable, (source, result) => {
                try {
                    source.replace_contents_finish(result);
                    resolve();
                } catch (error) {
                    reject(error);
                }
            });
    });
}

/** Supprime un fichier ; son absence n'est pas une erreur. */
export function remove(path) {
    return new Promise((resolve, reject) => {
        Gio.File.new_for_path(path).delete_async(PRIORITY, null, (source, result) => {
            try {
                source.delete_finish(result);
                resolve();
            } catch (error) {
                if (isMissing(error))
                    resolve();
                else
                    reject(error);
            }
        });
    });
}

/** Liste un dossier : [{name, mtime, size}] (mtime en millisecondes, size en octets). Dossier absent : liste vide. */
export function list(path, cancellable = null) {
    return new Promise((resolve, reject) => {
        const folder = Gio.File.new_for_path(path);
        const attributes = 'standard::name,standard::size,time::modified,time::modified-usec';
        folder.enumerate_children_async(attributes, Gio.FileQueryInfoFlags.NONE, PRIORITY, cancellable, (source, started) => {
            let listing;
            try {
                listing = source.enumerate_children_finish(started);
            } catch (error) {
                if (isMissing(error))
                    resolve([]);
                else
                    reject(error);
                return;
            }
            const entries = [];
            const close = () => listing.close_async(PRIORITY, null, (closing, closed) => {
                try {
                    closing.close_finish(closed);
                } catch {
                    // Sans conséquence : la liste est déjà complète.
                }
            });
            const more = () => listing.next_files_async(64, PRIORITY, cancellable, (lister, got) => {
                let infos;
                try {
                    infos = lister.next_files_finish(got);
                } catch (error) {
                    close();
                    reject(error);
                    return;
                }
                if (infos.length === 0) {
                    close();
                    resolve(entries);
                    return;
                }
                for (const info of infos) {
                    const seconds = info.get_attribute_uint64('time::modified');
                    const micros = info.get_attribute_uint32('time::modified-usec');
                    entries.push({name: info.get_name(), mtime: seconds * 1000 + Math.floor(micros / 1000), size: info.get_size()});
                }
                more();
            });
            more();
        });
    });
}

/** Dit ce qu'est un chemin : 'folder', 'file', ou null s'il n'existe pas. */
export function kind(path, cancellable = null) {
    return new Promise((resolve, reject) => {
        Gio.File.new_for_path(path).query_info_async('standard::type', Gio.FileQueryInfoFlags.NONE,
            PRIORITY, cancellable, (source, result) => {
                try {
                    const type = source.query_info_finish(result).get_file_type();
                    resolve(type === Gio.FileType.DIRECTORY ? 'folder' : 'file');
                } catch (error) {
                    if (isMissing(error))
                        resolve(null);
                    else
                        reject(error);
                }
            });
    });
}

function makeFolder(path) {
    return new Promise((resolve, reject) => {
        Gio.File.new_for_path(path).make_directory_async(PRIORITY, null, (source, result) => {
            try {
                source.make_directory_finish(result);
                resolve();
            } catch (error) {
                reject(error);
            }
        });
    });
}

/** Crée un dossier et, au besoin, ses parents. Un dossier déjà là n'est pas une erreur. */
export async function ensureFolder(path, depth = 0) {
    try {
        await makeFolder(path);
    } catch (error) {
        if (!(error instanceof GLib.Error))
            throw error;
        if (error.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.EXISTS))
            return;
        const parent = GLib.path_get_dirname(path);
        if (!error.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.NOT_FOUND) || depth > 8 || parent === path)
            throw error;
        await ensureFolder(parent, depth + 1);
        await ensureFolder(path, depth + 9);
    }
}
