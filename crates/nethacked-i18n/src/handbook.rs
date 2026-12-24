//! The words of the handbook (H1): a label for every code its data shows.
//! A code is C's name without its prefix, lowercase, as `data/nethack-5.0`
//! writes it; a dungeon and a level are named as `dungeon.lua` names them.
//! The words are written by hand and wait for a person's check.

use nethacked_types::Locale;

use monsters::{ATTACK_TYPE, DAMAGE_TYPE, GENERATION_FLAG, MONSTER_FLAG, RESISTANCE, SIZE, SOUND};

mod monsters;

/// The flags of C's `objects[]` (objclass.h).
const OBJECT_FLAG: &str = "name_known|name known from the start|назва відома одразу
mergeable|stacks|складається в стос
uses_known|its state can be learned|стан можна дізнатися
charged|has charges or enchantment|має заряди або чари
bimanual|two-handed|дворучна річ
magic|magical|чарівна річ
tough|hard to destroy|міцна річ
unique|unique|єдина у своєму роді
no_wish|cannot be wished for|не можна побажати
container|container|вмістище";

/// C's `SPFX_*` (artifact.h).
const ARTIFACT_POWER: &str = "nogen|never made at random nor given by the gods|не з'являється випадково і не дарується богами
restr|cannot be made by naming|не створюється називанням
intel|intelligent|наділений розумом
speak|can speak|вміє говорити
seek|helps you search|допомагає шукати
warn|warns of danger|попереджає про небезпеку
attk|special attack|особлива атака
defn|special defence|особливий захист
drli|drains levels from monsters|висотує рівні в монстрів
search|helps searching|покращує пошук
behead|beheads|відтинає голови
halres|blocks hallucination|захищає від галюцинацій
esp|telepathy|телепатія
stlth|stealth|непомітність
regen|regeneration|регенерація
eregen|energy regeneration|відновлення енергії
hspdam|halves spell damage|удвічі менша шкода від заклять
hphdam|halves physical damage|удвічі менша фізична шкода
tctrl|teleport control|керування телепортацією
luck|adds luck|додає удачі
dmons|bonus against one kind of monster|сильніший проти одного виду монстрів
dclas|bonus against a class of monsters|сильніший проти класу монстрів
dflag2|bonus against a sort of monsters|сильніший проти групи монстрів
dalign|bonus against other alignments|сильніший проти іншого світогляду
xray|X-ray vision|рентгенівський зір
reflect|reflection|відбиття
protect|protection|захист";

/// The powers `#invoke` works (artilist.h).
const INVOKE: &str = "banish|banishes demons|виганяє демонів
blinding_ray|ray of blinding light|сліпучий промінь
charge_obj|charges an item|заряджає річ
conflict|causes conflict|сіє розбрат
create_ammo|creates ammunition|створює набої
create_portal|opens a portal|відкриває портал
energy_boost|restores energy|відновлює енергію
enlightening|enlightenment|просвітлення
firestorm|storm of fire|вогняна буря
fling_poison|flings poison|жбурляє отруту
healing|healing|зцілення
invis|invisibility|невидимість
lev_tele|level teleport|телепортація між рівнями
levitation|levitation|левітація
snowstorm|snowstorm|снігова буря
untrap|disarms traps|знешкоджує пастки";

/// C's properties (prop.h) that an object gives.
const PROPERTY: &str = "clairvoyant|clairvoyance|ясновидіння
warning|warning|чуття небезпеки
telepat|telepathy|телепатія
antimagic|magic resistance|опір магії
reflecting|reflection|відбиття
fire_res|fire resistance|опір вогню
cold_res|cold resistance|опір холоду
sleep_res|sleep resistance|опір сну
disint_res|disintegration resistance|опір розпаду
shock_res|shock resistance|опір електриці
poison_res|poison resistance|опір отруті
acid_res|acid resistance|опір кислоті
drain_res|drain resistance|опір висотуванню
stealth|stealth|непомітність
protection|protection|захист
invis|invisibility|невидимість
displaced|displacement|зміщення образу
fumbling|fumbling|незграбність
fast|speed|швидкість
wwalking|walking on water|ходіння по воді
jumping|jumping|стрибки
levitation|levitation|левітація
adorned|adornment|прикраса, додає харизми
regeneration|regeneration|регенерація
searching|searching|пошук
fixed_abil|keeps your attributes|зберігає характеристики
hunger|hunger|посилений голод
aggravate_monster|aggravates monsters|дратує монстрів
conflict|conflict|розбрат
free_action|free action|свобода рухів
slow_digestion|slow digestion|повільне травлення
teleport|teleportation|телепортація
teleport_control|teleport control|керування телепортацією
polymorph|polymorph|поліморфізм
polymorph_control|polymorph control|керування поліморфізмом
see_invis|sees the invisible|бачення невидимого
prot_from_shape_changers|protection from shape changers|захист від перевертнів
lifesaved|life saving|порятунок життя
strangled|strangulation|задуха
sleepy|restful sleep|неспокійна сонливість
unchanging|unchanging|незмінність
magical_breathing|magical breathing|чарівне дихання
flying|flight|політ
blinded|blindness|сліпота
confusion|confusion|сплутаність
halluc|hallucination|галюцинації
strength|strength|сила";

/// C's `enum obj_material_types` (objclass.h).
const MATERIAL: &str = "liquid|liquid|рідина
wax|wax|віск
veggy|vegetable|рослинна речовина
flesh|flesh|плоть
paper|paper|папір
cloth|cloth|тканина
leather|leather|шкіра
wood|wood|дерево
bone|bone|кістка
dragon_hide|dragon hide|драконяча шкура
iron|iron|залізо
metal|metal|метал
copper|copper|мідь
silver|silver|срібло
gold|gold|золото
platinum|platinum|платина
mithril|mithril|мітрил
plastic|plastic|пластик
glass|glass|скло
gemstone|gemstone|самоцвіт
mineral|mineral|мінерал";

/// C's `CLR_*` (color.h).
const COLOR: &str = "black|black|чорний
red|red|червоний
green|green|зелений
brown|brown|коричневий
blue|blue|синій
magenta|magenta|пурпуровий
cyan|cyan|блакитний
gray|gray|сірий
orange|orange|помаранчевий
bright_green|bright green|яскраво-зелений
yellow|yellow|жовтий
bright_blue|bright blue|яскраво-синій
bright_magenta|bright magenta|яскраво-пурпуровий
bright_cyan|bright cyan|яскраво-блакитний
white|white|білий";

/// C's `P_*` (skills.h).
const SKILL: &str = "dagger|dagger|кинджали
knife|knife|ножі
axe|axe|сокири
pick_axe|pick-axe|кирки
short_sword|short sword|короткі мечі
broad_sword|broad sword|широкі мечі
long_sword|long sword|довгі мечі
two_handed_sword|two-handed sword|дворучні мечі
saber|saber|шаблі
club|club|кийки
mace|mace|булави
morning_star|morning star|моргенштерни
flail|flail|ціпи
hammer|hammer|молоти
quarterstaff|quarterstaff|посохи
polearms|polearms|древкова зброя
spear|spear|списи
trident|trident|тризуби
lance|lance|кавалерійські списи
bow|bow|луки
sling|sling|пращі
crossbow|crossbow|арбалети
dart|dart|дротики
shuriken|shuriken|сюрікени
boomerang|boomerang|бумеранги
whip|whip|батоги
unicorn_horn|unicorn horn|роги єдинорога
attack_spell|attack spells|бойові закляття
healing_spell|healing spells|цілющі закляття
divination_spell|divination spells|закляття прозріння
enchantment_spell|enchantment spells|закляття чарування
cleric_spell|clerical spells|жрецькі закляття
escape_spell|escape spells|закляття втечі
matter_spell|matter spells|закляття матерії";

/// How a weapon hits and how a wand or spell goes (objclass.h).
const DIRECTION: &str = "pierce|piercing|колить
slash|slashing|рубає
whack|bludgeoning|б'є
ray|ray|промінь
nodir|not aimed|без напрямку
immediate|beam|спрямована дія";

/// C's `ARM_*` (objclass.h).
const ARMOR_SLOT: &str = "suit|body armor|обладунок
shield|shield|щит
helm|helm|шолом
gloves|gloves|рукавиці
boots|boots|чоботи
cloak|cloak|плащ
shirt|shirt|сорочка";

/// C's `A_*` alignments (align.h).
const ALIGNMENT: &str = "lawful|lawful|праведний
neutral|neutral|нейтральний
chaotic|chaotic|хаотичний
none|unaligned|нейтральний до богів";

/// C's roles (role.c), by `roles.toml`'s id.
const ROLE: &str = "ARCHEOLOGIST|Archeologist|Археолог
BARBARIAN|Barbarian|Варвар
CAVE_DWELLER|Cave Dweller|Печерна людина
HEALER|Healer|Цілитель
KNIGHT|Knight|Лицар
MONK|Monk|Чернець
CLERIC|Cleric|Жрець
ROGUE|Rogue|Розбійник
RANGER|Ranger|Рейнджер
SAMURAI|Samurai|Самурай
TOURIST|Tourist|Турист
VALKYRIE|Valkyrie|Валькірія
WIZARD|Wizard|Чарівник";

/// C's races (role.c), by `races.toml`'s id.
const RACE: &str = "HUMAN|human|людина
ELF|elf|ельф
DWARF|dwarf|дворф
GNOME|gnome|гном
ORC|orc|орк";

/// The dungeons of `dungeon.lua`.
const DUNGEON: &str = "The Dungeons of Doom|The Dungeons of Doom|Підземелля Приречення
Gehennom|Gehennom|Геєна
The Gnomish Mines|The Gnomish Mines|Гномські копальні
The Quest|The Quest|Місія
Sokoban|Sokoban|Сокобан
Fort Ludios|Fort Ludios|Форт Лудіос
Vlad's Tower|Vlad's Tower|Вежа Влада
The Elemental Planes|The Elemental Planes|Площини стихій
The Tutorial|The Tutorial|Навчання";

/// The special levels of `dungeon.lua`.
const LEVEL: &str = "rogue|Rogue level|Рівень у стилі Rogue
oracle|Oracle|Оракул
bigrm|Big room|Велика зала
medusa|Medusa's lair|Лігво Медузи
castle|Castle|Замок
valley|Valley of the Dead|Долина мертвих
sanctum|Moloch's Sanctum|Святилище Молоха
juiblex|Juiblex's swamp|Болото Джуйблекса
baalz|Baalzebub's lair|Лігво Ваалзевула
asmodeus|Asmodeus' lair|Лігво Асмодея
orcus|Orcus Town|Місто Орка
wizard1|Wizard's Tower, top|Вежа Чарівника, верх
wizard2|Wizard's Tower, middle|Вежа Чарівника, середина
wizard3|Wizard's Tower, bottom|Вежа Чарівника, низ
fakewiz1|Decoy tower 1|Хибна вежа 1
fakewiz2|Decoy tower 2|Хибна вежа 2
minetn|Mine town|Містечко копалень
minend|Bottom of the Mines|Дно копалень
x-strt|Quest home|Дім місії
x-loca|Quest locate level|Проміжний рівень місії
x-goal|Quest goal|Мета місії
soko1|Sokoban, last floor|Сокобан, останній поверх
soko2|Sokoban, third floor|Сокобан, третій поверх
soko3|Sokoban, second floor|Сокобан, другий поверх
soko4|Sokoban, first floor|Сокобан, перший поверх
knox|Fort Ludios|Форт Лудіос
tower1|Vlad's Tower, top|Вежа Влада, верх
tower2|Vlad's Tower, middle|Вежа Влада, середина
tower3|Vlad's Tower, bottom|Вежа Влада, низ
astral|Astral Plane|Астральна площина
water|Plane of Water|Площина води
fire|Plane of Fire|Площина вогню
air|Plane of Air|Площина повітря
earth|Plane of Earth|Площина землі
tut-1|Tutorial, part 1|Навчання, частина 1
tut-2|Tutorial, part 2|Навчання, частина 2";

/// Every group of codes, by the name the handbook's data gives it.
const GROUPS: [(&str, &str); 21] = [
    ("attack_type", ATTACK_TYPE),
    ("damage_type", DAMAGE_TYPE),
    ("resistance", RESISTANCE),
    ("monster_flag", MONSTER_FLAG),
    ("generation_flag", GENERATION_FLAG),
    ("object_flag", OBJECT_FLAG),
    ("artifact_power", ARTIFACT_POWER),
    ("invoke", INVOKE),
    ("property", PROPERTY),
    ("material", MATERIAL),
    ("color", COLOR),
    ("size", SIZE),
    ("sound", SOUND),
    ("skill", SKILL),
    ("direction", DIRECTION),
    ("armor_slot", ARMOR_SLOT),
    ("alignment", ALIGNMENT),
    ("role", ROLE),
    ("race", RACE),
    ("dungeon", DUNGEON),
    ("level", LEVEL),
];

/// One code of the handbook's data and its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Word {
    pub group: &'static str,
    pub code: &'static str,
    en: &'static str,
    uk: &'static str,
}

impl Word {
    pub fn text(&self, locale: Locale) -> &'static str {
        match locale {
            Locale::En => self.en,
            Locale::Uk => self.uk,
        }
    }
}

/// Every word, group by group.
pub fn words() -> impl Iterator<Item = Word> {
    GROUPS.iter().flat_map(|&(group, table)| {
        table.lines().filter_map(move |line| {
            let (code, rest) = line.split_once('|')?;
            let (en, uk) = rest.split_once('|')?;
            Some(Word {
                group,
                code,
                en,
                uk,
            })
        })
    })
}

/// The words of `code` in `group`; none for a code the group lacks.
pub fn word(group: &str, code: &str) -> Option<Word> {
    words().find(|w| w.group == group && w.code == code)
}
