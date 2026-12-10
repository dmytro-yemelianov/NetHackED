import { LANG, UI } from './env.js';

export const COLS = 80;
export const ROWS = 24;

export const ROLE = { text: 0, hero: 1, monster: 2, gold: 3, item: 4, stairs: 5, door: 6, wall: 7, water: 8, message: 9, accent: 10 };
export const CLASS_ROLE = { 'c-hero': ROLE.hero, 'c-mon': ROLE.monster, 'c-gold': ROLE.gold, 'c-item': ROLE.item,
  'c-stair': ROLE.stairs, 'c-door': ROLE.door, 'c-wall': ROLE.wall, 'c-water': ROLE.water };

// Text the page draws itself (engine messages are localized by the engine).
export const STR = {
  en: {
    tagline: 'NetHackED — classic NetHack in Rust and WebAssembly',
    pick: "Shall I pick a character's role for you?",
    random: 'Random',
    pickHint: '(end with a letter; ? for help after the game starts)',
    displayKeys: 'F2 system  F3 palette  F4 effects',
    pack: 'Rule pack',
    hero: 'Hero',
    welcome: (name, align, role) => `Hello ${name}, welcome to NetHackED!  You are a ${align.toLowerCase()} ${role.toLowerCase()}.  (? for help)`,
    title: (name, role) => `${name} the ${role}`,
    more: '--More--',
    die: 'You die...  (press any key to start a new game)',
    inventory: 'Inventory',
    empty: 'Not carrying anything.',
    anyKey: '(press any key)',
    helpTitle: 'NetHackED keys   (#name runs a command by name, Esc cancels a prompt)',
    helpTail: '? this help  F2 system  F3 palette  F4 effects  (any key: next)',
    unknown: (k) => `Unknown command '${k}'.  (? for help)`,
    packFail: (e) => `Could not load pack: ${e}`,
  },
  uk: {
    tagline: 'NetHackED — класичний NetHack на Rust і WebAssembly',
    pick: 'Обрати роль персонажа замість вас?',
    random: 'Випадково',
    pickHint: '(натисніть літеру; ? — довідка після початку гри)',
    displayKeys: 'F2 система  F3 палітра  F4 ефекти',
    pack: 'Набір правил',
    hero: 'Герой',
    welcome: (name, align, role) => `Вітаємо, ${name}, у NetHackED!  Ви — ${role}, шлях: ${align.toLowerCase()}.  (? — довідка)`,
    title: (name, role) => `${name} — ${role}`,
    more: '--Далі--',
    die: 'Ви загинули...  (натисніть будь-яку клавішу, щоб почати нову гру)',
    inventory: 'Інвентар',
    empty: 'У вас нічого немає.',
    anyKey: '(натисніть будь-яку клавішу)',
    helpTitle: 'Клавіші NetHackED   (#назва — команда за назвою, Esc скасовує запит)',
    helpTail: '? довідка  F2 система  F3 палітра  F4 ефекти  (будь-яка клавіша: далі)',
    unknown: (k) => `Невідома команда '${k}'.  (? — довідка)`,
    packFail: (e) => `Не вдалося завантажити набір правил: ${e}`,
  },
}[LANG];

export const ROLES = [
  ['valkyrie', 'human'],
  ['wizard', 'human'],
  ['barbarian', 'orc'],
  ['rogue', 'human'],
  ['knight', 'dwarf'],
  ['monk', 'human'],
  ['healer', 'gnome'],
  ['tourist', 'human'],
  ['archaeologist', 'human'],
].map(([role, race]) => [role, race, UI.role[role] || role, UI.race[race] || race]);
