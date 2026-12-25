/* O1 (M7c): a form of the hero, a steed, a leash, a punished hero and the
   state these read. Included by oraclestate.h; `set` keys of orc_set_forms and
   the `@forms` fields of the hero's line. */

int oracle_bcrestriction(void); /* ball.c, by the patch */

/* the nearest monster of the species NAME (`_` for space), or 0 */
static struct monst *
orc_near_mon(const char *name)
{
    char nm[64];
    struct monst *m, *best = 0;
    int mndx;

    Strcpy(nm, name);
    orc_unscore(nm);
    if ((mndx = name_to_mon(nm, (int *) 0)) < LOW_PM)
        return 0;
    for (m = fmon; m; m = m->nmon)
        if (!DEADMONSTER(m) && monsndx(m->data) == mndx
            && (!best || distu(m->mx, m->my) < distu(best->mx, best->my)))
            best = m;
    return best;
}

/* `set saddle NAME`: the nearest one, tamed, wears a saddle; `set ride NAME`:
   and she mounts it (mount_steed with force) */
static int
orc_set_steed(const char *name, boolean ride, boolean curse_it)
{
    struct monst *m = orc_near_mon(name);

    if (!m)
        return 0;
    if (!m->mtame && !(tamedog(m, (struct obj *) 0, FALSE), m->mtame))
        return 0;
    if (!which_armor(m, W_SADDLE))
        put_saddle_on_mon((struct obj *) 0, m);
    if (!which_armor(m, W_SADDLE))
        return 0;
    if (curse_it)
        curse(which_armor(m, W_SADDLE));
    return !ride || (mount_steed(m, TRUE) && u.usteed == m);
}

/* `set leash L NAME`: the leash in slot L is on the nearest monster NAME */
static int
orc_set_leash(char slot, const char *name)
{
    struct monst *m = orc_near_mon(name);
    struct obj *o;

    for (o = gi.invent; o; o = o->nobj)
        if (o->invlet == slot && o->otyp == LEASH)
            break;
    if (!m || !o)
        return 0;
    o->leashmon = (int) m->m_id;
    m->mleashed = 1;
    return 1;
}

/* the `set` items of M7c; -1 for no such key, else whether it was staged */
static int
orc_set_forms(const char *key, const char *val, const char *val2)
{
    char name[64];
    int n = atoi(val2 ? val2 : val), mndx;

    if (!strcmp(key, "form")) {
        Strcpy(name, val);
        orc_unscore(name);
        if ((mndx = name_to_mon(name, (int *) 0)) < LOW_PM)
            return 0;
        return polymon(mndx) && u.umonnum == mndx;
    }
    if (!strcmp(key, "saddle") || !strcmp(key, "ride"))
        /* `set saddle NAME 1`: the saddle is cursed */
        return orc_set_steed(val, key[0] == 'r', val2 != 0);
    if (!strcmp(key, "leash"))
        return val2 && orc_set_leash(val[0], val2);
    if (!strcmp(key, "figtimer")) { /* carried figurines wake in N turns */
        struct obj *o;
        int found = 0;

        for (o = gi.invent; o; o = o->nobj)
            if (o->otyp == FIGURINE) {
                (void) stop_timer(FIG_TRANSFORM, obj_to_any(o));
                (void) start_timer((long) n, TIMER_OBJECT, FIG_TRANSFORM,
                                   obj_to_any(o));
                found = 1;
            }
        return found;
    }
    if (!strcmp(key, "punished")) {
        punish((struct obj *) 0);
        return Punished != 0;
    }
    if (!strcmp(key, "wounded")) /* both legs, N turns */
        set_wounded_legs(BOTH_SIDES, n);
    else if (!strcmp(key, "stunned"))
        make_stunned((long) n, FALSE);
    else if (!strcmp(key, "stoned"))
        make_stoned((long) n, (char *) 0, KILLED_BY, "a scene");
    else if (!strcmp(key, "fumbling"))
        HFumbling = FROMOUTSIDE | n;
    else if (!strcmp(key, "ucreamed")) { /* a face full of cream */
        u.ucreamed = n;
        make_blinded((long) n, FALSE);
    } else if (!strcmp(key, "trapped")) { /* `set trapped TYPE N` (TT_*) */
        if (!val2)
            return 0;
        set_utrap((unsigned) n, atoi(val));
    } else if (!strcmp(key, "ugallop"))
        u.ugallop = n;
    else
        return -1;
    return 1;
}

/* `@forms`: the state X1 adds to the engine, under C's names; written only for
   a scenario that asks, so an older trace records the same bytes again */
static void
orc_hero_forms(OSB *b)
{
    static int on = -1;
    struct trapinfo *t = &gt.trapinfo;

    if (on < 0)
        on = getenv("NH_ORACLE_FORMS") != 0;
    if (!on)
        return;
    osb_f(b, " unweapon=%d ucreamed=%u ugallop=%ld hitmon=%u "
             "snickersnee_turn=%ld hero_seq=%ld stethoscope_seq=%ld "
             "bcrestriction=%d",
          (int) gu.unweapon, u.ucreamed, u.ugallop,
          svc.context.polearm.hitmon ? svc.context.polearm.hitmon->m_id : 0,
          svc.context.snickersnee_turn, gh.hero_seq,
          svc.context.stethoscope_seq, oracle_bcrestriction());
    osb_f(b, " trapinfo={\"tobj\":%u,\"tx\":%d,\"ty\":%d,\"time_needed\":%d,"
             "\"force_bungle\":%d}",
          t->tobj ? t->tobj->o_id : 0, (int) t->tx, (int) t->ty,
          t->time_needed, (int) t->force_bungle);
    osb_f(b, " leader_m_id=%u leader_is_dead=%d got_thanks=%d qcompleted=%d",
          svq.quest_status.leader_m_id,
          (int) svq.quest_status.leader_is_dead,
          (int) svq.quest_status.got_thanks, (int) u.uevent.qcompleted);
}
