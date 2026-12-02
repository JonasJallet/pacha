// La langue de Pacha : choisie dans les Réglages (préférence « language »), ou celle du
// système (« auto »). Le cerveau en tire ses phrases et ses formats, et dit à la vue
// la langue retenue.
import {assert, test} from './harness.js';
import {readText} from './env.js';
import {A} from './fixtures.js';
import {PATHS, memoryPlatform, settle} from './memory-platform.js';
import {Conductor, systemLanguage} from '../../core/conductor.js';
import {formatDuration} from '../../core/text.js';

const file = code => JSON.parse(readText(import.meta.url, `../../data/langues/${code}.json`));
const MINUTE = 60000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

function hook(sessionId, event, fields = {}) {
    return JSON.stringify({session_id: sessionId, cwd: '/home/x/Dev/boutique', hook_event_name: event, ...fields});
}

async function boot(prepare = () => {}, {firstRun = false, locale = 'fr_FR.UTF-8', startLanguage = 'fr'} = {}) {
    const platform = memoryPlatform();
    platform.localeName = locale;
    platform.defaultLanguageName = startLanguage;
    if (!firstRun)
        platform.mkdir(PATHS.runtime);
    prepare(platform);
    const conductor = new Conductor(platform);
    conductor.start();
    await settle();
    return {platform, conductor, view: platform.views[0] ?? null};
}

const lastPrefs = view => view.calls.filter(call => call[0] === 'applyPrefs').at(-1)?.[1] ?? view.options.prefs;

// ───────────────────────────── formats ─────────────────────────────

test('langue : les durées en anglais', () => {
    const en = file('en').format;
    assert.equal(formatDuration(30 * 1000, en), 'just now');
    assert.equal(formatDuration(12 * MINUTE, en), '12 min');
    assert.equal(formatDuration(65 * MINUTE, en), '1 h 05');
    assert.equal(formatDuration(26 * HOUR, en), '1 d 2 h');
    assert.equal(formatDuration(3 * DAY, en), '3 d');
});

test('langue : les durées en japonais', () => {
    const ja = file('ja').format;
    assert.equal(formatDuration(30 * 1000, ja), 'たった今');
    assert.equal(formatDuration(12 * MINUTE, ja), '12分');
    assert.equal(formatDuration(65 * MINUTE, ja), '1時間05分');
    assert.equal(formatDuration(26 * HOUR, ja), '1日2時間');
    assert.equal(formatDuration(3 * DAY, ja), '3日');
});

test('langue : sans format, les durées restent en français', () => {
    assert.equal(formatDuration(12 * MINUTE), '12 min');
    assert.equal(formatDuration(65 * MINUTE), '1 h 05');
    assert.equal(formatDuration(26 * HOUR), '1 j 2 h');
    assert.deepEqual(formatDuration(30 * 1000, file('fr').format), formatDuration(30 * 1000));
});

// ───────────────────────────── langue du système ─────────────────────────────

test('langue : celle du système, si Pacha la parle ; sinon l\'anglais', () => {
    const cases = {
        'ja_JP.UTF-8': 'ja', 'ja_JP.eucJP': 'ja', 'fr_FR.UTF-8': 'fr', fr_CA: 'fr', 'en_GB.UTF-8': 'en',
        'de_DE.UTF-8': 'en', pt_BR: 'en', C: 'en', 'C.UTF-8': 'en', POSIX: 'en', '': 'en',
    };
    for (const [locale, expected] of Object.entries(cases))
        assert.equal(systemLanguage(locale), expected, locale);
    assert.equal(systemLanguage(undefined), 'en');
    assert.equal(systemLanguage(null), 'en');
});

test('langue : à l\'installation, l\'anglais, même sur un système français', async () => {
    const {platform, conductor, view} = await boot(() => {}, {firstRun: true, startLanguage: null});
    await platform.advance(1000);
    assert.equal(view.bubbles[0].kind, 'hello');
    assert.equal(view.bubbles[0].lines[0], file('en').phrases.poli.hello[0]);
    const prefs = view.options.prefs;
    assert.deepEqual([prefs.language, prefs.languageShown, prefs.languageSystem], ['en', 'en', 'fr']);
    conductor.stop();
});

test('langue : la langue de départ peut être donnée par l\'hôte (PACHA_LANGUE), un choix gardé l\'emporte', async () => {
    let {conductor, view} = await boot(() => {}, {startLanguage: 'ja'});
    assert.equal(view.options.prefs.languageShown, 'ja');
    conductor.stop();
    ({conductor, view} = await boot(p => p.put(PATHS.prefs, {language: 'en'}), {startLanguage: 'ja'}));
    assert.equal(view.options.prefs.languageShown, 'en');
    conductor.stop();
    ({conductor, view} = await boot(() => {}, {startLanguage: 'klingon'}));
    assert.equal(view.options.prefs.languageShown, 'en', 'une valeur inconnue : le défaut');
    conductor.stop();
});

test('langue : « auto » sur un système japonais, le chat dit bonjour en japonais', async () => {
    const {platform, conductor, view} = await boot(p => p.put(PATHS.prefs, {language: 'auto'}), {firstRun: true, locale: 'ja_JP.UTF-8'});
    await platform.advance(1000);
    assert.equal(view.bubbles[0].kind, 'hello');
    assert.equal(view.bubbles[0].lines[0], file('ja').phrases.poli.hello[0]);
    const prefs = view.options.prefs;
    assert.deepEqual([prefs.language, prefs.languageShown, prefs.languageSystem], ['auto', 'ja', 'ja']);
    conductor.stop();
});

test('langue : choisie dans les Réglages, elle vaut pour les bulles suivantes et est gardée', async () => {
    const {platform, conductor, view} = await boot();
    view.options.onAction({type: 'language', value: 'en'});
    await settle();
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'npm test'}}));
    await platform.advance(1000);
    const bubble = view.bubbles.at(-1);
    assert.equal(bubble.kind, 'permission');
    assert.ok(file('en').phrases.poli['permission.0'].some(text => bubble.lines[0] === text.replace('{nom}', 'boutique')), bubble.lines[0]);
    assert.equal(bubble.lines[1], '“Bash: npm test”', 'les guillemets et les deux-points de l\'anglais');
    assert.equal(platform.json(PATHS.prefs).language, 'en');
    const prefs = lastPrefs(view);
    assert.deepEqual([prefs.language, prefs.languageShown, prefs.languageSystem], ['en', 'en', 'fr']);
    conductor.stop();
});

test('langue : l\'état des sessions est renvoyé aussitôt dans la nouvelle langue ; la bulle montrée reste telle quelle', async () => {
    const {platform, conductor, view} = await boot();
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'npm test'}}));
    await platform.advance(1000);
    const shown = view.bubbles.length;
    const hidden = view.hidden.length;
    view.options.onAction({type: 'language', value: 'ja'});
    await platform.advance(50);
    assert.equal(view.bubbles.length, shown, 'pas de nouvelle bulle');
    assert.equal(view.hidden.length, hidden, 'la bulle montrée n\'est pas retirée');
    const line = view.last().sessions.find(session => session.id === A);
    assert.equal(line.label, file('ja').phrases.labels.permission);
    conductor.stop();
});

test('langue : une valeur inconnue est refusée', async () => {
    const {platform, conductor, view} = await boot();
    view.options.onAction({type: 'language', value: 'klingon'});
    await settle();
    assert.equal(platform.json(PATHS.prefs)?.language, undefined);
    assert.equal(lastPrefs(view).languageShown, 'fr');
    conductor.stop();
});

// ───────────────────────────── fichiers personnels ─────────────────────────────

test('langue : un fichier personnel partiel passe par-dessus, le reste est livré', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.put(`${PATHS.config}/langue-fr.json`, {phrases: {poli: {test: ['Miaou, essai.']}}});
    });
    platform.drop(PATHS.events, '1.json', JSON.stringify({chat_meme: 'test'}));
    await platform.advance(1000);
    assert.equal(view.bubbles.at(-1).lines[0], 'Miaou, essai.');
    assert.equal(view.last().sessions.length, 0);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('langue : un fichier personnel illisible est ignoré, le chat démarre en français', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.put(`${PATHS.config}/langue-fr.json`, '{ pas du json');
    });
    platform.drop(PATHS.events, '1.json', JSON.stringify({chat_meme: 'test'}));
    await platform.advance(1000);
    assert.equal(view.bubbles.at(-1).lines[0], file('fr').phrases.poli.test[0]);
    conductor.stop();
});

test('langue : la ligne d\'état du tableau parle la langue du chat', async () => {
    const {platform, conductor, view} = await boot();
    assert.equal(view.last().health, 'aucun événement reçu · aucune erreur');
    view.options.onAction({type: 'language', value: 'en'});
    await platform.advance(50);
    assert.equal(view.last().health, 'no event received · no errors');
    view.options.onAction({type: 'language', value: 'ja'});
    await platform.advance(50);
    assert.equal(view.last().health, 'イベント未受信 · エラーなし');
    conductor.stop();
});

test('langue : un format personnel mal écrit est ignoré, le chat ne tombe pas', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.put(`${PATHS.config}/langue-fr.json`, {format: {quote: null, list: 3, detail: ['x'], now: 'tout de suite'}});
    });
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'npm test'}}));
    await platform.advance(1000);
    await platform.advance(5000);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    assert.equal(view.bubbles.at(-1).lines[1], '« Bash : npm test »');
    assert.equal(view.last().sessions.find(session => session.id === A).sinceText, 'tout de suite', 'une valeur texte, elle, est prise');
    conductor.stop();
});

test('langue : le fichier personnel est relu à chaud', async () => {
    const {platform, conductor, view} = await boot();
    platform.drop(PATHS.config, 'langue-fr.json', JSON.stringify({phrases: {poli: {test: ['Relu à chaud.']}}}));
    await platform.advance(1000);
    platform.drop(PATHS.events, '1.json', JSON.stringify({chat_meme: 'test'}));
    await platform.advance(1000);
    assert.equal(view.bubbles.at(-1).lines[0], 'Relu à chaud.');
    conductor.stop();
});
