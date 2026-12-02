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

export const engineName = host.engine;
export const args = host.args;
export const out = host.out;
export const exit = host.exit;
export const toUrl = host.toUrl;
export const list = host.list;

export function defer(callback) {
    setTimeout(callback, 0);
}

export function folderOf(metaUrl) {
    return host.folderOf(metaUrl);
}

export function readText(metaUrl, relative) {
    return host.readText(`${host.folderOf(metaUrl)}/${relative}`);
}
