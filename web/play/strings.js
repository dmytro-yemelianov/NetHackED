import { LANG, UI } from './env.js';

export const COLS = 80;
export const ROWS = 24;

export const ROLE = { text: 0, hero: 1, monster: 2, gold: 3, item: 4, stairs: 5, door: 6, wall: 7, water: 8, message: 9, accent: 10, dim: 11 };

// Text the page draws itself (engine messages are localized by the engine).
export const STR = {
  en: {
    tagline: 'NetHackED — classic NetHack in Rust and WebAssembly',
    pick: "Shall I pick a character's role for you?",
    random: 'Random',
    pet: 'Pet',
    pets: { '': 'by the role', dog: 'little dog', cat: 'kitten', horse: 'pony', none: 'none' },
    pickHint: '(end with a letter; ? for help after the game starts)',
    displayKeys: 'F2 system  F3 palette  F4 effects  F6 first person',
    fp: 'First person',
    fpMap: 'Map',
    fpFail: 'The first-person view could not be loaded.',
    pack: 'Rule pack',
    hero: 'Hero',
    ended: '(d: save the dumplog; any other key: start a new game)',
    cont: 'Continue',
    inventory: 'Inventory',
    anyKey: '(press any key)',
    count: (n) => `Count: ${n}`,
    search: 'Search for: ',
    pageOf: (n, m) => `(${n} of ${m})`,
    bar: {
      page: 'Page', ok: 'OK', esc: 'Esc', more: 'More', here: 'Here', yes: 'Yes', no: 'No', quit: 'Quit', all: 'All',
      chat: 'Talk', run: 'Run', travel: 'Travel', retravel: 'Resume', inventorybill: 'Bill',
      inventory: 'Items', pickup: 'Take', drop: 'Drop', pay: 'Pay',
    },
    helpTitle: 'NetHackED keys   (#name runs a command by name, Esc cancels a prompt)',
    helpTail: '? this help  F2 system  F3 palette  F4 effects  F8 turn counter  F9 experience  (any key: next)',
    unknown: (k) => `Unknown command '${k}'.  (? for help)`,
    packFail: (e) => `Could not load pack: ${e}`,
    saveFail: (e) => `Could not store the save: ${e}`,
  },
  uk: {
    tagline: 'NetHackED — класичний NetHack на Rust і WebAssembly',
    pick: 'Обрати роль персонажа замість вас?',
    random: 'Випадково',
    pet: 'Улюбленець',
    pets: { '': 'за роллю', dog: 'цуценя', cat: 'кошеня', horse: 'поні', none: 'жодного' },
    pickHint: '(натисніть літеру; ? — довідка після початку гри)',
    displayKeys: 'F2 система  F3 палітра  F4 ефекти  F6 від першої особи',
    fp: 'Від першої особи',
    fpMap: 'Карта',
    fpFail: 'Не вдалося завантажити вид від першої особи.',
    pack: 'Набір правил',
    hero: 'Герой',
    ended: '(d: зберегти дамплог; будь-яка інша клавіша: нова гра)',
    cont: 'Продовжити',
    inventory: 'Інвентар',
    anyKey: '(натисніть будь-яку клавішу)',
    count: (n) => `Кількість: ${n}`,
    search: 'Шукати: ',
    pageOf: (n, m) => `(${n} з ${m})`,
    bar: {
      page: 'Сторінка', ok: 'OK', esc: 'Esc', more: 'Далі', here: 'Тут', yes: 'Так', no: 'Ні', quit: 'Вийти', all: 'Усе',
      chat: 'Говорити', run: 'Бігти', travel: 'Іти', retravel: 'Далі йти', inventorybill: 'Рахунок',
      inventory: 'Речі', pickup: 'Підняти', drop: 'Кинути', pay: 'Платити',
    },
    helpTitle: 'Клавіші NetHackED   (#назва — команда за назвою, Esc скасовує запит)',
    helpTail: '? довідка  F2 система  F3 палітра  F4 ефекти  F8 лічильник ходів  F9 досвід  (будь-яка клавіша: далі)',
    unknown: (k) => `Невідома команда '${k}'.  (? — довідка)`,
    packFail: (e) => `Не вдалося завантажити набір правил: ${e}`,
    saveFail: (e) => `Не вдалося зберегти гру: ${e}`,
  },
}[LANG];

// The starting pet the form offers (C `pettype`); '' is C's default.
export const PETS = ['', 'dog', 'cat', 'horse', 'none'];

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
