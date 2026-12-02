// Styles du chat, posés directement sur ses acteurs.
//
// Le chat n'a pas de feuille de style : quand une extension en a une, le Shell
// recharge son thème entier et redessine tout le bureau à chaque activation,
// donc à chaque déverrouillage de l'écran.

const BUTTON_BASE = 'border-radius: 10px; padding: 3px 12px; font-size: 9pt; font-weight: bold;';
const BADGE_BASE = 'font-size: 8.5pt; font-weight: bold; color: #ffffff; border-radius: 9px; ' +
    'padding: 1px 6px; text-align: center; box-shadow: 0 1px 3px rgba(0, 0, 0, 0.45);';

export const BUBBLE = 'background-color: #fffdf7; color: #2b2b33; border-radius: 16px; ' +
    'padding: 10px 14px; max-width: 300px; spacing: 4px; box-shadow: 0 3px 12px rgba(0, 0, 0, 0.35);';
export const BUBBLE_TITLE = 'font-size: 10.5pt; font-weight: bold;';
export const BUBBLE_QUOTE = 'font-size: 9.5pt; font-style: italic; color: #5b5b66;';
export const BUBBLE_ACTIONS = 'spacing: 8px; padding-top: 6px;';
export const BUBBLE_TAIL = 'background-color: #fffdf7; width: 14px; height: 14px; border-radius: 2px;';

export const BUTTON = {
    normal: `background-color: #ecebe4; color: #2b2b33; ${BUTTON_BASE}`,
    hover: `background-color: #dcdbd0; color: #2b2b33; ${BUTTON_BASE}`,
};
export const BUTTON_PRIMARY = {
    normal: `background-color: #3d7dd8; color: #ffffff; ${BUTTON_BASE}`,
    hover: `background-color: #2f6cc4; color: #ffffff; ${BUTTON_BASE}`,
};

export const BADGE = {
    urgent: `background-color: #e5484d; ${BADGE_BASE}`,
    info: `background-color: #3d7dd8; ${BADGE_BASE}`,
};

export const PROP = 'font-size: 19pt;';
export const HEART = 'font-size: 13pt;';
export const LASER = 'background-color: #ff2d2d; border-radius: 7px; width: 14px; height: 14px; ' +
    'box-shadow: 0 0 12px 3px rgba(255, 45, 45, 0.7);';
export const MENU_DETAIL = 'font-size: 9pt; padding-left: 18px;';
