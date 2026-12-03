export function oneLine(text) {
    return String(text ?? '').replace(/\s+/g, ' ').trim();
}

const isHigh = code => code >= 0xD800 && code <= 0xDBFF;
const isLow = code => code >= 0xDC00 && code <= 0xDFFF;
const HALF = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/g;

export function clip(text, max) {
    const value = String(text ?? '');
    if (value.length <= max)
        return value;
    const end = Math.max(0, max);
    return value.slice(0, end > 0 && isHigh(value.charCodeAt(end - 1)) ? end - 1 : end);
}

export function clipEnd(text, max) {
    const value = String(text ?? '');
    if (value.length <= max)
        return value;
    const start = value.length - Math.max(0, max);
    return value.slice(start < value.length && isLow(value.charCodeAt(start)) ? start + 1 : start);
}

export function wellFormed(text) {
    return String(text ?? '').replace(HALF, '\uFFFD');
}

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
    const last = sentences[sentences.length - 1];
    if (/^[?!]+$/.test(last) && sentences.length > 1)
        return `${sentences[sentences.length - 2]} ${last}`;
    return last;
}

export function lastSentence(text) {
    const lines = String(text ?? '').split('\n').map(stripMarkup).filter(line => line !== '');
    return lines.length === 0 ? '' : lastSentenceOf(lines[lines.length - 1]);
}

export function finalQuestion(text) {
    const all = String(text ?? '').split('\n');
    const lines = [];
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
    let index = lines.length - 1;
    while (index > 0 && lines[index].extra)
        index--;
    const line = lines[index].extra ? lines[lines.length - 1] : lines[index];
    const sentence = lastSentenceOf(line.text.replace(/\s*\([^()]*\)\s*$/, ''));
    return /[?？]\s*$/.test(sentence) ? sentence : '';
}

export function endsWithQuestion(text) {
    return finalQuestion(text) !== '';
}

export const FALLBACK_FORMAT = Object.freeze({
    now: 'just now', minutes: '{m} min', hours: '{h} h {mm}', dayHours: '{d} d {h} h', days: '{d} d',
    quote: Object.freeze(['“', '”']), list: ', ', detail: ': ',
});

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

export function fill(template, vars) {
    return String(template).replace(/\{(\w+)\}/g, (whole, name) => (name in vars ? String(vars[name]) : whole));
}

export function formatDuration(milliseconds, format = FALLBACK_FORMAT) {
    const words = {...FALLBACK_FORMAT, ...cleanFormat(format)};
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

export function formatClock(epochMs) {
    const date = new Date(epochMs);
    return `${String(date.getHours()).padStart(2, '0')}:${String(date.getMinutes()).padStart(2, '0')}`;
}

const WINDOWS_PATH = /^(?:[A-Za-z]:[\\/]|\\\\)/;

export function folderOf(path) {
    if (typeof path !== 'string' || path === '')
        return '';
    const separators = WINDOWS_PATH.test(path) ? /[\\/]+/ : /\/+/;
    const parts = path.split(separators).filter(part => part !== '');
    return parts.length > 0 ? parts[parts.length - 1] : '/';
}
