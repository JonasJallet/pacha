// Banc de test minimal : aucune dépendance, tourne avec gjs comme avec node.
import {args, engineName, exit, folderOf, list, out, toUrl} from './env.js';

const tests = [];

export function test(name, fn) {
    tests.push({name, fn});
}

function show(value) {
    return typeof value === 'string' ? JSON.stringify(value) : JSON.stringify(value) ?? String(value);
}

export const assert = {
    ok(value, message = '') {
        if (!value)
            throw new Error(`attendu vrai${message ? ` : ${message}` : ''}`);
    },
    equal(actual, expected, message = '') {
        if (actual !== expected)
            throw new Error(`${message ? `${message} : ` : ''}obtenu ${show(actual)}, attendu ${show(expected)}`);
    },
    deepEqual(actual, expected, message = '') {
        if (JSON.stringify(actual) !== JSON.stringify(expected))
            throw new Error(`${message ? `${message} : ` : ''}obtenu ${show(actual)}, attendu ${show(expected)}`);
    },
    match(text, pattern, message = '') {
        if (!pattern.test(String(text)))
            throw new Error(`${message ? `${message} : ` : ''}${show(text)} ne correspond pas à ${pattern}`);
    },
};

export async function runAll() {
    let failed = 0;
    for (const {name, fn} of tests) {
        try {
            await fn();
        } catch (error) {
            failed++;
            out(`ÉCHEC  ${name}\n       ${error.message}`);
        }
    }
    out(`${tests.length - failed}/${tests.length} tests réussis (${engineName})`);
    return failed;
}

/**
 * Charge tous les fichiers *.test.js du dossier du lanceur (dont on passe
 * `import.meta.url`), les joue, et sort avec le code 1 au moindre échec. Le
 * premier argument de la ligne de commande filtre les fichiers par leur nom.
 */
export async function runFolder(metaUrl) {
    const here = folderOf(metaUrl);
    const filter = args[0] ?? '';
    let broken = 0;
    for (const name of list(here).filter(file => file.endsWith('.test.js') && file.includes(filter)).sort()) {
        try {
            await import(toUrl(`${here}/${name}`));
        } catch (error) {
            broken++;
            out(`ÉCHEC  chargement de ${name}\n       ${error.message}`);
        }
    }
    const failed = await runAll();
    exit(failed + broken > 0 ? 1 : 0);
}
