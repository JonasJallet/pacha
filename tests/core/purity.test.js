// Le noyau (core/) doit rester de l'ECMAScript pur : il est chargé tel quel par
// gjs, par node et par un interpréteur embarqué (QuickJS) qui n'offre aucune
// fonction d'hôte. Cet essai relit le code du noyau et refuse toute fonction
// d'hôte et tout import qui en sortirait.
import {assert, test} from './harness.js';
import {folderOf, list, readText} from './env.js';

// Ce qu'un hôte ajoute au langage, et que QuickJS nu n'a pas (ou pas pareil).
const HOST_GLOBALS = [
    'console', 'print', 'printerr', 'imports', 'ARGV', 'process', 'require', 'Buffer',
    'setTimeout', 'setInterval', 'setImmediate', 'clearTimeout', 'clearInterval', 'queueMicrotask',
    'Intl', 'TextDecoder', 'TextEncoder', 'structuredClone', 'URL', 'URLSearchParams',
    'performance', 'fetch', 'navigator', 'window', 'document', 'globalThis',
    'AbortController', 'AbortSignal', 'crypto', 'atob', 'btoa',
];
// Méthodes dont le résultat dépend des données de langue de l'hôte.
const HOST_METHODS = [/\.toLocale\w*String\s*\(/, /\.localeCompare\s*\(/];
const RELATIVE_MODULE = /^\.\/[A-Za-z0-9_-]+\.js$/;

/** Remplace par des espaces, en gardant les numéros de ligne. */
function blank(text) {
    return text.replace(/[^\n]/g, ' ');
}

/** Rend la liste des écarts trouvés dans un fichier du noyau : ['ligne 12 : console', …]. */
function findImpurities(source) {
    const found = [];
    // Les imports se lisent avant de retirer les commentaires de fin de ligne : un nom
    // de module comme « gi://GLib » contient lui-même deux barres obliques.
    const blockless = source.replace(/\/\*[\s\S]*?\*\//g, blank);
    const lineAt = index => blockless.slice(0, index).split('\n').length;
    const imports = [
        /(^|\n)([ \t]*(?:import|export)\b[^;'"]*?\bfrom\s*['"])([^'"]+)['"]/g,
        /(^|\n)([ \t]*import\s*['"])([^'"]+)['"]/g,
    ];
    for (const pattern of imports) {
        for (const match of blockless.matchAll(pattern)) {
            if (!RELATIVE_MODULE.test(match[3]))
                found.push({line: lineAt(match.index + match[1].length + match[2].length), what: `import de ${match[3]}`});
        }
    }
    blockless.replace(/\/\/[^\n]*/g, blank).split('\n').forEach((text, index) => {
        const line = index + 1;
        for (const name of HOST_GLOBALS) {
            if (new RegExp(`(?<![\\w$.])${name}(?![\\w$])`).test(text))
                found.push({line, what: name});
        }
        for (const method of HOST_METHODS) {
            const match = method.exec(text);
            if (match)
                found.push({line, what: match[0].replace(/[\s(]+$/, '')});
        }
        if (/(?<![\w$.])import\s*\(/.test(text))
            found.push({line, what: 'import() dynamique'});
        if (/(?<![\w$.])import\.meta\b/.test(text))
            found.push({line, what: 'import.meta'});
    });
    return found.sort((a, b) => a.line - b.line).map(({line, what}) => `ligne ${line} : ${what}`);
}

test('pureté : le contrôle repère les fonctions d\'hôte', () => {
    assert.deepEqual(findImpurities('console.log("x");'), ['ligne 1 : console']);
    assert.deepEqual(findImpurities('const a = 1;\nsetTimeout(() => {}, 5);'), ['ligne 2 : setTimeout']);
    assert.deepEqual(findImpurities('print(`${x}`);'), ['ligne 1 : print']);
    assert.deepEqual(findImpurities('const text = new TextDecoder().decode(bytes);'), ['ligne 1 : TextDecoder']);
    assert.deepEqual(findImpurities('return structuredClone(value);'), ['ligne 1 : structuredClone']);
    assert.deepEqual(findImpurities('if (process.env.X) {}'), ['ligne 1 : process']);
    assert.deepEqual(findImpurities('new Intl.DateTimeFormat("fr")'), ['ligne 1 : Intl']);
    assert.deepEqual(findImpurities('return date.toLocaleTimeString("fr");'), ['ligne 1 : .toLocaleTimeString']);
    assert.deepEqual(findImpurities('return n.toLocaleString();'), ['ligne 1 : .toLocaleString']);
    assert.deepEqual(findImpurities('names.sort((a, b) => a.localeCompare(b));'), ['ligne 1 : .localeCompare']);
    assert.deepEqual(findImpurities('globalThis.x = 1;'), ['ligne 1 : globalThis']);
});

test('pureté : le contrôle repère les imports qui sortent du noyau', () => {
    assert.deepEqual(findImpurities('import GLib from \'gi://GLib\';'), ['ligne 1 : import de gi://GLib']);
    assert.deepEqual(findImpurities('import * as fs from "node:fs";'), ['ligne 1 : import de node:fs']);
    assert.deepEqual(findImpurities('import {CatView} from \'../ui/cat.js\';'), ['ligne 1 : import de ../ui/cat.js']);
    assert.deepEqual(findImpurities('export {a} from \'std\';'), ['ligne 1 : import de std']);
    assert.deepEqual(findImpurities('import \'os\';'), ['ligne 1 : import de os']);
    assert.deepEqual(findImpurities('const a = 1;\nimport {\n    b,\n} from \'resource:///org/x.js\';'), ['ligne 4 : import de resource:///org/x.js']);
    assert.deepEqual(findImpurities('const module = await import(\'./text.js\');'), ['ligne 1 : import() dynamique']);
    assert.deepEqual(findImpurities('const here = import.meta.url;'), ['ligne 1 : import.meta']);
});

test('pureté : le contrôle laisse passer le code pur', () => {
    assert.deepEqual(findImpurities('import {oneLine} from \'./text.js\';\nexport {a} from \'./a.js\';'), []);
    assert.deepEqual(findImpurities('import {\n    a,\n    b,\n} from \'./text.js\';'), []);
    assert.deepEqual(findImpurities('// import GLib from \'gi://GLib\';\n/*\nimport x from \'std\';\n*/'), []);
    assert.deepEqual(findImpurities('export const letters = Array.from(\'abc\'); export function from() {}'), []);
    assert.deepEqual(findImpurities('// console.log(x)\n/* setTimeout(\n print() */ const a = 1;'), []);
    assert.deepEqual(findImpurities('this._platform.log(text); platform.print(); view.console = 1;'), []);
    assert.deepEqual(findImpurities('this.processInfo(pid); const checkProcess = 1; blueprint(); reprint();'), []);
    assert.deepEqual(findImpurities('const date = new Date(epochMs); JSON.parse(text); Math.max(1, 2); Promise.resolve();'), []);
    assert.deepEqual(findImpurities('const urlOf = 1; const myURL2 = 2; performanceOf();'), []);
});

test('pureté : aucun fichier du noyau n\'utilise de fonction d\'hôte ni ne sort du noyau', () => {
    const core = `${folderOf(import.meta.url)}/../../core`;
    const files = list(core).filter(name => name.endsWith('.js')).sort();
    for (const expected of ['conductor.js', 'engine.js', 'reader.js', 'scheduler.js', 'settings.js', 'text.js'])
        assert.ok(files.includes(expected), `${expected} doit être contrôlé`);
    const found = [];
    for (const name of files) {
        for (const finding of findImpurities(readText(import.meta.url, `../../core/${name}`)))
            found.push(`core/${name}, ${finding}`);
    }
    assert.deepEqual(found, []);
});

test('pureté : le dossier du noyau ne contient que des modules', () => {
    const core = `${folderOf(import.meta.url)}/../../core`;
    assert.deepEqual(list(core).filter(name => !name.endsWith('.js')), []);
});
