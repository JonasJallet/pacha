import {assert, test} from './harness.js';
import {
    clip, clipEnd, endsWithQuestion, finalQuestion, folderOf, formatClock, formatDuration, lastSentence, oneLine,
    truncate, wellFormed,
} from '../../core/text.js';

// Un caractère hors du plan de base (un émoji) tient en deux unités : coupé au milieu,
// il laisse une moitié seule, qu'un JSON strict refuse.
const HALF = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/;

test('oneLine ramène les retours à la ligne et les blancs répétés à une espace', () => {
    assert.equal(oneLine('a\n  b\tc  '), 'a b c');
});

test('truncate laisse un texte court intact', () => {
    assert.equal(truncate('abc', 4), 'abc');
});

test('truncate coupe à la longueur demandée, points de suspension compris', () => {
    assert.equal(truncate('abcdefgh', 4), 'abc…');
});

test('truncate coupe de préférence entre deux mots', () => {
    assert.equal(truncate('bonjour le monde entier', 12), 'bonjour le…');
});

test('truncate ne laisse jamais la moitié d\'un émoji', () => {
    assert.equal(truncate('abc😀def', 5), 'abc…');
    assert.equal(truncate('abc😀def', 6), 'abc😀…');
    assert.equal(HALF.test(truncate(`${'a'.repeat(58)}😀 suite du texte`, 60)), false);
});

test('clip garde le début d\'un texte sans couper un émoji en deux', () => {
    assert.equal(clip('ab😀', 4), 'ab😀');
    assert.equal(clip('ab😀', 3), 'ab');
    assert.equal(clip('ab😀', 2), 'ab');
    assert.equal(clip('abc', 10), 'abc');
    assert.equal(clip('abc', 0), '');
});

test('clipEnd garde la fin d\'un texte sans couper un émoji en deux', () => {
    assert.equal(clipEnd('😀ab', 4), '😀ab');
    assert.equal(clipEnd('😀ab', 3), 'ab');
    assert.equal(clipEnd('abc', 10), 'abc');
    assert.equal(clipEnd('abc', 0), '');
});

test('wellFormed remplace les moitiés d\'émoji isolées et ne touche à rien d\'autre', () => {
    assert.equal(wellFormed('a😀b'), 'a😀b');
    assert.equal(wellFormed('a\uD83Db'), 'a\uFFFDb');
    assert.equal(wellFormed('a\uDE00b'), 'a\uFFFDb');
    assert.equal(wellFormed('fin\uD83D'), 'fin\uFFFD');
    assert.equal(wellFormed('\uDE00\uD83D'), '\uFFFD\uFFFD');
    assert.equal(wellFormed(''), '');
});

test('lastSentence rend la dernière phrase d\'un message', () => {
    assert.equal(lastSentence('J\'ai fini. Tout est vert.'), 'Tout est vert.');
});

test('lastSentence ignore la mise en forme et les lignes vides de fin', () => {
    assert.equal(lastSentence('Fait.\n\n**Veux-tu que je lance les tests ?**\n\n'), 'Veux-tu que je lance les tests ?');
});

test('lastSentence ne coupe pas sur le point d\'un nom de fichier', () => {
    assert.equal(lastSentence('C\'est prêt. J\'ai modifié app.config.js et rien d\'autre.'),
        'J\'ai modifié app.config.js et rien d\'autre.');
});

test('lastSentence rend une chaîne vide pour un message vide', () => {
    assert.equal(lastSentence('  \n '), '');
});

test('endsWithQuestion reconnaît une question malgré la mise en forme', () => {
    assert.ok(endsWithQuestion('On continue ?'));
    assert.ok(endsWithQuestion('**On continue ?**  \n'));
    assert.ok(!endsWithQuestion('C\'est fait.'));
    assert.ok(!endsWithQuestion('Pourquoi ? Parce que le test échoue.'));
});

test('formatDuration parle en minutes, heures et jours', () => {
    assert.equal(formatDuration(20 * 1000), 'à l\'instant');
    assert.equal(formatDuration(90 * 1000), '1 min');
    assert.equal(formatDuration(59 * 60 * 1000), '59 min');
    assert.equal(formatDuration(65 * 60 * 1000), '1 h 05');
    assert.equal(formatDuration(26 * 3600 * 1000), '1 j 2 h');
    assert.equal(formatDuration(3 * 24 * 3600 * 1000), '3 j');
});

test('formatDuration traite une durée négative comme nulle', () => {
    assert.equal(formatDuration(-5000), 'à l\'instant');
});

test('formatClock donne l\'heure locale sur deux fois deux chiffres', () => {
    const at = new Date(2026, 10, 24, 8, 5).getTime();
    assert.equal(formatClock(at), '08:05');
});

test('folderOf rend le dernier dossier d\'un chemin', () => {
    assert.equal(folderOf('/home/x/Dev/test'), 'test');
    assert.equal(folderOf('/home/x/Dev/test/'), 'test');
    assert.equal(folderOf('/'), '/');
    assert.equal(folderOf(undefined), '');
});

test('folderOf lit aussi un chemin de Windows', () => {
    assert.equal(folderOf('C:\\Users\\x\\Dev\\boutique'), 'boutique');
    assert.equal(folderOf('C:\\Users\\x\\Dev\\boutique\\'), 'boutique');
    assert.equal(folderOf('c:/Users/x/Dev/boutique'), 'boutique');
    assert.equal(folderOf('\\\\serveur\\partage\\projet'), 'projet');
    assert.equal(folderOf('C:\\'), 'C:');
});

test('folderOf garde entier un nom de dossier Unix qui contient une barre oblique inversée', () => {
    assert.equal(folderOf('/home/x/Dev/a\\b'), 'a\\b');
});

// ── défauts trouvés à la relecture du 24/11 ────────────────────────────────

test('lastSentence garde les tirets bas et les astérisques à l\'intérieur des mots', () => {
    assert.equal(lastSentence('J\'ai renommé app_config en main_config.'), 'J\'ai renommé app_config en main_config.');
    assert.equal(lastSentence('Le motif est **important** : src/*.js reste tel quel.'), 'Le motif est important : src/*.js reste tel quel.');
});

test('finalQuestion trouve la question suivie d\'une liste de choix', () => {
    const message = 'C\'est prêt.\n\nQuelle option préfères-tu ?\n- A : tout migrer\n- B : migrer par lots';
    assert.equal(finalQuestion(message), 'Quelle option préfères-tu ?');
    assert.ok(endsWithQuestion(message));
});

test('finalQuestion trouve la question suivie d\'une parenthèse ou d\'un bloc de code', () => {
    assert.equal(finalQuestion('Je lance ça ?\n(cela prend deux minutes)'), 'Je lance ça ?');
    assert.equal(finalQuestion('Je lance cette commande ?\n```\nnpm test\n```'), 'Je lance cette commande ?');
});

test('finalQuestion ne prend pas une question suivie d\'une vraie réponse', () => {
    assert.equal(finalQuestion('Pourquoi ça échouait ?\nParce que le cache était périmé. C\'est corrigé.'), '');
});

// ── régressions trouvées à la seconde relecture du 24/11 ───────────────────

test('lastSentence garde tels quels les noms écrits entre accents graves', () => {
    assert.equal(lastSentence('J\'ai corrigé `_boot` et `_pump` dans controller.js.'), 'J\'ai corrigé _boot et _pump dans controller.js.');
    assert.equal(lastSentence('Le fichier `__init__.py` est prêt.'), 'Le fichier __init__.py est prêt.');
});

test('lastSentence retire le gras d\'un titre suivi de deux-points', () => {
    assert.equal(lastSentence('**Prochaine étape :** lancer les tests ?'), 'Prochaine étape : lancer les tests ?');
});

test('finalQuestion reconnaît une question suivie d\'un choix entre parenthèses sur la même ligne', () => {
    assert.equal(finalQuestion('Tu valides ? (oui/non)'), 'Tu valides ?');
    assert.equal(finalQuestion('C\'est prêt. Tu valides? (y/n)'), 'Tu valides?');
});

test('finalQuestion reconnaît la question d\'un message coupé au milieu d\'un bloc de code', () => {
    const tail = 'const x = 1;\nconst y = 2;\n```\n\nVeux-tu que je l\'applique ?';
    assert.equal(finalQuestion(tail), 'Veux-tu que je l\'applique ?');
});
