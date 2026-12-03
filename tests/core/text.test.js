import {assert, test} from './harness.js';
import {
    clip, clipEnd, endsWithQuestion, finalQuestion, folderOf, formatClock, formatDuration, lastSentence, oneLine,
    truncate, wellFormed,
} from '../../core/text.js';

const HALF = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/;

test('oneLine turns line breaks and repeated whitespace into a single space', () => {
    assert.equal(oneLine('a\n  b\tc  '), 'a b c');
});

test('truncate leaves a short text untouched', () => {
    assert.equal(truncate('abc', 4), 'abc');
});

test('truncate cuts to the requested length, ellipsis included', () => {
    assert.equal(truncate('abcdefgh', 4), 'abc…');
});

test('truncate prefers to cut between two words', () => {
    assert.equal(truncate('hello to the whole world', 12), 'hello to…');
});

test('truncate never leaves half an emoji', () => {
    assert.equal(truncate('abc😀def', 5), 'abc…');
    assert.equal(truncate('abc😀def', 6), 'abc😀…');
    assert.equal(HALF.test(truncate(`${'a'.repeat(58)}😀 rest of the text`, 60)), false);
});

test('clip keeps the start of a text without splitting an emoji', () => {
    assert.equal(clip('ab😀', 4), 'ab😀');
    assert.equal(clip('ab😀', 3), 'ab');
    assert.equal(clip('ab😀', 2), 'ab');
    assert.equal(clip('abc', 10), 'abc');
    assert.equal(clip('abc', 0), '');
});

test('clipEnd keeps the end of a text without splitting an emoji', () => {
    assert.equal(clipEnd('😀ab', 4), '😀ab');
    assert.equal(clipEnd('😀ab', 3), 'ab');
    assert.equal(clipEnd('abc', 10), 'abc');
    assert.equal(clipEnd('abc', 0), '');
});

test('wellFormed replaces lone emoji halves and touches nothing else', () => {
    assert.equal(wellFormed('a😀b'), 'a😀b');
    assert.equal(wellFormed('a\uD83Db'), 'a\uFFFDb');
    assert.equal(wellFormed('a\uDE00b'), 'a\uFFFDb');
    assert.equal(wellFormed('end\uD83D'), 'end\uFFFD');
    assert.equal(wellFormed('\uDE00\uD83D'), '\uFFFD\uFFFD');
    assert.equal(wellFormed(''), '');
});

test('lastSentence returns the last sentence of a message', () => {
    assert.equal(lastSentence('I am done. Everything is green.'), 'Everything is green.');
});

test('lastSentence ignores markup and trailing blank lines', () => {
    assert.equal(lastSentence('Done.\n\n**Should I run the tests?**\n\n'), 'Should I run the tests?');
});

test('lastSentence does not split on the dot of a file name', () => {
    assert.equal(lastSentence('It is ready. I changed app.config.js and nothing else.'),
        'I changed app.config.js and nothing else.');
});

test('lastSentence returns an empty string for an empty message', () => {
    assert.equal(lastSentence('  \n '), '');
});

test('endsWithQuestion recognizes a question despite markup', () => {
    assert.ok(endsWithQuestion('Shall we go on?'));
    assert.ok(endsWithQuestion('**Shall we go on?**  \n'));
    assert.ok(!endsWithQuestion('It is done.'));
    assert.ok(!endsWithQuestion('Why? Because the test fails.'));
});

test('formatDuration speaks in minutes, hours and days', () => {
    assert.equal(formatDuration(20 * 1000), 'just now');
    assert.equal(formatDuration(90 * 1000), '1 min');
    assert.equal(formatDuration(59 * 60 * 1000), '59 min');
    assert.equal(formatDuration(65 * 60 * 1000), '1 h 05');
    assert.equal(formatDuration(26 * 3600 * 1000), '1 d 2 h');
    assert.equal(formatDuration(3 * 24 * 3600 * 1000), '3 d');
});

test('formatDuration treats a negative duration as zero', () => {
    assert.equal(formatDuration(-5000), 'just now');
});

test('formatClock gives the local time as two pairs of digits', () => {
    const at = new Date(2026, 10, 24, 8, 5).getTime();
    assert.equal(formatClock(at), '08:05');
});

test('folderOf returns the last folder of a path', () => {
    assert.equal(folderOf('/home/x/Dev/test'), 'test');
    assert.equal(folderOf('/home/x/Dev/test/'), 'test');
    assert.equal(folderOf('/'), '/');
    assert.equal(folderOf(undefined), '');
});

test('folderOf also reads a Windows path', () => {
    assert.equal(folderOf('C:\\Users\\x\\Dev\\shop'), 'shop');
    assert.equal(folderOf('C:\\Users\\x\\Dev\\shop\\'), 'shop');
    assert.equal(folderOf('c:/Users/x/Dev/shop'), 'shop');
    assert.equal(folderOf('\\\\server\\share\\project'), 'project');
    assert.equal(folderOf('C:\\'), 'C:');
});

test('folderOf keeps a Unix folder name that contains a backslash whole', () => {
    assert.equal(folderOf('/home/x/Dev/a\\b'), 'a\\b');
});

test('lastSentence keeps underscores and asterisks inside words', () => {
    assert.equal(lastSentence('I renamed app_config to main_config.'), 'I renamed app_config to main_config.');
    assert.equal(lastSentence('The pattern is **important**: src/*.js stays as is.'), 'The pattern is important: src/*.js stays as is.');
});

test('finalQuestion finds the question followed by a list of choices', () => {
    const message = 'It is ready.\n\nWhich option do you prefer?\n- A: migrate everything\n- B: migrate in batches';
    assert.equal(finalQuestion(message), 'Which option do you prefer?');
    assert.ok(endsWithQuestion(message));
});

test('finalQuestion finds the question followed by a parenthesis or a code block', () => {
    assert.equal(finalQuestion('Shall I run it?\n(it takes two minutes)'), 'Shall I run it?');
    assert.equal(finalQuestion('Shall I run this command?\n```\nnpm test\n```'), 'Shall I run this command?');
});

test('finalQuestion skips a question followed by a real answer', () => {
    assert.equal(finalQuestion('Why was it failing?\nBecause the cache was stale. It is fixed.'), '');
});

test('lastSentence keeps names written between backticks as they are', () => {
    assert.equal(lastSentence('I fixed `_boot` and `_pump` in controller.js.'), 'I fixed _boot and _pump in controller.js.');
    assert.equal(lastSentence('The file `__init__.py` is ready.'), 'The file __init__.py is ready.');
});

test('lastSentence removes the bold from a heading followed by a colon', () => {
    assert.equal(lastSentence('**Next step:** run the tests?'), 'Next step: run the tests?');
});

test('finalQuestion recognizes a question followed by a choice in parentheses on the same line, with or without a space before the question mark', () => {
    assert.equal(finalQuestion('Do you approve ? (yes/no)'), 'Do you approve ?');
    assert.equal(finalQuestion('It is ready. Do you approve? (y/n)'), 'Do you approve?');
});

test('finalQuestion recognizes the question of a message cut in the middle of a code block', () => {
    const tail = 'const x = 1;\nconst y = 2;\n```\n\nShall I apply it?';
    assert.equal(finalQuestion(tail), 'Shall I apply it?');
});
