// Petites fonctions de texte. Aucune dépendance : ce fichier se teste dans un terminal.

/** Ramène un texte sur une seule ligne. */
export function oneLine(text) {
    return String(text ?? '').replace(/\s+/g, ' ').trim();
}

const isHigh = code => code >= 0xD800 && code <= 0xDBFF;
const isLow = code => code >= 0xDC00 && code <= 0xDFFF;
const HALF = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/g;

/**
 * Le début d'un texte, `max` unités au plus. Un caractère codé sur deux unités (un
 * émoji) n'est jamais coupé en deux : sa moitié seule ferait un texte mal formé, qu'un
 * JSON strict refuse.
 */
export function clip(text, max) {
    const value = String(text ?? '');
    if (value.length <= max)
        return value;
    const end = Math.max(0, max);
    return value.slice(0, end > 0 && isHigh(value.charCodeAt(end - 1)) ? end - 1 : end);
}

/** La fin d'un texte, `max` unités au plus, sans couper un émoji en deux. */
export function clipEnd(text, max) {
    const value = String(text ?? '');
    if (value.length <= max)
        return value;
    const start = value.length - Math.max(0, max);
    return value.slice(start < value.length && isLow(value.charCodeAt(start)) ? start + 1 : start);
}

/** Remplace par « \uFFFD » les moitiés d'émoji isolées qu'un texte venu d'ailleurs peut porter. */
export function wellFormed(text) {
    return String(text ?? '').replace(HALF, '\uFFFD');
}

/** Coupe un texte à `max` caractères, points de suspension compris, de préférence entre deux mots. */
export function truncate(text, max) {
    const value = String(text ?? '');
    if (value.length <= max)
        return value;
    let cut = clip(value, max - 1);
    const space = cut.lastIndexOf(' ');
    if (space >= max * 0.6)
        cut = cut.slice(0, space);
    return `${cut.trimEnd()}…`;
}

const LIST_ITEM = /^\s*(?:[-*+]|\d+[.)])\s+/;
const FENCE = /^\s*(?:```|~~~)/;
const SPAN = '\u0001';

/**
 * Retire la mise en forme d'une ligne : puce, titre, gras, italique, code.
 * Les « _ » et « * » à l'intérieur des mots (app_config, src/*.js) sont gardés, et
 * ce qui est écrit entre accents graves (`_boot`, `__init__.py`) est rendu tel quel.
 */
function stripMarkup(line) {
    const spans = [];
    return line
        .replace(/^\s*(?:[#>]+|[-*+]|\d+[.)])\s+/, '')
        .replace(/`([^`]+)`/g, (whole, code) => `${SPAN}${spans.push(code) - 1}${SPAN}`)
        .replace(/`/g, '')
        .replace(/(^|[\s(«"'])[*_]{1,3}(?=[\p{L}\p{N}«"'(\u0001])/gu, '$1')
        .replace(/(?<=[\p{L}\p{N}?!.:)»"'\u0001])[*_]{1,3}(?=$|[\s).,;:!?»"'])/gu, '')
        .replace(/\u0001(\d+)\u0001/g, (whole, index) => spans[Number(index)])
        .trim();
}

function lastSentenceOf(line) {
    const sentences = line.split(/(?<=[.!?…])\s+(?=\S)/);
    // En français, « ? » et « ! » sont précédés d'une espace : on recolle le signe isolé.
    const last = sentences[sentences.length - 1];
    if (/^[?!]+$/.test(last) && sentences.length > 1)
        return `${sentences[sentences.length - 2]} ${last}`;
    return last;
}

/** Dernière phrase du dernier paragraphe d'un message, sans sa mise en forme. */
export function lastSentence(text) {
    const lines = String(text ?? '').split('\n').map(stripMarkup).filter(line => line !== '');
    return lines.length === 0 ? '' : lastSentenceOf(lines[lines.length - 1]);
}

/**
 * La question sur laquelle un message se termine, ou une chaîne vide. Une question
 * peut être suivie d'une liste de choix, d'une parenthèse ou d'un bloc de code.
 */
export function finalQuestion(text) {
    const all = String(text ?? '').split('\n');
    const lines = [];
    // Un long message est coupé par son début : il peut commencer au milieu d'un bloc
    // de code. Un nombre impair de barrières le signale.
    let fenced = all.filter(raw => FENCE.test(raw)).length % 2 === 1;
    for (const raw of all) {
        if (FENCE.test(raw)) {
            fenced = !fenced;
            continue;
        }
        const clean = fenced ? '' : stripMarkup(raw);
        if (clean !== '')
            lines.push({text: clean, extra: LIST_ITEM.test(raw) || /^[([]/.test(clean)});
    }
    if (lines.length === 0)
        return '';
    // Dernière ligne de plein texte ; à défaut, la toute dernière ligne.
    let index = lines.length - 1;
    while (index > 0 && lines[index].extra)
        index--;
    const line = lines[index].extra ? lines[lines.length - 1] : lines[index];
    // « Tu valides ? (oui/non) » : la parenthèse finale ne cache pas la question.
    const sentence = lastSentenceOf(line.text.replace(/\s*\([^()]*\)\s*$/, ''));
    return /[?？]\s*$/.test(sentence) ? sentence : '';
}

/** Vrai si le message se termine par une question. */
export function endsWithQuestion(text) {
    return finalQuestion(text) !== '';
}

/** Les formats du français (data/langues/fr.json, « format ») : ceux d'une langue qui n'en donne pas. */
export const FORMAT_FR = Object.freeze({
    now: 'à l\'instant', minutes: '{m} min', hours: '{h} h {mm}', dayHours: '{d} j {h} h', days: '{d} j',
    quote: Object.freeze(['« ', ' »']), list: ', ', detail: ' : ',
});

/** Ce qu'un format (d'une langue, d'un fichier personnel) a de bon : des textes, et des
 *  guillemets en paire de textes. Le reste est ignoré : le format livré vaut à sa place. */
export function cleanFormat(format) {
    const clean = {};
    if (format === null || typeof format !== 'object' || Array.isArray(format))
        return clean;
    for (const [key, value] of Object.entries(format)) {
        if (key === 'quote') {
            if (Array.isArray(value) && value.length === 2 && value.every(part => typeof part === 'string'))
                clean.quote = [value[0], value[1]];
        } else if (typeof value === 'string') {
            clean[key] = value;
        }
    }
    return clean;
}

/** Remplace les {variables} d'un modèle ; une variable inconnue reste telle quelle. */
export function fill(template, vars) {
    return String(template).replace(/\{(\w+)\}/g, (whole, name) => (name in vars ? String(vars[name]) : whole));
}

/** Durée dite simplement, dans la langue de `format` : en français « à l'instant », « 12 min »,
 *  « 1 h 05 », « 1 j 2 h », « 3 j ». */
export function formatDuration(milliseconds, format = FORMAT_FR) {
    const words = {...FORMAT_FR, ...cleanFormat(format)};
    const minutes = Math.floor(Math.max(0, milliseconds) / 60000);
    if (minutes < 1)
        return words.now;
    if (minutes < 60)
        return fill(words.minutes, {m: minutes});
    const hours = Math.floor(minutes / 60);
    if (hours < 24)
        return fill(words.hours, {h: hours, mm: String(minutes % 60).padStart(2, '0')});
    const days = Math.floor(hours / 24);
    if (days < 2)
        return fill(words.dayHours, {d: days, h: hours % 24});
    return fill(words.days, {d: days});
}

/** Heure locale « 08:05 ». */
export function formatClock(epochMs) {
    const date = new Date(epochMs);
    return `${String(date.getHours()).padStart(2, '0')}:${String(date.getMinutes()).padStart(2, '0')}`;
}

// « C:\Dev\projet » ou « \\serveur\partage » : un chemin de Windows se reconnaît à sa forme.
const WINDOWS_PATH = /^(?:[A-Za-z]:[\\/]|\\\\)/;

/** Dernier dossier d'un chemin, écrit à la façon d'Unix ou de Windows. */
export function folderOf(path) {
    if (typeof path !== 'string' || path === '')
        return '';
    // Sous Unix, la barre oblique inversée est un caractère comme un autre dans un nom de dossier.
    const separators = WINDOWS_PATH.test(path) ? /[\\/]+/ : /\/+/;
    const parts = path.split(separators).filter(part => part !== '');
    return parts.length > 0 ? parts[parts.length - 1] : '/';
}
