/* oracle kit (O7): the @calls wrappers of the attack code, and `table mhitm`.
   Included by oraclestate.h (itself included by rnd.c). The patch renames each
   definition to <name>_real; the wrapper has the old name and writes, when the
   function is in $NH_ORACLE_CALLS, `call`, the draws and messages of the call,
   and `ret`. The hero in an argument is 0 (ORC_WHO). */

#define ORC_WHO(m) ((m) == &gy.youmonst ? 0u : (m)->m_id)
#define ORC_OID(o) ((o) ? (o)->o_id : 0u)

extern int mattacku_real(struct monst *);
extern int hitmu_real(struct monst *, struct attack *);
extern int mattackm_real(struct monst *, struct monst *);
extern int mdamagem_real(struct monst *, struct monst *, struct attack *,
                         struct obj *, int);
extern boolean mhitm_knockback_real(struct monst *, struct monst *,
                                    struct attack *, int *, boolean);
extern void dobuzz_real(int, int, coordxy, coordxy, int, int, boolean,
                        boolean, boolean);
extern int zhitm_real(struct monst *, int, int, struct obj **);
extern void zhitu_real(int, int, const char *, coordxy, coordxy);
extern void explode_real(coordxy, coordxy, int, int, char, int);
extern void m_throw_real(struct monst *, coordxy, coordxy, coordxy, coordxy,
                         int, struct obj *);
extern int thitu_real(int, int, struct obj **, const char *);
extern boolean ohitmon_real(struct monst *, struct obj *, int, boolean);
extern int steal_real(struct monst *, char *);
extern int doseduce_real(struct monst *);
extern int castmu_real(struct monst *, struct attack *, boolean, boolean);
extern boolean find_defensive_real(struct monst *, boolean);
extern int use_defensive_real(struct monst *);
extern boolean find_offensive_real(struct monst *);
extern int use_offensive_real(struct monst *);
extern boolean find_misc_real(struct monst *);
extern int use_misc_real(struct monst *);
extern int tactics_real(struct monst *);
extern void cutworm_real(struct monst *, coordxy, coordxy, boolean);
extern void worm_move_real(struct monst *);
extern int erode_obj_real(struct obj *, const char *, int, int);
extern int destroy_items_real(struct monst *, int, int);
extern int resist_real(struct monst *, char, int, int);
extern int hitmu(struct monst *, struct attack *);
extern int gulpmu_real(struct monst *, struct attack *);
extern int gazemu_real(struct monst *, struct attack *);
extern int gulpmm_real(struct monst *, struct monst *, struct attack *);
extern int gazemm_real(struct monst *, struct monst *, struct attack *);
extern void expels_real(struct monst *, struct permonst *, boolean);
extern int passive_real(struct monst *, struct obj *, boolean, boolean, uchar,
                        boolean);
extern int passivemm_real(struct monst *, struct monst *, boolean, int,
                          struct obj *);
extern int passiveum_real(struct permonst *, struct monst *, struct attack *);
extern int buzzmu_real(struct monst *, struct attack *);
extern int msummon_real(struct monst *);
extern int demon_talk_real(struct monst *);
extern void summonmu_real(struct monst *, boolean);
extern void were_change_real(struct monst *);
extern void new_were_real(struct monst *);
extern int were_summon_real(struct permonst *, boolean, int *, char *);
extern unsigned long strategy_real(struct monst *);
extern void intervene_real(void);
extern void resurrect_real(void);
extern void worm_nomove_real(struct monst *);
extern int gulpmu(struct monst *, struct attack *);
extern int gulpmm(struct monst *, struct monst *, struct attack *);
extern int gazemm(struct monst *, struct monst *, struct attack *);
extern int passivemm(struct monst *, struct monst *, boolean, int,
                     struct obj *);
extern int passiveum(struct permonst *, struct monst *, struct attack *);
extern void summonmu(struct monst *, boolean);
extern unsigned long strategy(struct monst *);
extern int mdamagem(struct monst *, struct monst *, struct attack *,
                    struct obj *, int);
extern void zhitu(int, int, const char *, coordxy, coordxy);

static void
orc_atk(char *buf, size_t n, struct attack *a)
{
    snprintf(buf, n, "aatyp=%d adtyp=%d damn=%d damd=%d", (int) a->aatyp,
             (int) a->adtyp, (int) a->damn, (int) a->damd);
}

/* the begin of a call: `fn`, the monster (or none), the argument text */
#define ORC_ON(fn) int on = orc_call_on(fn)
#define ORC_RET(fn, ...)                       \
    do {                                        \
        char r_[96];                            \
        snprintf(r_, sizeof r_, __VA_ARGS__);   \
        orc_call_end(fn, r_);                   \
    } while (0)

int
mattacku(struct monst *mtmp)
{
    ORC_ON("mattacku");
    int n;

    if (on)
        orc_call_begin("mattacku", mtmp, "");
    n = mattacku_real(mtmp);
    if (on)
        ORC_RET("mattacku", "%d", n);
    return n;
}

int
hitmu(struct monst *mtmp, struct attack *mattk)
{
    ORC_ON("hitmu");
    char a[96];
    int n;

    if (on) {
        orc_atk(a, sizeof a, mattk);
        orc_call_begin("hitmu", mtmp, a);
    }
    n = hitmu_real(mtmp, mattk);
    if (on)
        ORC_RET("hitmu", "%d", n);
    return n;
}

int
mattackm(struct monst *magr, struct monst *mdef)
{
    ORC_ON("mattackm");
    char a[48];
    int n;

    if (on) {
        snprintf(a, sizeof a, "mdef=%u", ORC_WHO(mdef));
        orc_call_begin("mattackm", magr, a);
    }
    n = mattackm_real(magr, mdef);
    if (on)
        ORC_RET("mattackm", "%d", n);
    return n;
}

int
mdamagem(struct monst *magr, struct monst *mdef, struct attack *mattk,
         struct obj *mwep, int dieroll)
{
    ORC_ON("mdamagem");
    char a[160], t[96];
    int n;

    if (on) {
        orc_atk(t, sizeof t, mattk);
        snprintf(a, sizeof a, "mdef=%u %s mwep=%u dieroll=%d", ORC_WHO(mdef),
                 t, ORC_OID(mwep), dieroll);
        orc_call_begin("mdamagem", magr, a);
    }
    n = mdamagem_real(magr, mdef, mattk, mwep, dieroll);
    if (on)
        ORC_RET("mdamagem", "%d", n);
    return n;
}

boolean
mhitm_knockback(struct monst *magr, struct monst *mdef, struct attack *mattk,
                int *hitflags, boolean weapon_used)
{
    ORC_ON("mhitm_knockback");
    char a[160], t[96];
    boolean n;

    if (on) {
        orc_atk(t, sizeof t, mattk);
        snprintf(a, sizeof a, "magr=%u mdef=%u %s hitflags=%d weapon_used=%d",
                 ORC_WHO(magr), ORC_WHO(mdef), t, *hitflags,
                 (int) weapon_used);
        orc_call_begin("mhitm_knockback", (struct monst *) 0, a);
    }
    n = mhitm_knockback_real(magr, mdef, mattk, hitflags, weapon_used);
    if (on)
        ORC_RET("mhitm_knockback", "%d hitflags=%d", (int) n, *hitflags);
    return n;
}

void
dobuzz(int type, int nd, coordxy sx, coordxy sy, int dx, int dy,
       boolean sayhit, boolean saymiss, boolean forcemiss)
{
    ORC_ON("dobuzz");
    char a[160];

    if (on) {
        snprintf(a, sizeof a,
                 "type=%d nd=%d sx=%d sy=%d dx=%d dy=%d sayhit=%d saymiss=%d "
                 "forcemiss=%d",
                 type, nd, (int) sx, (int) sy, dx, dy, (int) sayhit,
                 (int) saymiss, (int) forcemiss);
        orc_call_begin("dobuzz", (struct monst *) 0, a);
    }
    dobuzz_real(type, nd, sx, sy, dx, dy, sayhit, saymiss, forcemiss);
    if (on)
        orc_call_end("dobuzz", "-");
}

int
zhitm(struct monst *mon, int type, int nd, struct obj **ootmp)
{
    ORC_ON("zhitm");
    char a[64];
    int n;

    if (on) {
        snprintf(a, sizeof a, "type=%d nd=%d", type, nd);
        orc_call_begin("zhitm", mon, a);
    }
    n = zhitm_real(mon, type, nd, ootmp);
    if (on)
        ORC_RET("zhitm", "%d ootmp=%u", n, ORC_OID(ootmp ? *ootmp : 0));
    return n;
}

void
zhitu(int type, int nd, const char *fltxt, coordxy sx, coordxy sy)
{
    ORC_ON("zhitu");
    char a[160];

    if (on) {
        snprintf(a, sizeof a, "type=%d nd=%d fltxt=\"%s\" sx=%d sy=%d", type, nd,
                 fltxt ? fltxt : "-", (int) sx, (int) sy);
        orc_call_begin("zhitu", (struct monst *) 0, a);
    }
    zhitu_real(type, nd, fltxt, sx, sy);
    if (on)
        orc_call_end("zhitu", "-");
}

void
explode(coordxy x, coordxy y, int type, int dam, char olet, int expltype)
{
    ORC_ON("explode");
    char a[96];

    if (on) {
        snprintf(a, sizeof a, "x=%d y=%d type=%d dam=%d olet=%d expltype=%d",
                 (int) x, (int) y, type, dam, (int) olet, expltype);
        orc_call_begin("explode", (struct monst *) 0, a);
    }
    explode_real(x, y, type, dam, olet, expltype);
    if (on)
        orc_call_end("explode", "-");
}

void
m_throw(struct monst *mon, coordxy x, coordxy y, coordxy dx, coordxy dy,
        int range, struct obj *obj)
{
    ORC_ON("m_throw");
    char a[128];

    if (on) {
        snprintf(a, sizeof a, "x=%d y=%d dx=%d dy=%d range=%d obj=%u otyp=%d",
                 (int) x, (int) y, (int) dx, (int) dy, range, ORC_OID(obj),
                 obj ? (int) obj->otyp : -1);
        orc_call_begin("m_throw", mon, a);
    }
    m_throw_real(mon, x, y, dx, dy, range, obj);
    if (on)
        orc_call_end("m_throw", "-");
}

int
thitu(int tlev, int dam, struct obj **objp, const char *name)
{
    ORC_ON("thitu");
    char a[128];
    int n;

    if (on) {
        snprintf(a, sizeof a, "tlev=%d dam=%d obj=%u name=\"%s\"", tlev, dam,
                 ORC_OID(objp ? *objp : 0), name ? name : "-");
        orc_call_begin("thitu", (struct monst *) 0, a);
    }
    n = thitu_real(tlev, dam, objp, name);
    if (on)
        ORC_RET("thitu", "%d", n);
    return n;
}

boolean
ohitmon(struct monst *mtmp, struct obj *otmp, int range, boolean verbose)
{
    ORC_ON("ohitmon");
    char a[96];
    boolean n;

    if (on) {
        snprintf(a, sizeof a, "obj=%u otyp=%d range=%d verbose=%d",
                 ORC_OID(otmp), otmp ? (int) otmp->otyp : -1, range,
                 (int) verbose);
        orc_call_begin("ohitmon", mtmp, a);
    }
    n = ohitmon_real(mtmp, otmp, range, verbose);
    if (on)
        ORC_RET("ohitmon", "%d", (int) n);
    return n;
}

int
steal(struct monst *mtmp, char *objnambuf)
{
    ORC_ON("steal");
    int n;

    if (on)
        orc_call_begin("steal", mtmp, "");
    n = steal_real(mtmp, objnambuf);
    if (on)
        ORC_RET("steal", "%d", n);
    return n;
}

int
doseduce(struct monst *mon)
{
    ORC_ON("doseduce");
    int n;

    if (on)
        orc_call_begin("doseduce", mon, "");
    n = doseduce_real(mon);
    if (on)
        ORC_RET("doseduce", "%d", n);
    return n;
}

int
castmu(struct monst *mtmp, struct attack *mattk, boolean thinks_it_foundyou,
       boolean foundyou)
{
    ORC_ON("castmu");
    char a[160], t[96];
    int n;

    if (on) {
        orc_atk(t, sizeof t, mattk);
        snprintf(a, sizeof a, "%s thinks_it_foundyou=%d foundyou=%d", t,
                 (int) thinks_it_foundyou, (int) foundyou);
        orc_call_begin("castmu", mtmp, a);
    }
    n = castmu_real(mtmp, mattk, thinks_it_foundyou, foundyou);
    if (on)
        ORC_RET("castmu", "%d", n);
    return n;
}

/* the six functions of muse.c that take a monster alone (find_defensive
   also takes tryescape); the chosen item is `gm.m.<kind>` */
#define ORC_MUSE(ret, nm, kind)                                          \
    ret nm(struct monst *mtmp)                                           \
    {                                                                    \
        ORC_ON(#nm);                                                     \
        char a[48];                                                      \
        ret n;                                                           \
        if (on)                                                          \
            orc_call_begin(#nm, mtmp, "");                               \
        n = nm##_real(mtmp);                                             \
        if (on) {                                                        \
            snprintf(a, sizeof a, "%d " #kind "=%u", (int) n,            \
                     ORC_OID(gm.m.kind));                                \
            orc_call_end(#nm, a);                                        \
        }                                                                \
        return n;                                                        \
    }
ORC_MUSE(int, use_defensive, defensive)
ORC_MUSE(boolean, find_offensive, offensive)
ORC_MUSE(int, use_offensive, offensive)
ORC_MUSE(boolean, find_misc, misc)
ORC_MUSE(int, use_misc, misc)

boolean
find_defensive(struct monst *mtmp, boolean tryescape)
{
    ORC_ON("find_defensive");
    char a[48];
    boolean n;

    if (on) {
        snprintf(a, sizeof a, "tryescape=%d", (int) tryescape);
        orc_call_begin("find_defensive", mtmp, a);
    }
    n = find_defensive_real(mtmp, tryescape);
    if (on)
        ORC_RET("find_defensive", "%d defensive=%u has_defense=%d", (int) n,
                ORC_OID(gm.m.defensive), gm.m.has_defense);
    return n;
}

int
tactics(struct monst *mtmp)
{
    ORC_ON("tactics");
    int n;

    if (on)
        orc_call_begin("tactics", mtmp, "");
    n = tactics_real(mtmp);
    if (on)
        ORC_RET("tactics", "%d", n);
    return n;
}

void
cutworm(struct monst *worm, coordxy x, coordxy y, boolean cuttier)
{
    ORC_ON("cutworm");
    char a[64];

    if (on) {
        snprintf(a, sizeof a, "x=%d y=%d cuttier=%d", (int) x, (int) y,
                 (int) cuttier);
        orc_call_begin("cutworm", worm, a);
    }
    cutworm_real(worm, x, y, cuttier);
    if (on)
        orc_call_end("cutworm", "-");
}

void
worm_move(struct monst *worm)
{
    ORC_ON("worm_move");

    if (on)
        orc_call_begin("worm_move", worm, "");
    worm_move_real(worm);
    if (on)
        orc_call_end("worm_move", "-");
}

/* O8: the calls of wave 2 (E1, C1, C2, W1, Y1, L1) */
#define ORC_PM(p) ((p) ? (int) monsndx(p) : -1)

#define ORC_ATK_CALL(ret, nm)                                            \
    ret nm(struct monst *mtmp, struct attack *mattk)                     \
    {                                                                    \
        ORC_ON(#nm);                                                     \
        char a[96];                                                      \
        ret n;                                                           \
        if (on) {                                                        \
            orc_atk(a, sizeof a, mattk);                                 \
            orc_call_begin(#nm, mtmp, a);                                \
        }                                                                \
        n = nm##_real(mtmp, mattk);                                      \
        if (on)                                                          \
            ORC_RET(#nm, "%d", (int) n);                                 \
        return n;                                                        \
    }
ORC_ATK_CALL(int, gulpmu)
ORC_ATK_CALL(int, gazemu)
ORC_ATK_CALL(int, buzzmu)

#define ORC_MM_CALL(nm)                                                  \
    int nm(struct monst *magr, struct monst *mdef, struct attack *mattk) \
    {                                                                    \
        ORC_ON(#nm);                                                     \
        char a[160], t[96];                                              \
        int n;                                                           \
        if (on) {                                                        \
            orc_atk(t, sizeof t, mattk);                                 \
            snprintf(a, sizeof a, "mdef=%u %s", ORC_WHO(mdef), t);       \
            orc_call_begin(#nm, magr, a);                                \
        }                                                                \
        n = nm##_real(magr, mdef, mattk);                                \
        if (on)                                                          \
            ORC_RET(#nm, "%d", n);                                       \
        return n;                                                        \
    }
ORC_MM_CALL(gulpmm)
ORC_MM_CALL(gazemm)

void
expels(struct monst *mtmp, struct permonst *mdat, boolean message)
{
    ORC_ON("expels");
    char a[64];

    if (on) {
        snprintf(a, sizeof a, "mdat=%d message=%d", ORC_PM(mdat),
                 (int) message);
        orc_call_begin("expels", mtmp, a);
    }
    expels_real(mtmp, mdat, message);
    if (on)
        orc_call_end("expels", "-");
}

int
passive(struct monst *mon, struct obj *weapon, boolean mhitb,
        boolean maliveb, uchar aatyp, boolean wep_was_destroyed)
{
    ORC_ON("passive");
    char a[128];
    int n;

    if (on) {
        snprintf(a, sizeof a,
                 "weapon=%u mhitb=%d maliveb=%d aatyp=%d wep_was_destroyed=%d",
                 ORC_OID(weapon), (int) mhitb, (int) maliveb, (int) aatyp,
                 (int) wep_was_destroyed);
        orc_call_begin("passive", mon, a);
    }
    n = passive_real(mon, weapon, mhitb, maliveb, aatyp, wep_was_destroyed);
    if (on)
        ORC_RET("passive", "%d", n);
    return n;
}

int
passivemm(struct monst *magr, struct monst *mdef, boolean mhitb, int mdead,
          struct obj *mwep)
{
    ORC_ON("passivemm");
    char a[96];
    int n;

    if (on) {
        snprintf(a, sizeof a, "mdef=%u mhitb=%d mdead=%d mwep=%u",
                 ORC_WHO(mdef), (int) mhitb, mdead, ORC_OID(mwep));
        orc_call_begin("passivemm", magr, a);
    }
    n = passivemm_real(magr, mdef, mhitb, mdead, mwep);
    if (on)
        ORC_RET("passivemm", "%d", n);
    return n;
}

int
passiveum(struct permonst *olduasmon, struct monst *mtmp, struct attack *mattk)
{
    ORC_ON("passiveum");
    char a[128], t[96];
    int n;

    if (on) {
        orc_atk(t, sizeof t, mattk);
        snprintf(a, sizeof a, "olduasmon=%d %s", ORC_PM(olduasmon), t);
        orc_call_begin("passiveum", mtmp, a);
    }
    n = passiveum_real(olduasmon, mtmp, mattk);
    if (on)
        ORC_RET("passiveum", "%d", n);
    return n;
}

#define ORC_MON_CALL(ret, nm, fmt)                                       \
    ret nm(struct monst *mon)                                            \
    {                                                                    \
        ORC_ON(#nm);                                                     \
        ret n;                                                           \
        if (on)                                                          \
            orc_call_begin(#nm, mon, "");                                \
        n = nm##_real(mon);                                              \
        if (on)                                                          \
            ORC_RET(#nm, fmt, n);                                        \
        return n;                                                        \
    }
ORC_MON_CALL(int, msummon, "%d")
ORC_MON_CALL(int, demon_talk, "%d")
ORC_MON_CALL(unsigned long, strategy, "%lu")

#define ORC_MON_VOID(nm)                                                 \
    void nm(struct monst *mon)                                           \
    {                                                                    \
        ORC_ON(#nm);                                                     \
        if (on)                                                          \
            orc_call_begin(#nm, mon, "");                                \
        nm##_real(mon);                                                  \
        if (on)                                                          \
            orc_call_end(#nm, "-");                                      \
    }
ORC_MON_VOID(new_were)
ORC_MON_VOID(were_change)
ORC_MON_VOID(worm_nomove)

#define ORC_NOARG_VOID(nm)                                               \
    void nm(void)                                                        \
    {                                                                    \
        ORC_ON(#nm);                                                     \
        if (on)                                                          \
            orc_call_begin(#nm, (struct monst *) 0, "");                 \
        nm##_real();                                                     \
        if (on)                                                          \
            orc_call_end(#nm, "-");                                      \
    }
ORC_NOARG_VOID(intervene)
ORC_NOARG_VOID(resurrect)

void
summonmu(struct monst *mtmp, boolean youseeit)
{
    ORC_ON("summonmu");
    char a[32];

    if (on) {
        snprintf(a, sizeof a, "youseeit=%d", (int) youseeit);
        orc_call_begin("summonmu", mtmp, a);
    }
    summonmu_real(mtmp, youseeit);
    if (on)
        orc_call_end("summonmu", "-");
}

int
were_summon(struct permonst *ptr, boolean yours, int *visible, char *genbuf)
{
    ORC_ON("were_summon");
    char a[64];
    int n;

    if (on) {
        snprintf(a, sizeof a, "ptr=%d yours=%d", ORC_PM(ptr), (int) yours);
        orc_call_begin("were_summon", (struct monst *) 0, a);
    }
    n = were_summon_real(ptr, yours, visible, genbuf);
    if (on)
        ORC_RET("were_summon", "%d visible=%d", n, visible ? *visible : 0);
    return n;
}

int
erode_obj(struct obj *otmp, const char *ostr, int type, int ef_flags)
{
    ORC_ON("erode_obj");
    char a[192];
    int n;

    if (on) {
        /* ostr is what burnarmor names the object ("wooden shield", ...);
           a NULL one (erode_armor, acid_damage: xname) is `-` */
        char o[96];

        if (ostr)
            snprintf(o, sizeof o, "\"%.80s\"", ostr);
        else
            snprintf(o, sizeof o, "-");
        snprintf(a, sizeof a, "obj=%u otyp=%d type=%d ef_flags=%d ostr=%s",
                 ORC_OID(otmp), otmp ? (int) otmp->otyp : -1, type, ef_flags, o);
        orc_call_begin("erode_obj", (struct monst *) 0, a);
    }
    n = erode_obj_real(otmp, ostr, type, ef_flags);
    if (on)
        ORC_RET("erode_obj", "%d", n);
    return n;
}

int
destroy_items(struct monst *mon, int dmgtyp, int dmg_in)
{
    ORC_ON("destroy_items");
    char a[96];
    int n;

    if (on) {
        snprintf(a, sizeof a, "who=%u dmgtyp=%d dmg_in=%d",
                 ORC_WHO(mon), dmgtyp, dmg_in);
        orc_call_begin("destroy_items", mon == &gy.youmonst ? 0 : mon, a);
    }
    n = destroy_items_real(mon, dmgtyp, dmg_in);
    if (on)
        ORC_RET("destroy_items", "%d", n);
    return n;
}

int
resist(struct monst *mtmp, char oclass, int damage, int tell)
{
    ORC_ON("resist");
    char a[96];
    int n;

    if (on) {
        snprintf(a, sizeof a, "oclass=%d damage=%d tell=%d", (int) oclass,
                 damage, tell);
        orc_call_begin("resist", mtmp, a);
    }
    n = resist_real(mtmp, oclass, damage, tell);
    if (on)
        ORC_RET("resist", "%d", n);
    return n;
}

/* ---- `table mhitm`: every mhitm_ad_* handler of uhitm.c ------------------ */
/* One row per call: the three branches (hero hits monster: hvm; monster hits
   hero: mvh; monster hits monster: mvm), the defender with and without
   magic cancellation (a cloak of protection, MC3), resisting and not. The
   resisting defender has the resistance of the damage type where the table
   below names one (`rbit`: a monster's MR_ bit, `hprop`: the hero's
   property), else it is the one species `rpm`, else no different. The
   attacker of the two monster branches is the species that has the damage
   type (`apm`); the hero is the attacker of hvm. Each row seeds the core
   rng with its own number first, so that a replay starts from the same
   draw. Not staged: the hero polymorphed, a cancelled attacker, a defender's
   armor beyond the cloak, an attack with a weapon. */
struct orc_mhm_ad {
    const char *name;
    int adtyp, aatyp, apm, rbit, hprop, rpm;
    void (*fn)(struct monst *, struct attack *, struct monst *,
               struct mhitm_data *);
};

#define MHM(n, ad, at, apm, rbit, hprop, rpm) \
    { #n, ad, at, apm, rbit, hprop, rpm, mhitm_ad_##n }
static const struct orc_mhm_ad orc_mhm_ads[] = {
    MHM(rust, AD_RUST, AT_TUCH, PM_GRAY_OOZE, 0, 0, PM_STONE_GOLEM),
    MHM(corr, AD_CORR, AT_TUCH, PM_BLACK_PUDDING, 0, 0, PM_STONE_GOLEM),
    MHM(dcay, AD_DCAY, AT_TUCH, PM_BROWN_PUDDING, 0, 0, PM_STONE_GOLEM),
    MHM(dren, AD_DREN, AT_CLAW, PM_ENERGY_VORTEX, 0, ANTIMAGIC, 0),
    MHM(drli, AD_DRLI, AT_BITE, PM_VAMPIRE, 0, DRAIN_RES, PM_GNOME_ZOMBIE),
    MHM(fire, AD_FIRE, AT_CLAW, PM_FIRE_ANT, MR_FIRE, FIRE_RES, 0),
    MHM(cold, AD_COLD, AT_CLAW, PM_WINTER_WOLF_CUB, MR_COLD, COLD_RES, 0),
    MHM(elec, AD_ELEC, AT_CLAW, PM_SHOCKING_SPHERE, MR_ELEC, SHOCK_RES, 0),
    MHM(acid, AD_ACID, AT_CLAW, PM_ACID_BLOB, MR_ACID, ACID_RES, 0),
    MHM(sgld, AD_SGLD, AT_CLAW, PM_LEPRECHAUN, 0, 0, 0),
    MHM(tlpt, AD_TLPT, AT_CLAW, PM_QUANTUM_MECHANIC, 0, 0, 0),
    MHM(blnd, AD_BLND, AT_GAZE, PM_DUST_VORTEX, 0, BLINDED, PM_GAS_SPORE),
    MHM(curs, AD_CURS, AT_MAGC, PM_GREMLIN, 0, ANTIMAGIC, 0),
    MHM(drst, AD_DRST, AT_STNG, PM_KILLER_BEE, MR_POISON, POISON_RES, 0),
    MHM(drin, AD_DRIN, AT_TENT, PM_MIND_FLAYER, 0, 0, PM_GAS_SPORE),
    MHM(stck, AD_STCK, AT_CLAW, PM_LARGE_MIMIC, 0, 0, 0),
    MHM(wrap, AD_WRAP, AT_HUGS, PM_LURKER_ABOVE, 0, 0, 0),
    MHM(plys, AD_PLYS, AT_TUCH, PM_GELATINOUS_CUBE, 0, FREE_ACTION, 0),
    MHM(slee, AD_SLEE, AT_BITE, PM_HOMUNCULUS, MR_SLEEP, SLEEP_RES, 0),
    MHM(slim, AD_SLIM, AT_TUCH, PM_GREEN_SLIME, 0, 0, PM_FIRE_ELEMENTAL),
    MHM(ench, AD_ENCH, AT_TUCH, PM_DISENCHANTER, 0, ANTIMAGIC, 0),
    MHM(slow, AD_SLOW, AT_TUCH, PM_SKELETON, 0, 0, 0),
    MHM(conf, AD_CONF, AT_CLAW, PM_YEENOGHU, 0, 0, 0),
    MHM(poly, AD_POLY, AT_CLAW, PM_GENETIC_ENGINEER, 0, ANTIMAGIC, 0),
    MHM(famn, AD_FAMN, AT_GAZE, PM_FAMINE, 0, 0, 0),
    MHM(pest, AD_PEST, AT_GAZE, PM_PESTILENCE, 0, 0, 0),
    MHM(deth, AD_DETH, AT_TUCH, PM_DEATH, 0, ANTIMAGIC, 0),
    MHM(halu, AD_HALU, AT_EXPL, PM_BLACK_LIGHT, 0, 0, 0),
    MHM(phys, AD_PHYS, AT_CLAW, PM_GIANT_ANT, 0, 0, 0),
    MHM(ston, AD_STON, AT_TUCH, PM_CHICKATRICE, MR_STONE, STONE_RES, 0),
    MHM(were, AD_WERE, AT_BITE, PM_WEREJACKAL, 0, 0, 0),
    MHM(heal, AD_HEAL, AT_CLAW, PM_NURSE, 0, 0, 0),
    MHM(stun, AD_STUN, AT_CLAW, PM_YELLOW_MOLD, 0, 0, 0),
    MHM(legs, AD_LEGS, AT_KICK, PM_XAN, 0, 0, 0),
    MHM(dgst, AD_DGST, AT_ENGL, PM_PURPLE_WORM, 0, 0, 0),
    MHM(samu, AD_SAMU, AT_CLAW, PM_WIZARD_OF_YENDOR, 0, 0, 0),
    MHM(dise, AD_DISE, AT_CLAW, PM_JUIBLEX, 0, 0, 0),
    MHM(sedu, AD_SEDU, AT_BITE, PM_WOOD_NYMPH, 0, 0, 0),
    MHM(ssex, AD_SSEX, AT_BITE, PM_WATER_DEMON, 0, 0, 0),
};
#undef MHM

/* the monster of the id, if it is still on the level */
static struct monst *
orc_mon_by_id(unsigned id)
{
    struct monst *m;

    for (m = fmon; m; m = m->nmon)
        if (m->m_id == id && !DEADMONSTER(m))
            return m;
    return (struct monst *) 0;
}

/* a cloak of protection (MC3) for the defender; the hero's is found again by
   its id afterwards */
static unsigned
orc_mhm_cloak(struct monst *mdef)
{
    struct obj *c = mksobj(CLOAK_OF_PROTECTION, TRUE, FALSE);

    c->cursed = c->blessed = 0;
    c->spe = 0;
    if (mdef == &gy.youmonst) {
        c = addinv(c);
        setworn(c, W_ARMC);
    } else {
        add_to_minv(mdef, c);
        c->owornmask = W_ARMC;
        mdef->misc_worn_check |= W_ARMC;
    }
    return c->o_id;
}

/* the defender's resistance, or the species that has it */
static struct monst *
orc_mhm_defender(const struct orc_mhm_ad *e, int branch, int resist)
{
    struct monst *d;

    if (branch == 0 || branch == 2) { /* hvm and mvm: a monster */
        int pm = (resist && e->rpm) ? e->rpm : PM_GNOME;

        d = orc_stage(pm, branch == 0 ? 9 : 13, 5);
        if (d && resist && e->rbit)
            d->mintrinsics |= e->rbit;
        return d;
    }
    /* a row must not end the game: AD_DETH kills; life saving as the amulet's */
    u.uprops[LIFESAVED].extrinsic |= W_AMUL;
    if (resist && e->hprop)
        u.uprops[e->hprop].intrinsic |= FROMOUTSIDE;
    return &gy.youmonst;
}

static void
orc_mhm_row(FILE *f, int row, const struct orc_mhm_ad *e, int branch, int mc,
            int resist)
{
    static const char *const bn[] = { "hvm", "mvh", "mvm" };
    struct attack at;
    struct mhitm_data mhm;
    struct monst *magr, *mdef;
    struct you save_u = u;
    struct monst save_you = gy.youmonst;
    unsigned aid = 0, did = 0, cid = 0;
    unsigned long seed = 4000 + row;
    FILE *keep = rnglog_fp;
    int keep_en = rnglog_enabled;
    char buf[200];
    struct obj *o;

    at.aatyp = e->aatyp;
    at.adtyp = e->adtyp;
    at.damn = 2;
    at.damd = 6;
    magr = branch == 1 || branch == 2
               ? orc_stage(e->apm, branch == 1 ? 9 : 12, 5)
               : &gy.youmonst;
    mdef = orc_mhm_defender(e, branch, resist);
    if (!magr || !mdef)
        panic("table mhitm: no monster for %s", e->name);
    if (magr != &gy.youmonst)
        aid = magr->m_id;
    if (mdef != &gy.youmonst)
        did = mdef->m_id;
    if (mc)
        cid = orc_mhm_cloak(mdef);
    mhm.damage = 4;
    mhm.hitflags = M_ATTK_MISS;
    mhm.done = FALSE;
    mhm.permdmg = 0;
    mhm.specialdmg = 0;
    mhm.dieroll = 10;
    orc_diff(0); /* the staging, as lines */
    fprintf(f, "case %d %s %s mc=%d resist=%d seed=%lu aatyp=%d adtyp=%d "
               "damn=%d damd=%d magr=%u mdef=%u damage=%d dieroll=%d\n",
            row, e->name, bn[branch], mc, resist, seed, at.aatyp, at.adtyp,
            at.damn, at.damd, aid, did, mhm.damage, mhm.dieroll);
    init_isaac64(seed, rn2);
    rnglog_fp = f;
    rnglog_enabled = 1;
    flags.debug = FALSE; /* wizard mode asks where the hero teleports (scrolltele) */
    e->fn(magr, &at, mdef, &mhm);
    flags.debug = TRUE;
    rnglog_enabled = keep_en;
    rnglog_fp = keep;
    orc_diff(0);
    snprintf(buf, sizeof buf,
             "mhm damage=%d hitflags=%d done=%d permdmg=%d specialdmg=%d "
             "dieroll=%d",
             mhm.damage, mhm.hitflags, (int) mhm.done, (int) mhm.permdmg,
             mhm.specialdmg, mhm.dieroll);
    orc_emit(buf);
    orc_emit("cleanup");
    /* the hero is as before; the monsters go; the cloak of the hero */
    for (o = gi.invent; cid && o; o = o->nobj)
        if (o->o_id == cid && mdef == &gy.youmonst) {
            setworn((struct obj *) 0, W_ARMC);
            useup(o);
            break;
        }
    u = save_u;
    gy.youmonst = save_you;
    /* T23: the row's make_blinded ran vision_recalc; `u` is back, so the
       hero's sight is computed again, as the next row finds her */
    gv.vision_full_recalc = 1;
    vision_recalc(0);
    if (aid && orc_mon_by_id(aid))
        mongone(orc_mon_by_id(aid));
    if (did && orc_mon_by_id(did))
        mongone(orc_mon_by_id(did));
    dmonsfree();
    orc_diff(0);
    orc_emit("end");
    fflush(f);
}

/* `table mhitm`: every row; the file is the table */
static void
orc_table_mhitm(const char *args)
{
    size_t i;
    int row = 0, b, mc, r;

    (void) args;
    orc_table_open();
    for (i = 0; i < SIZE(orc_mhm_ads); i++)
        for (b = 0; b < 3; b++)
            for (mc = 0; mc < 2; mc++)
                for (r = 0; r < 2; r++)
                    orc_mhm_row(orc_tab, row++, &orc_mhm_ads[i], b, mc, r);
}
