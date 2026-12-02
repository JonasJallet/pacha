// Les fichiers de langue (data/langues/<code>.json) : mêmes clés que le français, la
// langue source, et dans chaque texte les mêmes {variables} que son homologue français.
import {assert, test} from './harness.js';
import {readText} from './env.js';

const CODES = ['fr', 'en', 'ja'];

function load(code) {
    return JSON.parse(readText(import.meta.url, `../../data/langues/${code}.json`));
}

/** Les {variables} d'un texte, triées. */
function variables(text) {
    return [...text.matchAll(/\{(\w+)\}/g)].map(match => match[1]).sort().join(',');
}

/** Les écarts entre `source` (français) et `other`, chemin par chemin. */
function differences(source, other, path = '') {
    const found = [];
    if (typeof source === 'string') {
        if (typeof other !== 'string' || other.trim() === '')
            found.push(`${path} : texte attendu`);
        else if (variables(source) !== variables(other))
            found.push(`${path} : variables {${variables(other)}} au lieu de {${variables(source)}}`);
        return found;
    }
    if (Array.isArray(source)) {
        if (!Array.isArray(other) || other.length === 0)
            return [`${path} : liste non vide attendue`];
        // Les variantes d'une phrase n'ont pas à être aussi nombreuses : chacune garde les variables de la première.
        const reference = source.find(item => typeof item === 'string') ?? '';
        other.forEach((item, index) => found.push(...differences(reference, item, `${path}[${index}]`)));
        return found;
    }
    if (source === null || typeof source !== 'object')
        return found;
    if (other === null || typeof other !== 'object' || Array.isArray(other))
        return [`${path} : objet attendu`];
    for (const key of Object.keys(source)) {
        if (!(key in other))
            found.push(`${path}.${key} : absente`);
        else
            found.push(...differences(source[key], other[key], `${path}.${key}`));
    }
    for (const key of Object.keys(other)) {
        if (!(key in source))
            found.push(`${path}.${key} : en trop`);
    }
    return found;
}

test('chaque langue a un fichier, avec son nom écrit dans la langue même', () => {
    const names = CODES.map(code => load(code).language);
    assert.deepEqual(names, ['Français', 'English', '日本語']);
});

test('le français a les trois parties : phrases, format, ui', () => {
    const french = load('fr');
    for (const part of ['phrases', 'format', 'ui'])
        assert.ok(french[part] && typeof french[part] === 'object', part);
    for (const tone of ['labels', 'reasons', 'poli', 'sobre', 'buttons'])
        assert.ok(french.phrases[tone], `phrases.${tone}`);
    assert.equal(french.phrases.buttons.hookup, 'Brancher');
});

for (const code of CODES.filter(code => code !== 'fr')) {
    test(`${code} : mêmes clés et mêmes {variables} que le français`, () => {
        const found = differences(load('fr'), load(code));
        // Le nom de la langue diffère forcément.
        assert.deepEqual(found.filter(line => !line.startsWith('.language')), []);
    });
}

test('les guillemets sont une paire de textes', () => {
    for (const code of CODES) {
        const quote = load(code).format.quote;
        assert.ok(Array.isArray(quote) && quote.length === 2 && quote.every(part => typeof part === 'string'), code);
    }
});
