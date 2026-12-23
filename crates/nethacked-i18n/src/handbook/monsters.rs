//! The words of a monster's codes, for [`super`].

/// C's `AT_*` (monattk.h).
pub(super) const ATTACK_TYPE: &str = "none|passive|пасивна
claw|claw|удар лапою чи кулаком
bite|bite|укус
kick|kick|удар ногою
butt|head butt|удар головою
tuch|touch|дотик
stng|sting|жало
hugs|crushing hug|задушливі обійми
spit|spit|плювок
engl|engulf|поглинання
brea|breath|подих
expl|explodes|вибух поруч
boom|explodes when killed|вибух після смерті
gaze|gaze|погляд
tent|tentacles|щупальця
weap|weapon|зброя
magc|spells|закляття";

/// C's `AD_*` (monattk.h).
pub(super) const DAMAGE_TYPE: &str = "phys|physical|фізична шкода
magm|magic missiles|чарівні стріли
fire|fire|вогонь
cold|cold|холод
slee|sleep|сон
disn|disintegration|розпад
elec|shock|електрика
drst|poison, drains strength|отрута, висотує силу
acid|acid|кислота
blnd|blinding|осліплення
stun|stun|приголомшення
slow|slowing|сповільнення
plys|paralysis|параліч
drli|drains experience levels|висотує рівні досвіду
dren|drains magic energy|висотує магічну енергію
legs|wounds the legs|ранить ноги
ston|petrification|скам'яніння
stck|sticks to you|прилипає
sgld|steals gold|краде золото
sitm|steals an item|краде річ
sedu|seduces and steals|зваблює та обкрадає
tlpt|teleports you|телепортує вас
rust|rusts armor|іржавить обладунок
conf|confusion|сплутаність
dgst|digestion|перетравлення
heal|heals your wounds|лікує ваші рани
wrap|wraps around you|обвиває
were|lycanthropy|лікантропія
drdx|drains dexterity|висотує спритність
drco|drains constitution|висотує статуру
drin|drains intelligence|висотує інтелект
dise|disease|хвороба
dcay|decay|гниття
ssex|seduction|спокушання
halu|hallucination|галюцинації
deth|death's touch|дотик Смерті
pest|pestilence|чума
famn|famine|голод
slim|turns you into slime|перетворює на слиз
ench|removes enchantment|знімає чари
corr|corrodes armor|роз'їдає обладунок
poly|polymorph|поліморфізм
clrc|a cleric's spell|жрецьке закляття
spel|a wizard's spell|чарівницьке закляття
rbre|random breath|випадковий подих
samu|may steal the Amulet|може вкрасти Амулет
curs|random curse|випадкове прокляття";

/// C's `MR_*` (monflag.h).
pub(super) const RESISTANCE: &str = "fire|fire|вогонь
cold|cold|холод
sleep|sleep|сон
disint|disintegration|розпад
elec|shock|електрика
poison|poison|отрута
acid|acid|кислота
stone|petrification|скам'яніння";

/// C's `M1_*`, `M2_*` and `M3_*` (monflag.h).
pub(super) const MONSTER_FLAG: &str = "fly|flies or floats|літає або ширяє
swim|swims|плаває
amorphous|flows under doors|протікає під дверима
wallwalk|phases through rock|проходить крізь камінь
cling|clings to the ceiling|чіпляється за стелю
tunnel|tunnels through rock|риє тунелі в камені
needpick|needs a pick to tunnel|риє лише киркою
conceal|hides under objects|ховається під речами
hide|hides or mimics|ховається або прикидається
amphibious|survives under water|виживає під водою
breathless|does not breathe|не дихає
notake|cannot pick things up|не може піднімати речі
noeyes|has no eyes|без очей
nohands|has no hands|без рук
nolimbs|has no limbs|без кінцівок
nohead|has no head|без голови
mindless|mindless|без розуму
humanoid|humanoid|людиноподібний
animal|has an animal body|тваринне тіло
slithy|has a serpent body|зміїне тіло
unsolid|has no solid body|без твердого тіла
thick_hide|thick hide or scales|товста шкура або луска
oviparous|lays eggs|відкладає яйця
regen|regenerates|регенерує
see_invis|sees the invisible|бачить невидиме
tport|teleports|телепортується
tport_cntrl|controls its teleporting|керує своєю телепортацією
acid|acidic to eat|кислотний на смак
pois|poisonous to eat|отруйний, якщо з'їсти
carnivore|eats meat|їсть м'ясо
herbivore|eats plants|їсть рослини
omnivore|eats anything|всеїдний
metallivore|eats metal|їсть метал
nopoly|you cannot polymorph into it|у нього не можна перетворитися
undead|undead|нежить
were|lycanthrope|перевертень
human|human|людина
elf|elf|ельф
dwarf|dwarf|дворф
gnome|gnome|гном
orc|orc|орк
demon|demon|демон
merc|guard or soldier|вартовий або солдат
lord|lord of its kind|володар свого роду
prince|overlord of its kind|верховний володар свого роду
minion|servant of a god|слуга божества
giant|giant|велетень
shapeshifter|shapeshifter|змінює подобу
male|always male|завжди чоловічої статі
female|always female|завжди жіночої статі
neuter|neither male nor female|без статі
pname|has a proper name|має власне ім'я
hostile|always hostile at first|завжди спершу ворожий
peaceful|always peaceful at first|завжди спершу мирний
domestic|can be tamed with food|приручається їжею
wander|wanders|блукає
stalk|follows you between levels|переслідує між рівнями
nasty|especially nasty|особливо небезпечний
strong|strong|сильний
rockthrow|throws boulders|кидає валуни
greedy|likes gold|любить золото
jewels|likes gems|любить самоцвіти
collect|picks up weapons and food|підбирає зброю та їжу
magic|picks up magic items|підбирає чарівні речі
wantsamul|wants the Amulet|прагне Амулета
wantsbook|wants the Book|прагне Книги
wantscand|wants the Candelabrum|прагне Свічника
wantsarti|wants the quest artifact|прагне артефакта місії
waitforu|waits until it sees you|чекає, доки вас побачить
close|lets you come close|підпускає близько
covetous|covets something|жадає чогось
infravision|has infravision|має інфрачервоний зір
infravisible|seen by infravision|видимий інфрачервоним зором
displaces|moves other monsters aside|відсуває інших монстрів";

/// C's `G_*` (monflag.h).
pub(super) const GENERATION_FLAG: &str = "geno|can be genocided|піддається геноциду
sgroup|comes in small groups|приходить невеликими гуртами
lgroup|comes in large groups|приходить великими гуртами
nogen|never made at random|не з'являється випадково
nocorpse|leaves no corpse|не лишає трупа
nohell|never in Gehennom|не трапляється в Геєні
hell|only in Gehennom|лише в Геєні
uniq|unique|єдиний у своєму роді";

/// C's `MZ_*` (monflag.h).
pub(super) const SIZE: &str = "tiny|tiny|крихітний
small|small|малий
medium|medium|середній
human|human-sized|завбільшки з людину
large|large|великий
huge|huge|величезний
gigantic|gigantic|велетенський";

/// C's `MS_*` (monflag.h).
pub(super) const SOUND: &str = "silent|silent|мовчить
bark|barks|гавкає
mew|mews|нявкає
roar|roars|реве
bellow|bellows|трубно реве
growl|growls|гарчить
sqeek|squeaks|пищить
sqawk|squawks|скрекоче
chirp|chirps|цвірінькає
hiss|hisses|шипить
buzz|buzzes|дзижчить
grunt|grunts|бурчить
neigh|neighs|ірже
moo|moos|мукає
wail|wails|голосить
gurgle|gurgles|булькає
burble|burbles|белькоче
trumpet|trumpets|сурмить
shriek|shrieks|верещить
bones|rattles its bones|торохтить кістками
laugh|laughs|сміється
mumble|mumbles|мимрить
imitate|imitates others|наслідує голоси
were|lycanthrope in human form|перевертень у людській подобі
orc|speaks as an orc|говорить по-орківськи
humanoid|talks|розмовляє
arrest|arrests you|заарештовує
soldier|soldier's talk|солдатські вигуки
guard|a vault guard's talk|мова вартового скарбниці
djinni|a djinni's talk|мова джина
nurse|a nurse's talk|мова медсестри
seduce|seductive talk|спокусливі промови
vampire|a vampire's talk|мова вампіра
bribe|asks for money|вимагає грошей
cuss|curses at you|лається
rider|a Rider's talk|мова Вершника
leader|your quest leader's talk|мова проводиря місії
nemesis|your nemesis's talk|мова заклятого ворога
guardian|a quest guardian's talk|мова вартових проводиря
sell|a shopkeeper's talk|мова крамаря
oracle|gives consultations|дає поради оракула
priest|a priest's talk|мова жерця
spell|casts spells|чаклує
boast|boasts|вихваляється
groan|groans|стогне";
