import {assert, test} from './harness.js';
import {folderOf, list, readText} from './env.js';

const HOST_GLOBALS = [
    'console', 'print', 'printerr', 'imports', 'ARGV', 'process', 'require', 'Buffer',
    'setTimeout', 'setInterval', 'setImmediate', 'clearTimeout', 'clearInterval', 'queueMicrotask',
    'Intl', 'TextDecoder', 'TextEncoder', 'structuredClone', 'URL', 'URLSearchParams',
    'performance', 'fetch', 'navigator', 'window', 'document', 'globalThis',
    'AbortController', 'AbortSignal', 'crypto', 'atob', 'btoa',
];
const HOST_METHODS = [/\.toLocale\w*String\s*\(/, /\.localeCompare\s*\(/];
const RELATIVE_MODULE = /^\.\/[A-Za-z0-9_-]+\.js$/;

function blank(text) {
    return text.replace(/[^\n]/g, ' ');
}

function findImpurities(source) {
    const found = [];
    const blockless = source.replace(/\/\*[\s\S]*?\*\//g, blank);
    const lineAt = index => blockless.slice(0, index).split('\n').length;
    const imports = [
        /(^|\n)([ \t]*(?:import|export)\b[^;'"]*?\bfrom\s*['"])([^'"]+)['"]/g,
        /(^|\n)([ \t]*import\s*['"])([^'"]+)['"]/g,
    ];
    for (const pattern of imports) {
        for (const match of blockless.matchAll(pattern)) {
            if (!RELATIVE_MODULE.test(match[3]))
                found.push({line: lineAt(match.index + match[1].length + match[2].length), what: `import of ${match[3]}`});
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
            found.push({line, what: 'dynamic import()'});
        if (/(?<![\w$.])import\.meta\b/.test(text))
            found.push({line, what: 'import.meta'});
    });
    return found.sort((a, b) => a.line - b.line).map(({line, what}) => `line ${line}: ${what}`);
}

test('purity: the check spots host functions', () => {
    assert.deepEqual(findImpurities('console.log("x");'), ['line 1: console']);
    assert.deepEqual(findImpurities('const a = 1;\nsetTimeout(() => {}, 5);'), ['line 2: setTimeout']);
    assert.deepEqual(findImpurities('print(`${x}`);'), ['line 1: print']);
    assert.deepEqual(findImpurities('const text = new TextDecoder().decode(bytes);'), ['line 1: TextDecoder']);
    assert.deepEqual(findImpurities('return structuredClone(value);'), ['line 1: structuredClone']);
    assert.deepEqual(findImpurities('if (process.env.X) {}'), ['line 1: process']);
    assert.deepEqual(findImpurities('new Intl.DateTimeFormat("fr")'), ['line 1: Intl']);
    assert.deepEqual(findImpurities('return date.toLocaleTimeString("fr");'), ['line 1: .toLocaleTimeString']);
    assert.deepEqual(findImpurities('return n.toLocaleString();'), ['line 1: .toLocaleString']);
    assert.deepEqual(findImpurities('names.sort((a, b) => a.localeCompare(b));'), ['line 1: .localeCompare']);
    assert.deepEqual(findImpurities('globalThis.x = 1;'), ['line 1: globalThis']);
});

test('purity: the check spots imports that leave the core', () => {
    assert.deepEqual(findImpurities('import GLib from \'gi://GLib\';'), ['line 1: import of gi://GLib']);
    assert.deepEqual(findImpurities('import * as fs from "node:fs";'), ['line 1: import of node:fs']);
    assert.deepEqual(findImpurities('import {CatView} from \'../ui/cat.js\';'), ['line 1: import of ../ui/cat.js']);
    assert.deepEqual(findImpurities('export {a} from \'std\';'), ['line 1: import of std']);
    assert.deepEqual(findImpurities('import \'os\';'), ['line 1: import of os']);
    assert.deepEqual(findImpurities('const a = 1;\nimport {\n    b,\n} from \'resource:///org/x.js\';'), ['line 4: import of resource:///org/x.js']);
    assert.deepEqual(findImpurities('const module = await import(\'./text.js\');'), ['line 1: dynamic import()']);
    assert.deepEqual(findImpurities('const here = import.meta.url;'), ['line 1: import.meta']);
});

test('purity: the check lets pure code through', () => {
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

test('purity: no core file uses a host function or leaves the core', () => {
    const core = `${folderOf(import.meta.url)}/../../core`;
    const files = list(core).filter(name => name.endsWith('.js')).sort();
    for (const expected of ['conductor.js', 'engine.js', 'reader.js', 'scheduler.js', 'settings.js', 'text.js'])
        assert.ok(files.includes(expected), `${expected} must be checked`);
    const found = [];
    for (const name of files) {
        for (const finding of findImpurities(readText(import.meta.url, `../../core/${name}`)))
            found.push(`core/${name}, ${finding}`);
    }
    assert.deepEqual(found, []);
});

test('purity: the core folder holds only modules', () => {
    const core = `${folderOf(import.meta.url)}/../../core`;
    assert.deepEqual(list(core).filter(name => !name.endsWith('.js')), []);
});
