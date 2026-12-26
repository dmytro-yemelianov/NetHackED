//! Texts of the see-worn commands (C `invent.c` `doprwep` .. `doprinuse`
//! and `display_pickinv`'s in-use menu), of `A`'s two menus (C `do_wear.c
//! menu_remarm`) and of the menu of categories (`pickup.c query_category`).

use nethacked_types::{ItemClass, Locale};

use crate::monster_lines::parts_uk;
use crate::objnam::ObjView;
use crate::Messages;

/// The in-use menu's headings (C `inuse_headers[]`, invent.c:62).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InUse {
    /// "Inventory in use" (invent.c:3280), above the rest.
    Top,
    /// `[1]`: lit lamps and attached leashes.
    Miscellaneous,
    /// `[2]`.
    Armor,
    /// `[3]`.
    Weapons,
    /// `[4]`, or the label `doprring` and `dopramulet` pass instead.
    Accessories,
    /// `doprring`'s label for one ring.
    Ring,
    /// `doprring`'s label for two.
    Rings,
    /// `dopramulet`'s label.
    Amulet,
}

/// The categories `query_category` lists besides the classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// "All types" (pickup.c:1345).
    All,
    /// "All worn and wielded types" (pickup.c:1345), for `A`.
    AllWorn,
    /// "Unpaid items" (pickup.c:1391).
    Unpaid,
    /// "Unpaid items already used up" (pickup.c:1399).
    UsedUp,
    /// "Items known to be Blessed" (pickup.c:1410).
    Blessed,
    /// "Items known to be Cursed" (pickup.c:1417).
    Cursed,
    /// "Items known to be Uncursed" (pickup.c:1424).
    Uncursed,
    /// "Items of unknown Bless/Curse status" (pickup.c:1431).
    Unknown,
    /// "Items you just picked up" (pickup.c:1441), two or more.
    JustPicked,
}

impl Messages {
    /// C `noarmor` (invent.c:4581).
    pub fn not_wearing_any_armor(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are not wearing any armor.",
            Locale::Uk => "На вас немає жодних обладунків.",
        }
    }

    /// C `doprring` (invent.c:4645).
    pub fn not_wearing_any_rings(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are not wearing any rings.",
            Locale::Uk => "На вас немає жодної каблучки.",
        }
    }

    /// C `dopramulet` (invent.c:4682).
    pub fn not_wearing_an_amulet(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are not wearing an amulet.",
            Locale::Uk => "На вас немає амулета.",
        }
    }

    /// C `doprtool` (invent.c:4731).
    pub fn not_using_any_tools(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are not using any tools.",
            Locale::Uk => "Ви не користуєтеся жодним інструментом.",
        }
    }

    /// C `doprinuse` (invent.c:4753).
    pub fn not_wearing_or_wielding(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are not wearing or wielding anything.",
            Locale::Uk => "Ви нічого не носите й нічого не тримаєте в руках.",
        }
    }

    /// A heading of the in-use menu (C `inuse_headers[]`).
    pub fn in_use_heading(h: InUse, locale: Locale) -> &'static str {
        let (en, uk) = match h {
            InUse::Top => ("Inventory in use", "Речі у вжитку"),
            InUse::Miscellaneous => ("Miscellaneous", "Різне"),
            InUse::Armor => ("Worn Armor", "Вдягнені обладунки"),
            InUse::Weapons => ("Wielded/Readied Weapons", "Зброя в руках і напоготові"),
            InUse::Accessories => ("Accessories", "Прикраси"),
            InUse::Ring => ("Ring", "Каблучка"),
            InUse::Rings => ("Rings", "Каблучки"),
            InUse::Amulet => ("Amulet", "Амулет"),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// The in-use menu's line for empty hands (invent.c:3314): "%s %s (no
    /// weapon)" with "gloved" or "bare" and `makeplural(body_part(HAND))`.
    pub fn no_weapon_hands(gloves: bool, hands: &str, locale: Locale) -> String {
        match (locale, gloves) {
            (Locale::En, true) => format!("gloved {hands} (no weapon)"),
            (Locale::En, false) => format!("bare {hands} (no weapon)"),
            (Locale::Uk, true) => "руки в рукавицях (без зброї)".into(),
            (Locale::Uk, false) if hands == "hands" => "голі руки (без зброї)".into(),
            (Locale::Uk, false) => format!("голі {} (без зброї)", parts_uk(hands)),
        }
    }

    /// C `xprname(obj, NULL, let, dot, 0, 0)` of a carried object: "x -
    /// `<doname>`", with C's period when `dot`.
    pub fn in_use_line(letter: char, o: &ObjView, dot: bool, locale: Locale) -> String {
        let line = Messages::prinv(None, letter, o, None, locale);
        match line.strip_suffix('.') {
            Some(body) if !dot => body.to_string(),
            _ => line,
        }
    }

    /// C `let_to_name(let, unpaid, FALSE)`: the heading of a class in a list.
    /// `None` is C's `CONTAINED_SYM`, the things inside containers. Not
    /// modelled: `showsym`, the class symbol after the name
    /// (`menu_head_objsym`, an option that is off).
    // C: invent.c let_to_name
    pub fn let_to_name(class: Option<ItemClass>, unpaid: bool, locale: Locale) -> String {
        let name = match (class, locale) {
            (Some(class), _) => Self::class_name(class, locale),
            (None, Locale::En) => "Bagged/Boxed items",
            (None, Locale::Uk) => "Речі в торбах і скринях",
        };
        match (unpaid, locale) {
            (false, _) => name.into(),
            (true, Locale::En) => format!("Unpaid {name}"),
            (true, Locale::Uk) => format!("Неоплачене: {name}"),
        }
    }

    /// The name of a class in a heading (C `names[]`, invent.c:4789).
    pub fn class_name(class: ItemClass, locale: Locale) -> &'static str {
        use ItemClass as C;
        let (en, uk) = match class {
            C::Illegal => ("Illegal objects", "Недійсні предмети"),
            C::Weapon => ("Weapons", "Зброя"),
            C::Armor => ("Armor", "Обладунки"),
            C::Ring => ("Rings", "Каблучки"),
            C::Amulet => ("Amulets", "Амулети"),
            C::Tool => ("Tools", "Інструменти"),
            C::Food => ("Comestibles", "Їжа"),
            C::Potion => ("Potions", "Зілля"),
            C::Scroll => ("Scrolls", "Сувої"),
            C::Spellbook => ("Spellbooks", "Книги заклять"),
            C::Wand => ("Wands", "Жезли"),
            C::Coin => ("Coins", "Монети"),
            C::Gem => ("Gems/Stones", "Самоцвіти й камені"),
            C::Rock => ("Boulders/Statues", "Валуни й статуї"),
            C::Ball => ("Iron balls", "Залізні ядра"),
            C::Chain => ("Chains", "Ланцюги"),
            C::Venom => ("Venoms", "Отрути"),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// A row of `query_category`'s menu that is not a class.
    pub fn category_row(c: Category, locale: Locale) -> &'static str {
        let (en, uk) = match c {
            Category::All => ("All types", "Речі всіх видів"),
            Category::AllWorn => ("All worn and wielded types", "Усе вдягнене й узяте в руки"),
            Category::Unpaid => ("Unpaid items", "Неоплачені речі"),
            Category::UsedUp => (
                "Unpaid items already used up",
                "Неоплачені речі, які ви вже витратили",
            ),
            Category::Blessed => ("Items known to be Blessed", "Речі, відомі як благословенні"),
            Category::Cursed => ("Items known to be Cursed", "Речі, відомі як прокляті"),
            Category::Uncursed => ("Items known to be Uncursed", "Речі, відомі як непрокляті"),
            Category::Unknown => (
                "Items of unknown Bless/Curse status",
                "Речі з невідомим станом благословення",
            ),
            Category::JustPicked => ("Items you just picked up", "Речі, які ви щойно підібрали"),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// C `menu_remarm`'s first menu (do_wear.c:3100).
    pub fn takeoff_what_type(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "What type of things do you want to take off?",
            Locale::Uk => "Які речі ви хочете зняти?",
        }
    }

    /// C `menu_remarm`'s second menu (do_wear.c:3126).
    pub fn takeoff_what(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "What do you want to take off?",
            Locale::Uk => "Що ви хочете зняти?",
        }
    }

    /// C `menu_remarm` when the picked categories hold nothing worn
    /// (do_wear.c:3135).
    pub fn nothing_else_to_remove(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "There is nothing else you can remove or unwield.",
            Locale::Uk => "Більше немає нічого, що можна зняти чи прибрати з рук.",
        }
    }
}
