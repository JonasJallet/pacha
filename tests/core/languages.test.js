import {assert, test} from './harness.js';
import {readText} from './env.js';

const CODES = ['fr', 'en', 'ja'];

function load(code) {
    return JSON.parse(readText(import.meta.url, `../../data/languages/${code}.json`));
}

function variables(text) {
    return [...text.matchAll(/\{(\w+)\}/g)].map(match => match[1]).sort().join(',');
}

function differences(source, other, path = '') {
    const found = [];
    if (typeof source === 'string') {
        if (typeof other !== 'string' || other.trim() === '')
            found.push(`${path}: text expected`);
        else if (variables(source) !== variables(other))
            found.push(`${path}: variables {${variables(other)}} instead of {${variables(source)}}`);
        return found;
    }
    if (Array.isArray(source)) {
        if (!Array.isArray(other) || other.length === 0)
            return [`${path}: non-empty list expected`];
        const reference = source.find(item => typeof item === 'string') ?? '';
        other.forEach((item, index) => found.push(...differences(reference, item, `${path}[${index}]`)));
        return found;
    }
    if (source === null || typeof source !== 'object')
        return found;
    if (other === null || typeof other !== 'object' || Array.isArray(other))
        return [`${path}: object expected`];
    for (const key of Object.keys(source)) {
        if (!(key in other))
            found.push(`${path}.${key}: missing`);
        else
            found.push(...differences(source[key], other[key], `${path}.${key}`));
    }
    for (const key of Object.keys(other)) {
        if (!(key in source))
            found.push(`${path}.${key}: extra`);
    }
    return found;
}

test('each language has a file, with its name written in that language', () => {
    const names = CODES.map(code => load(code).language);
    assert.deepEqual(names, ['Français', 'English', '日本語']);
});

test('French has the three parts: phrases, format, ui', () => {
    const french = load('fr');
    for (const part of ['phrases', 'format', 'ui'])
        assert.ok(french[part] && typeof french[part] === 'object', part);
    for (const tone of ['labels', 'reasons', 'polite', 'sober', 'buttons'])
        assert.ok(french.phrases[tone], `phrases.${tone}`);
    assert.equal(french.phrases.buttons.hookup, 'Brancher');
});

for (const code of CODES.filter(code => code !== 'fr')) {
    test(`${code}: same keys and same {variables} as French`, () => {
        const found = differences(load('fr'), load(code));
        assert.deepEqual(found.filter(line => !line.startsWith('.language')), []);
    });
}

test('quotes are a pair of texts', () => {
    for (const code of CODES) {
        const quote = load(code).format.quote;
        assert.ok(Array.isArray(quote) && quote.length === 2 && quote.every(part => typeof part === 'string'), code);
    }
});
