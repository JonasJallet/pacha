const host = globalThis.__chatMemeTestHost;

export const isNode = false;
export const engineName = host.engine;
export const args = host.args ?? [];
export const out = line => host.out(line);
export const exit = code => host.exit(code);
export const toUrl = file => file;
export const list = folder => host.list(folder);

export function defer(callback) {
    host.defer(callback);
}

export function folderOf(metaUrl) {
    return metaUrl.slice(0, Math.max(0, metaUrl.lastIndexOf('/')));
}

export function readText(metaUrl, relative) {
    return host.readText(`${folderOf(metaUrl)}/${relative}`);
}
