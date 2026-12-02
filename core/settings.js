// Fusion des réglages et des phrases de Jonas avec ceux livrés. Tolérante : une
// valeur absente, du mauvais type ou hors bornes laisse la valeur livrée en place,
// pour qu'une faute de frappe dans un fichier ne rende jamais le chat bavard ou muet.
// Aucune dépendance : ce fichier se teste dans un terminal.

const DAY = 86400000;
const BOUNDS = {
    size: [48, 512], height: [80, 600], marginRight: [0, 4000], marginBottom: [0, 4000], dozeMs: [0, 3600000],
    settleMs: [0, 10000], gapMs: [0, 60000],
    bubbleMs: [500, 120000], bubbleMsPerChar: [0, 1000], bubbleMaxMs: [500, 300000], stickyMaxMs: [1000, 3600000],
    staleMs: [1000, DAY], doneFreshMs: [1000, DAY], doneRestMs: [1000, DAY],
    forgottenMs: [60000, 30 * DAY], forgottenGapMs: [0, 30 * DAY],
    quotaHigh: [1, 100], contextHigh: [1, 100],
    playIdleStopMs: [1000, 600000], playMaxMs: [1000, 3600000], animationBudgetMs: [0, 3600000],
};
const LISTS = {remind: [1000, DAY], quotaSteps: [1, 100]};

function isObject(value) {
    return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function numbers(value, [low, high]) {
    return Array.isArray(value) &&
        value.every(item => typeof item === 'number' && Number.isFinite(item) && item >= low && item <= high);
}

/** Réglages de Jonas par-dessus ceux livrés. */
export function mergeSettings(defaults, user) {
    const merged = {...defaults};
    for (const key of Object.keys(LISTS)) {
        if (isObject(defaults[key]))
            merged[key] = {...defaults[key]};
    }
    if (!isObject(user))
        return merged;
    for (const [key, value] of Object.entries(user)) {
        if (!(key in defaults))
            continue;
        const expected = defaults[key];
        if (key in LISTS) {
            // Groupes de listes de nombres : délais de relance, seuils de quota.
            if (!isObject(value) || !isObject(expected))
                continue;
            for (const name of Object.keys(expected)) {
                if (numbers(value[name], LISTS[key]))
                    merged[key][name] = [...value[name]];
            }
        } else if (Array.isArray(expected)) {
            if (numbers(value, [1, 100]))
                merged[key] = [...value];
        } else if (typeof expected === 'number') {
            if (typeof value !== 'number' || !Number.isFinite(value) || value < 0)
                continue;
            const [low, high] = BOUNDS[key] ?? [0, Number.MAX_SAFE_INTEGER];
            merged[key] = Math.min(high, Math.max(low, value));
        } else if (typeof expected === 'string') {
            if (typeof value === 'string' && value !== '')
                merged[key] = value;
        }
    }
    return merged;
}

/**
 * Phrases de Jonas par-dessus celles livrées, situation par situation. Une phrase
 * peut être donnée seule ou en liste de variantes ; les textes vides sont ignorés.
 */
export function mergePhrases(base, user) {
    const merged = {...base};
    if (!isObject(user))
        return merged;
    for (const [group, entries] of Object.entries(user)) {
        if (!isObject(entries))
            continue;
        const plain = ['labels', 'reasons', 'buttons', 'health'].includes(group);
        merged[group] = {...(isObject(base[group]) ? base[group] : {})};
        for (const [key, value] of Object.entries(entries)) {
            if (plain) {
                if (typeof value === 'string' && value !== '')
                    merged[group][key] = value;
                continue;
            }
            const texts = (Array.isArray(value) ? value : [value])
                .filter(text => typeof text === 'string' && text.trim() !== '');
            if (texts.length > 0)
                merged[group][key] = texts;
        }
    }
    return merged;
}
