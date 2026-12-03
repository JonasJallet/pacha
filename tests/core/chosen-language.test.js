import {assert, test} from './harness.js';
import {readText} from './env.js';
import {A} from './fixtures.js';
import {PATHS, memoryPlatform, settle} from './memory-platform.js';
import {Conductor, systemLanguage} from '../../core/conductor.js';
import {formatDuration} from '../../core/text.js';

const file = code => JSON.parse(readText(import.meta.url, `../../data/languages/${code}.json`));
const MINUTE = 60000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

function hook(sessionId, event, fields = {}) {
    return JSON.stringify({session_id: sessionId, cwd: '/home/x/Dev/shop', hook_event_name: event, ...fields});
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

test('language: durations in English', () => {
    const en = file('en').format;
    assert.equal(formatDuration(30 * 1000, en), 'just now');
    assert.equal(formatDuration(12 * MINUTE, en), '12 min');
    assert.equal(formatDuration(65 * MINUTE, en), '1 h 05');
    assert.equal(formatDuration(26 * HOUR, en), '1 d 2 h');
    assert.equal(formatDuration(3 * DAY, en), '3 d');
});

test('language: durations in Japanese', () => {
    const ja = file('ja').format;
    assert.equal(formatDuration(30 * 1000, ja), 'たった今');
    assert.equal(formatDuration(12 * MINUTE, ja), '12分');
    assert.equal(formatDuration(65 * MINUTE, ja), '1時間05分');
    assert.equal(formatDuration(26 * HOUR, ja), '1日2時間');
    assert.equal(formatDuration(3 * DAY, ja), '3日');
});

test('language: without a format, durations fall back to English', () => {
    assert.equal(formatDuration(12 * MINUTE), '12 min');
    assert.equal(formatDuration(65 * MINUTE), '1 h 05');
    assert.equal(formatDuration(26 * HOUR), '1 d 2 h');
    assert.deepEqual(formatDuration(30 * 1000, file('en').format), formatDuration(30 * 1000));
});

test('language: the system one if Pacha speaks it, otherwise English', () => {
    const cases = {
        'ja_JP.UTF-8': 'ja', 'ja_JP.eucJP': 'ja', 'fr_FR.UTF-8': 'fr', fr_CA: 'fr', 'en_GB.UTF-8': 'en',
        'de_DE.UTF-8': 'en', pt_BR: 'en', C: 'en', 'C.UTF-8': 'en', POSIX: 'en', '': 'en',
    };
    for (const [locale, expected] of Object.entries(cases))
        assert.equal(systemLanguage(locale), expected, locale);
    assert.equal(systemLanguage(undefined), 'en');
    assert.equal(systemLanguage(null), 'en');
});

test('language: English on install, even on a French system', async () => {
    const {platform, conductor, view} = await boot(() => {}, {firstRun: true, startLanguage: null});
    await platform.advance(1000);
    assert.equal(view.bubbles[0].kind, 'hello');
    assert.equal(view.bubbles[0].lines[0], file('en').phrases.polite.hello[0]);
    const prefs = view.options.prefs;
    assert.deepEqual([prefs.language, prefs.languageShown, prefs.languageSystem], ['en', 'en', 'fr']);
    conductor.stop();
});

test('language: the host can give the starting language (PACHA_LANGUAGE), a saved choice wins', async () => {
    let {conductor, view} = await boot(() => {}, {startLanguage: 'ja'});
    assert.equal(view.options.prefs.languageShown, 'ja');
    conductor.stop();
    ({conductor, view} = await boot(p => p.put(PATHS.prefs, {language: 'en'}), {startLanguage: 'ja'}));
    assert.equal(view.options.prefs.languageShown, 'en');
    conductor.stop();
    ({conductor, view} = await boot(() => {}, {startLanguage: 'klingon'}));
    assert.equal(view.options.prefs.languageShown, 'en', 'an unknown value: the default');
    conductor.stop();
});

test('language: "auto" on a Japanese system, the cat says hello in Japanese', async () => {
    const {platform, conductor, view} = await boot(p => p.put(PATHS.prefs, {language: 'auto'}), {firstRun: true, locale: 'ja_JP.UTF-8'});
    await platform.advance(1000);
    assert.equal(view.bubbles[0].kind, 'hello');
    assert.equal(view.bubbles[0].lines[0], file('ja').phrases.polite.hello[0]);
    const prefs = view.options.prefs;
    assert.deepEqual([prefs.language, prefs.languageShown, prefs.languageSystem], ['auto', 'ja', 'ja']);
    conductor.stop();
});

test('language: chosen in the Settings, it applies to the next bubbles and is saved', async () => {
    const {platform, conductor, view} = await boot();
    view.options.onAction({type: 'language', value: 'en'});
    await settle();
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'npm test'}}));
    await platform.advance(1000);
    const bubble = view.bubbles.at(-1);
    assert.equal(bubble.kind, 'permission');
    assert.ok(file('en').phrases.polite['permission.0'].some(text => bubble.lines[0] === text.replace('{name}', 'shop')), bubble.lines[0]);
    assert.equal(bubble.lines[1], '“Bash: npm test”', 'English quotes and colon');
    assert.equal(platform.json(PATHS.prefs).language, 'en');
    const prefs = lastPrefs(view);
    assert.deepEqual([prefs.language, prefs.languageShown, prefs.languageSystem], ['en', 'en', 'fr']);
    conductor.stop();
});

test('language: the session state is sent again at once in the new language, the bubble on screen stays as it is', async () => {
    const {platform, conductor, view} = await boot();
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'npm test'}}));
    await platform.advance(1000);
    const shown = view.bubbles.length;
    const hidden = view.hidden.length;
    view.options.onAction({type: 'language', value: 'ja'});
    await platform.advance(50);
    assert.equal(view.bubbles.length, shown, 'no new bubble');
    assert.equal(view.hidden.length, hidden, 'the bubble on screen is not removed');
    const line = view.last().sessions.find(session => session.id === A);
    assert.equal(line.label, file('ja').phrases.labels.permission);
    conductor.stop();
});

test('language: an unknown value is refused', async () => {
    const {platform, conductor, view} = await boot();
    view.options.onAction({type: 'language', value: 'klingon'});
    await settle();
    assert.equal(platform.json(PATHS.prefs)?.language, undefined);
    assert.equal(lastPrefs(view).languageShown, 'fr');
    conductor.stop();
});

test('language: a partial personal file overrides, the rest comes from the shipped file', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.put(`${PATHS.config}/language-fr.json`, {phrases: {polite: {test: ['Meow, test.']}}});
    });
    platform.drop(PATHS.events, '1.json', JSON.stringify({pacha: 'test'}));
    await platform.advance(1000);
    assert.equal(view.bubbles.at(-1).lines[0], 'Meow, test.');
    assert.equal(view.last().sessions.length, 0);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('language: an unreadable personal file is ignored, the cat starts in French', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.put(`${PATHS.config}/language-fr.json`, '{ not json');
    });
    platform.drop(PATHS.events, '1.json', JSON.stringify({pacha: 'test'}));
    await platform.advance(1000);
    assert.equal(view.bubbles.at(-1).lines[0], file('fr').phrases.polite.test[0]);
    conductor.stop();
});

test('language: the panel status line speaks the language of the cat', async () => {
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

test('language: a malformed personal format is ignored, the cat does not crash', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.put(`${PATHS.config}/language-fr.json`, {format: {quote: null, list: 3, detail: ['x'], now: 'right away'}});
    });
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'npm test'}}));
    await platform.advance(1000);
    await platform.advance(5000);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    assert.equal(view.bubbles.at(-1).lines[1], '« Bash : npm test »');
    assert.equal(view.last().sessions.find(session => session.id === A).sinceText, 'right away', 'a text value is taken');
    conductor.stop();
});

test('language: the personal file is reloaded live', async () => {
    const {platform, conductor, view} = await boot();
    platform.drop(PATHS.config, 'language-fr.json', JSON.stringify({phrases: {polite: {test: ['Reloaded live.']}}}));
    await platform.advance(1000);
    platform.drop(PATHS.events, '1.json', JSON.stringify({pacha: 'test'}));
    await platform.advance(1000);
    assert.equal(view.bubbles.at(-1).lines[0], 'Reloaded live.');
    conductor.stop();
});
