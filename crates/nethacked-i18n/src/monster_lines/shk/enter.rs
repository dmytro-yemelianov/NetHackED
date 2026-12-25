//! The lines of a shop entered (C shk.c `u_entered_shop`) and of the special rooms (C
//! hack.c `check_special_room`).

use nethacked_types::Locale;

use super::plur;
use crate::Messages;

impl Messages {
    /// C `u_entered_shop` (shk.c:800): "%s senses your presence."
    pub fn shk_senses_presence(shk: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} senses your presence."),
            Locale::Uk => format!("{shk} відчуває вашу присутність."),
        }
    }

    /// C `u_entered_shop` (shk.c:803), with the quotes of `verbalize`.
    pub fn shk_invisible_not_welcome(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"Invisible customers are not welcome!\"",
            Locale::Uk => "«Невидимим покупцям тут не раді!»",
        }
    }

    /// C `u_entered_shop` (shk.c:805): "%s stands firm as if %s knows you are there."
    pub fn shk_stands_firm(shk: &str, he: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} stands firm as if {he} knows you are there."),
            Locale::Uk => format!("{shk} стоїть непохитно, ніби знає, що ви тут."),
        }
    }

    /// C `u_entered_shop` (shk.c:816): "So, %s, you dare return to %s %s?!" with the
    /// shopkeeper's `s_suffix` name and the shop's type.
    pub fn shk_dare_return(plname: &str, shks: &str, shtype: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("\"So, {plname}, you dare return to {shks} {shtype}?!\""),
            Locale::Uk => format!("«Отже, {plname}, ви насмілились повернутися до {shtype}?!»"),
        }
    }

    /// C `u_entered_shop` (shk.c:819): "%s seems %s over your return to %s %s!"
    pub fn shk_seems_angry_return(
        shk: &str,
        angry: &str,
        his: &str,
        shtype: &str,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => format!("{shk} seems {angry} over your return to {his} {shtype}!"),
            Locale::Uk => format!("{shk}, схоже, {angry} через ваше повернення до {shtype}!"),
        }
    }

    /// C `u_entered_shop` (shk.c:826): "Back again, %s?  I've got my %s on you."
    pub fn shk_back_again(plname: &str, eye: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("\"Back again, {plname}?  I've got my {eye} on you.\""),
            Locale::Uk => format!("«Знову ви, {plname}? Я за вами стежу.»"),
        }
    }

    /// C `u_entered_shop` (shk.c:829): "The atmosphere at %s %s seems unwelcoming."
    pub fn shk_atmosphere_unwelcoming(shks: &str, shtype: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The atmosphere at {shks} {shtype} seems unwelcoming."),
            Locale::Uk => format!("Атмосфера в {shtype} здається неприязною."),
        }
    }

    /// C `u_entered_shop` (shk.c:835): "%s mutters imprecations against shoplifters."
    pub fn shk_mutters_imprecations(shk: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} mutters imprecations against shoplifters."),
            Locale::Uk => format!("{shk} бурмоче прокльони на адресу крадіїв."),
        }
    }

    /// C `u_entered_shop` (shk.c:838): "%s is combing through %s inventory list."
    pub fn shk_combing_inventory(shk: &str, his: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} is combing through {his} inventory list."),
            Locale::Uk => format!("{shk} перебирає свій список товарів."),
        }
    }

    /// C `u_entered_shop` (shk.c:844): "%s, %s!  Welcome%s to %s %s!", " again" from the
    /// second visit on.
    pub fn shk_welcome(
        hello: &str,
        plname: &str,
        again: bool,
        shks: &str,
        shtype: &str,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let again = if again { " again" } else { "" };
                format!("\"{hello}, {plname}!  Welcome{again} to {shks} {shtype}!\"")
            }
            Locale::Uk => {
                let again = if again { " знову" } else { "" };
                format!("«{hello}, {plname}! Ласкаво просимо{again} до {shtype} ({shks})!»")
            }
        }
    }

    /// C `u_entered_shop` (shk.c:848): "You enter %s %s%s!"
    pub fn shk_you_enter(shks: &str, shtype: &str, again: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let again = if again { " again" } else { "" };
                format!("You enter {shks} {shtype}{again}!")
            }
            Locale::Uk => {
                let again = if again { " знову" } else { "" };
                format!("Ви{again} заходите до {shtype} ({shks})!")
            }
        }
    }

    /// C `u_entered_shop` (shk.c:865-874): the digging tool the hero carries: "digging
    /// tool" of both kinds, else "pick-axe" or "mattock".
    pub fn shk_dig_tool(pick: bool, mattock: bool, locale: Locale) -> &'static str {
        match (locale, pick, mattock) {
            (Locale::En, true, true) => "digging tool",
            (Locale::En, true, false) => "pick-axe",
            (Locale::En, false, _) => "mattock",
            (Locale::Uk, true, true) => "знаряддя для копання",
            (Locale::Uk, true, false) => "кайло",
            (Locale::Uk, false, _) => "мотику",
        }
    }

    /// C `u_entered_shop` (shk.c:884): "Will you please leave your %s%s outside?" or
    /// "Leave the %s%s outside." of the digging `tool`, `cnt` of them.
    pub fn shk_leave_tool_outside(tool: &str, cnt: i64, not_upset: bool, locale: Locale) -> String {
        let s = plur(cnt);
        match (locale, not_upset) {
            (Locale::En, true) => format!("\"Will you please leave your {tool}{s} outside?\""),
            (Locale::En, false) => format!("\"Leave the {tool}{s} outside.\""),
            (Locale::Uk, true) => format!("«Залиште, будь ласка, {tool}{s} надворі.»"),
            (Locale::Uk, false) => format!("«Залиште {tool}{s} надворі.»"),
        }
    }

    /// C `u_entered_shop` (shk.c:889): "%s is hesitant to let you in with your %s%s." or
    /// "%s refuses to let you in with your %s%s."
    pub fn shk_hesitant_tool(
        shk: &str,
        not_upset: bool,
        tool: &str,
        cnt: i64,
        locale: Locale,
    ) -> String {
        let s = plur(cnt);
        match (locale, not_upset) {
            (Locale::En, true) => format!("{shk} is hesitant to let you in with your {tool}{s}."),
            (Locale::En, false) => format!("{shk} refuses to let you in with your {tool}{s}."),
            (Locale::Uk, true) => format!("{shk} вагається, чи впустити вас із {tool}{s}."),
            (Locale::Uk, false) => format!("{shk} не впускає вас із {tool}{s}."),
        }
    }

    /// C `u_entered_shop` (shk.c:898): "Will you please leave %s outside?" or "Leave %s
    /// outside." of the steed.
    pub fn shk_leave_steed_outside(steed: &str, not_upset: bool, locale: Locale) -> String {
        match (locale, not_upset) {
            (Locale::En, true) => format!("\"Will you please leave {steed} outside?\""),
            (Locale::En, false) => format!("\"Leave {steed} outside.\""),
            (Locale::Uk, true) => format!("«Залиште, будь ласка, {steed} надворі.»"),
            (Locale::Uk, false) => format!("«Залиште {steed} надворі.»"),
        }
    }

    /// C `u_entered_shop` (shk.c:902): "%s doesn't want to let you in while you're riding
    /// %s." or "%s refuses to let you in while you're riding %s."
    pub fn shk_refuses_steed(shk: &str, not_upset: bool, steed: &str, locale: Locale) -> String {
        match (locale, not_upset) {
            (Locale::En, true) => {
                format!("{shk} doesn't want to let you in while you're riding {steed}.")
            }
            (Locale::En, false) => {
                format!("{shk} refuses to let you in while you're riding {steed}.")
            }
            (Locale::Uk, true) => format!("{shk} не хоче впускати вас верхи на {steed}."),
            (Locale::Uk, false) => format!("{shk} не впускає вас верхи на {steed}."),
        }
    }

    /// C `check_special_room` (hack.c:3671): "Welcome to David's treasure zoo!"
    pub fn room_zoo(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Welcome to David's treasure zoo!",
            Locale::Uk => "Ласкаво просимо до скарбниці-звіринця Давида!",
        }
    }

    /// C `check_special_room` (hack.c:3674): "It %s rather %s down here.", felt when blind.
    pub fn room_swamp(blind: bool, locale: Locale) -> &'static str {
        match (locale, blind) {
            (Locale::En, true) => "It feels rather humid down here.",
            (Locale::En, false) => "It looks rather muddy down here.",
            (Locale::Uk, true) => "Тут доволі волого.",
            (Locale::Uk, false) => "Тут доволі багнисто.",
        }
    }

    /// C `check_special_room` (hack.c:3678): "You enter an opulent%s room!", " throne"
    /// when there is one.
    pub fn room_court(throne: bool, locale: Locale) -> &'static str {
        match (locale, throne) {
            (Locale::En, true) => "You enter an opulent throne room!",
            (Locale::En, false) => "You enter an opulent room!",
            (Locale::Uk, true) => "Ви заходите до розкішної тронної зали!",
            (Locale::Uk, false) => "Ви заходите до розкішної зали!",
        }
    }

    /// C `check_special_room` (hack.c:3683): "You enter a leprechaun hall!"
    pub fn room_leprehall(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You enter a leprechaun hall!",
            Locale::Uk => "Ви заходите до зали лепреконів!",
        }
    }

    /// C `check_special_room` (hack.c:3691): "You have an uncanny feeling..."
    pub fn room_morgue(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have an uncanny feeling...",
            Locale::Uk => "Вас охоплює моторошне відчуття...",
        }
    }

    /// C `check_special_room` (hack.c:3689): "Run away!  Run away!" at midnight, with
    /// the verb of how the hero moves.
    pub fn room_morgue_midnight(run: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{run} away!  {run} away!"),
            Locale::Uk => "Тікайте!  Тікайте!".to_string(),
        }
    }

    /// C `check_special_room` (hack.c:3694, 3697, 3700): "You enter a giant beehive!",
    /// "You enter a disgusting nest!" (`nest`) or "You enter an anthole!" (`anthole`).
    pub fn room_hive(nest: bool, anthole: bool, locale: Locale) -> &'static str {
        match (locale, nest, anthole) {
            (Locale::En, true, _) => "You enter a disgusting nest!",
            (Locale::En, _, true) => "You enter an anthole!",
            (Locale::En, _, _) => "You enter a giant beehive!",
            (Locale::Uk, true, _) => "Ви заходите до огидного гнізда!",
            (Locale::Uk, _, true) => "Ви заходите до мурашника!",
            (Locale::Uk, _, _) => "Ви заходите до гігантського вулика!",
        }
    }

    /// C `check_special_room` (hack.c:3707, 3709): "You enter a military barracks!" or,
    /// with no soldier in it, "You enter an abandoned barracks."
    pub fn room_barracks(military: bool, locale: Locale) -> &'static str {
        match (locale, military) {
            (Locale::En, true) => "You enter a military barracks!",
            (Locale::En, false) => "You enter an abandoned barracks.",
            (Locale::Uk, true) => "Ви заходите до військових казарм!",
            (Locale::Uk, false) => "Ви заходите до покинутих казарм.",
        }
    }

    /// C `check_special_room` (hack.c:3717): "You're in Delphi, %s." of a hostile Oracle.
    pub fn delphi_hostile(plname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("\"You're in Delphi, {plname}.\""),
            Locale::Uk => format!("«Ви в Дельфах, {plname}.»"),
        }
    }

    /// C `check_special_room` (hack.c:3719): "%s, %s, welcome to Delphi!"
    pub fn delphi_welcome(hello: &str, plname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("\"{hello}, {plname}, welcome to Delphi!\""),
            Locale::Uk => format!("«{hello}, {plname}, ласкаво просимо до Дельф!»"),
        }
    }
}
