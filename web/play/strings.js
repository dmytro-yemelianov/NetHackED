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
    unpaid: (n) => ` (unpaid, ${n} zorkmids)`,
    buc: { Blessed: 'blessed ', Cursed: 'cursed ' },
    nothingTo: (verb) => `You don't have anything to ${verb}.`,
    whatTo: (verb, last) => `What do you want to ${verb}? [a-${last} or ?*]`,
    noObject: "You don't have that object.",
    never: 'Never mind.',
    direction: 'In what direction?',
    strangeDir: 'What a strange direction!',
    engrave: 'What do you want to write in the dust here? ',
    unknown: (k) => `Unknown command '${k}'.  (? for help)`,
    packFail: (e) => `Could not load pack: ${e}`,
    verbs: { eat: 'eat', quaff: 'drink', read: 'read', wield: 'wield', drop: 'drop', apply: 'use or apply', rub: 'rub', sacrifice: 'sacrifice' },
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
    unpaid: (n) => ` (не оплачено, ${n} золотих)`,
    buc: { Blessed: 'благословенний ', Cursed: 'проклятий ' },
    nothingTo: (verb) => `У вас немає нічого, що можна ${verb}.`,
    whatTo: (verb, last) => `Що ви хочете ${verb}? [a-${last} або ?*]`,
    noObject: 'У вас немає такого предмета.',
    never: 'Гаразд, не треба.',
    direction: 'У якому напрямку?',
    strangeDir: 'Дивний напрямок!',
    engrave: 'Що ви хочете написати в пилу тут? ',
    unknown: (k) => `Невідома команда '${k}'.  (? — довідка)`,
    packFail: (e) => `Не вдалося завантажити набір правил: ${e}`,
    verbs: { eat: "з'їсти", quaff: 'випити', read: 'прочитати', wield: 'взяти в руки', drop: 'викинути', apply: 'застосувати', rub: 'потерти', sacrifice: 'принести в жертву' },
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

export const HELP_UK = [
  'Клавіші NetHackED',
  '',
  ' y k u    рух: h j k l y u b n (або стрілки)',
  '  \\|/     .  чекати        s  шукати        ,  підняти',
  ' h-.-l    <  вгору         >  вниз          i  інвентар',
  '  /|\\     e  їсти          q  пити          r  читати',
  ' b j n    w  зброя         d  викинути      a  застосувати',
  '          R  потерти       x  закляття      z  жезл',
  '          f  стріляти      F  копнути       E  написати',
  '          p  платити       P  молитися      S  жертва',
  '          ?  довідка       Esc скасовує запит',
  '          F2 система       F3 палітра       F4 ефекти',
  '',
  'Параметри URL: ?pack=hard-mode  ?lang=uk  ?seed=42',
  '',
  '(натисніть будь-яку клавішу)',
];

export const HELP_EN = [
  'NetHackED keys',
  '',
  ' y k u    move: h j k l y u b n (or arrow keys)',
  '  \\|/     .  wait          s  search        ,  pick up',
  ' h-.-l    <  go up         >  go down       i  inventory',
  '  /|\\     e  eat           q  quaff         r  read',
  ' b j n    w  wield         d  drop          a  apply',
  '          R  rub           x  cast          z  zap',
  '          f  fire          F  kick          E  engrave',
  '          p  pay           P  pray          S  sacrifice',
  '          ?  this help     Esc cancels a prompt',
  '          F2 system        F3 palette       F4 effects',
  '',
  'URL options: ?pack=hard-mode  ?lang=uk  ?seed=42',
  '',
  '(press any key)',
];
export const HELP = LANG === 'uk' ? HELP_UK : HELP_EN;
