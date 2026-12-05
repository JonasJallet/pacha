import {assert, test} from './harness.js';
import {PHRASES, SETTINGS} from './fixtures.js';
import {mergePhrases, mergeSettings} from '../../core/settings.js';

test('user settings override the shipped ones', () => {
    assert.equal(mergeSettings(SETTINGS, {size: 144}).size, 144);
    assert.equal(mergeSettings(SETTINGS, {size: 144}).tone, SETTINGS.tone);
});

test('an unknown setting or one of the wrong type is ignored', () => {
    const merged = mergeSettings(SETTINGS, {size: 'big', unknown: 1, tone: 12, bubbleMs: -5});
    assert.equal(merged.size, SETTINGS.size);
    assert.equal(merged.tone, SETTINGS.tone);
    assert.equal(merged.bubbleMs, SETTINGS.bubbleMs);
    assert.ok(!('unknown' in merged));
});

test('settings that are not an object are ignored', () => {
    assert.deepEqual(mergeSettings(SETTINGS, null), SETTINGS);
    assert.deepEqual(mergeSettings(SETTINGS, [1, 2]), SETTINGS);
});

test('malformed reminder delays keep the shipped ones', () => {
    const merged = mergeSettings(SETTINGS, {remind: {permission: 'soon', question: [60000, 'x'], failed: [1000]}});
    assert.deepEqual(merged.remind.permission, SETTINGS.remind.permission);
    assert.deepEqual(merged.remind.question, SETTINGS.remind.question);
    assert.deepEqual(merged.remind.failed, [1000]);
});

test('malformed thresholds keep the shipped ones', () => {
    const merged = mergeSettings(SETTINGS, {contextSteps: [70, 'x'], quotaSteps: {fiveHour: [50, 200], sevenDay: [80]}});
    assert.deepEqual(merged.contextSteps, SETTINGS.contextSteps);
    assert.deepEqual(merged.quotaSteps.fiveHour, SETTINGS.quotaSteps.fiveHour);
    assert.deepEqual(merged.quotaSteps.sevenDay, [80]);
});

test('an out-of-range size is brought back within bounds', () => {
    assert.equal(mergeSettings(SETTINGS, {size: 5000}).size, 512);
    assert.equal(mergeSettings(SETTINGS, {size: 2}).size, 48);
});

test('user phrases override the shipped ones, situation by situation', () => {
    const merged = mergePhrases(PHRASES, {polite: {test: ['Hi there.']}});
    assert.deepEqual(merged.polite.test, ['Hi there.']);
    assert.deepEqual(merged.polite.hello, PHRASES.polite.hello);
});

test('a phrase given as plain text becomes a list of one phrase', () => {
    assert.deepEqual(mergePhrases(PHRASES, {polite: {test: 'Hi there.'}}).polite.test, ['Hi there.']);
});

test('an empty or malformed phrase keeps the shipped one', () => {
    const merged = mergePhrases(PHRASES, {polite: {test: [], hello: '', pet: [1, 2], cleared: ['Well done.', '']}});
    assert.deepEqual(merged.polite.test, PHRASES.polite.test);
    assert.deepEqual(merged.polite.hello, PHRASES.polite.hello);
    assert.deepEqual(merged.polite.pet, PHRASES.polite.pet);
    assert.deepEqual(merged.polite.cleared, ['Well done.']);
});

test('labels and stop reasons can be customized too', () => {
    assert.equal(mergePhrases(PHRASES, {labels: {busy: 'grinding'}}).labels.busy, 'grinding');
    assert.equal(mergePhrases(PHRASES, {labels: {busy: ['x']}}).labels.busy, PHRASES.labels.busy);
});

test('the yarn game wakes for a bounded time', () => {
    assert.equal(SETTINGS.yarnAwakeMs, 180000);
    assert.equal(mergeSettings(SETTINGS, {yarnAwakeMs: 500}).yarnAwakeMs, 1000);
    assert.equal(mergeSettings(SETTINGS, {yarnAwakeMs: 'long'}).yarnAwakeMs, 180000);
    assert.equal(mergeSettings(SETTINGS, {yarnAwakeMs: 20000}).yarnAwakeMs, 20000);
});
