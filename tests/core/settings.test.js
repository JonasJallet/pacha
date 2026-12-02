import {assert, test} from './harness.js';
import {PHRASES, SETTINGS} from './fixtures.js';
import {mergePhrases, mergeSettings} from '../../core/settings.js';

test('les réglages de l\'utilisateur passent par-dessus ceux livrés', () => {
    assert.equal(mergeSettings(SETTINGS, {size: 144}).size, 144);
    assert.equal(mergeSettings(SETTINGS, {size: 144}).tone, SETTINGS.tone);
});

test('un réglage inconnu ou du mauvais type est ignoré', () => {
    const merged = mergeSettings(SETTINGS, {size: 'grand', inconnu: 1, tone: 12, bubbleMs: -5});
    assert.equal(merged.size, SETTINGS.size);
    assert.equal(merged.tone, SETTINGS.tone);
    assert.equal(merged.bubbleMs, SETTINGS.bubbleMs);
    assert.ok(!('inconnu' in merged));
});

test('des réglages qui ne sont pas un objet sont ignorés', () => {
    assert.deepEqual(mergeSettings(SETTINGS, null), SETTINGS);
    assert.deepEqual(mergeSettings(SETTINGS, [1, 2]), SETTINGS);
});

test('des délais de relance mal écrits gardent ceux livrés', () => {
    const merged = mergeSettings(SETTINGS, {remind: {permission: 'vite', question: [60000, 'x'], failed: [1000]}});
    assert.deepEqual(merged.remind.permission, SETTINGS.remind.permission);
    assert.deepEqual(merged.remind.question, SETTINGS.remind.question);
    assert.deepEqual(merged.remind.failed, [1000]);
});

test('des seuils mal écrits gardent ceux livrés', () => {
    const merged = mergeSettings(SETTINGS, {contextSteps: [70, 'x'], quotaSteps: {fiveHour: [50, 200], sevenDay: [80]}});
    assert.deepEqual(merged.contextSteps, SETTINGS.contextSteps);
    assert.deepEqual(merged.quotaSteps.fiveHour, SETTINGS.quotaSteps.fiveHour);
    assert.deepEqual(merged.quotaSteps.sevenDay, [80]);
});

test('une taille hors bornes est ramenée dans les bornes', () => {
    assert.equal(mergeSettings(SETTINGS, {size: 5000}).size, 512);
    assert.equal(mergeSettings(SETTINGS, {size: 2}).size, 48);
});

test('les phrases de l\'utilisateur passent par-dessus celles livrées, situation par situation', () => {
    const merged = mergePhrases(PHRASES, {poli: {test: ['Coucou.']}});
    assert.deepEqual(merged.poli.test, ['Coucou.']);
    assert.deepEqual(merged.poli.hello, PHRASES.poli.hello);
});

test('une phrase en texte simple devient une liste d\'une phrase', () => {
    assert.deepEqual(mergePhrases(PHRASES, {poli: {test: 'Coucou.'}}).poli.test, ['Coucou.']);
});

test('une phrase vide ou mal écrite garde celle livrée', () => {
    const merged = mergePhrases(PHRASES, {poli: {test: [], hello: '', pet: [1, 2], cleared: ['Bravo.', '']}});
    assert.deepEqual(merged.poli.test, PHRASES.poli.test);
    assert.deepEqual(merged.poli.hello, PHRASES.poli.hello);
    assert.deepEqual(merged.poli.pet, PHRASES.poli.pet);
    assert.deepEqual(merged.poli.cleared, ['Bravo.']);
});

test('les libellés et les raisons d\'arrêt se personnalisent aussi', () => {
    assert.equal(mergePhrases(PHRASES, {labels: {busy: 'bosse'}}).labels.busy, 'bosse');
    assert.equal(mergePhrases(PHRASES, {labels: {busy: ['x']}}).labels.busy, PHRASES.labels.busy);
});
