/* Oracle kit (scripts/oracle), O5: the state lines of a monster trace.
   build.sh copies this file to src/oraclestate.h of its C copy; the patch
   includes it at the end of src/rnd.c (RNGLOG builds only), so it sees the
   game's globals and the log of rnglog.

   It writes `level`, `sq`, `mon`, `mongone`, `hero`, `vitals` lines (the
   whole state, then only what changed), and wraps twelve functions so that
   `call`, `poss` and `ret` lines surround each call. The format is in
   tests/oracle/README.md. Nothing here draws from the RNG or changes the
   game. Switches, all from the environment record.py sets:
     NH_ORACLE_STATE=1      state lines at `log on` and at the marks of newgame
     NH_ORACLE_TURNS=1      changed lines before each command (moveloop_core)
     NH_ORACLE_CALLS=a,b    the functions whose calls are recorded           */

#include <ctype.h>

/* ---- a growable string ------------------------------------------------ */
typedef struct { char *p; size_t n, cap; } OSB;

static void
osb_put(OSB *b, const char *s)
{
    size_t l = strlen(s);

    if (b->n + l + 1 > b->cap) {
        b->cap = (b->n + l + 1) * 2 + 256;
        b->p = (char *) realloc(b->p, b->cap);
    }
    memcpy(b->p + b->n, s, l + 1);
    b->n += l;
}

static void
osb_f(OSB *b, const char *fmt, ...)
{
    char tmp[512], *big;
    va_list ap, ap2;
    int n;

    va_start(ap, fmt);
    va_copy(ap2, ap);
    n = vsnprintf(tmp, sizeof tmp, fmt, ap);
    va_end(ap);
    if (n >= (int) sizeof tmp) {
        big = (char *) malloc((size_t) n + 1);
        vsnprintf(big, (size_t) n + 1, fmt, ap2);
        osb_put(b, big);
        free(big);
    } else
        osb_put(b, tmp);
    va_end(ap2);
}

static void
osb_clear(OSB *b)
{
    b->n = 0;
    if (b->p)
        b->p[0] = '\0';
}

/* a JSON string */
static void
osb_str(OSB *b, const char *s)
{
    osb_put(b, "\"");
    for (; s && *s; s++) {
        unsigned char c = (unsigned char) *s;

        if (c == '"' || c == '\\')
            osb_f(b, "\\%c", c);
        else if (c < 0x20 || c >= 0x7f)
            osb_f(b, "\\u%04x", c);
        else
            osb_f(b, "%c", c);
    }
    osb_put(b, "\"");
}

/* ---- switches and shadows --------------------------------------------- */
static int orc_state_on, orc_turns_on, orc_ready;
static char orc_calls[256];
static OSB orc_line;                       /* scratch for one line */
static char *orc_sq[COLNO][ROWNO];         /* last `sq` line text per square */
static char *orc_planes[ROWNO];            /* last row planes (not diffed) */
/* worm.c (the patch): a long worm's tail squares, tail end first */
extern int oracle_wtail(int, coord *, int, long *);
#define MAXWORMLEN_ORC 600

static xint16 orc_dnum = -1, orc_dlevel = -1;
static char *orc_hero;
struct orc_mon { unsigned id; char *text; int seen; };
static struct orc_mon *orc_mons;
static int orc_nmons, orc_capmons;
static struct { uchar born, died, flags; } orc_vit[NUMMONS + 1];
static int orc_vit_init;

static void
orc_init(void)
{
    static int done;
    const char *e;

    if (done)
        return;
    done = 1;
    orc_state_on = getenv("NH_ORACLE_STATE") != NULL;
    orc_turns_on = getenv("NH_ORACLE_TURNS") != NULL;
    if ((e = getenv("NH_ORACLE_CALLS")) != NULL) {
        orc_state_on = 1;
        snprintf(orc_calls, sizeof orc_calls, ",%s,", e);
    }
    if (orc_turns_on)
        orc_state_on = 1;
}

static int
orc_call_on(const char *fn)
{
    char key[64];

    orc_init();
    if (!orc_ready || !rnglog_enabled || !orc_calls[0])
        return 0;
    snprintf(key, sizeof key, ",%s,", fn);
    return strstr(orc_calls, key) != NULL;
}

static FILE *orc_tab; /* a table's file (`table` items), else the log */

static void
orc_emit(const char *s)
{
    fprintf(orc_tab ? orc_tab : rnglog_out(), "%s\n", s);
}

/* ---- objects ----------------------------------------------------------- */
static void
orc_obj(OSB *b, struct obj *o)
{
    struct obj *c;

    osb_f(b, "{\"o_id\":%u,\"otyp\":%d,\"quan\":%ld,\"spe\":%d,\"corpsenm\":%d",
          o->o_id, (int) o->otyp, o->quan, (int) o->spe, o->corpsenm);
    osb_f(b, ",\"owt\":%u", o->owt);
#define OF(f) if (o->f) osb_f(b, ",\"" #f "\":%ld", (long) o->f)
    OF(oartifact); OF(cursed); OF(blessed); OF(oeroded); OF(oeroded2);
    OF(oerodeproof); OF(greased); OF(lamplit); OF(known); OF(dknown);
    OF(bknown); OF(rknown); OF(cknown); OF(lknown); OF(tknown);
    OF(olocked); OF(obroken); OF(otrapped); OF(globby); OF(unpaid);
    OF(no_charge); OF(recharged); OF(oeaten); OF(age); OF(usecount);
    OF(owornmask); OF(invlet); OF(timed); OF(nomerge); OF(opoisoned);
#undef OF
    /* O1 (M7c): the monster a leash or a saddle is on (C keeps it in corpsenm) */
    if ((o->otyp == LEASH || o->otyp == SADDLE) && o->leashmon && getenv("NH_ORACLE_FORMS"))
        osb_f(b, ",\"leashmon\":%d", o->leashmon);
    if (o->timed) { /* O7: each timer of the object, as [function, turn it runs out] (F135) */
        int k, nt = 0;

        for (k = 0; k < NUM_TIME_FUNCS; k++) {
            long when = peek_timer((short) k, obj_to_any(o));

            if (when)
                osb_f(b, "%s[%d,%ld]", nt++ ? "," : ",\"timers\":[", k, when);
        }
        if (nt)
            osb_put(b, "]");
    }
    if (has_oname(o)) {
        osb_put(b, ",\"oname\":");
        osb_str(b, ONAME(o));
    }
    if (o->cobj) {
        osb_put(b, ",\"contents\":[");
        for (c = o->cobj; c; c = c->nobj) {
            orc_obj(b, c);
            if (c->nobj)
                osb_put(b, ",");
        }
        osb_put(b, "]");
    }
    osb_put(b, "}");
}

/* a chain linked by nobj (pack) or nexthere (floor pile) */
static void
orc_chain(OSB *b, struct obj *first, boolean here)
{
    struct obj *o;

    osb_put(b, "[");
    for (o = first; o; o = here ? o->nexthere : o->nobj) {
        orc_obj(b, o);
        if (here ? o->nexthere : o->nobj)
            osb_put(b, ",");
    }
    osb_put(b, "]");
}

/* ---- the union of struct trap (O1, M6a; trap.h vlaunchinfo) ------------ */
static void
orc_trap_vl(OSB *b, struct trap *t)
{
    if (t->ttyp == ROLLING_BOULDER_TRAP)
        osb_f(b, ",\"launch2\":[%d,%d]", (int) t->launch2.x,
              (int) t->launch2.y);
    else if (is_pit(t->ttyp))
        osb_f(b, ",\"conjoined\":%d", (int) t->conjoined);
    else if (t->ttyp == SQKY_BOARD)
        osb_f(b, ",\"tnote\":%d", (int) t->tnote);
    else if (t->launch_otyp)
        osb_f(b, ",\"launch_otyp\":%d", (int) t->launch_otyp);
    osb_put(b, "}");
}

/* ---- one square -------------------------------------------------------- */
static void
orc_sq_text(OSB *b, int x, int y)
{
    struct rm *lev = &levl[x][y];
    struct trap *t;
    struct engr *e;

    osb_clear(b);
    osb_f(b, "sq %d %d typ=%d flags=%d lit=%d", x, y, (int) lev->typ,
          (int) lev->flags, (int) lev->lit);
    /* O1 (M5c): a door's mask (the same bits as flags, named for what a
       reader looks for), and the room-edge and orientation bits, as the
       level rows hold them; each is left out when 0 */
    if (IS_DOOR(lev->typ) || lev->typ == SDOOR)
        osb_f(b, " doormask=%d", (int) lev->doormask);
    if (lev->edge)
        osb_f(b, " edge=%d", (int) lev->edge);
    if (lev->horizontal)
        osb_f(b, " horizontal=%d", (int) lev->horizontal);
    if ((t = t_at(x, y)) != 0) {
        osb_f(b, " trap={\"ttyp\":%d,\"seen\":%d,\"once\":%d,\"madeby_u\":%d,"
                 "\"dnum\":%d,\"dlevel\":%d,\"launch\":[%d,%d]",
              (int) t->ttyp, (int) t->tseen, (int) t->once,
              (int) t->madeby_u, (int) t->dst.dnum, (int) t->dst.dlevel,
              (int) t->launch.x, (int) t->launch.y);
        orc_trap_vl(b, t);
    }
    for (e = head_engr; e; e = e->nxt_engr)
        if (e->engr_x == x && e->engr_y == y) {
            osb_put(b, " engr={\"text\":");
            osb_str(b, e->engr_txt[actual_text]);
            osb_f(b, ",\"type\":%d,\"guardobjects\":%d,\"nowipeout\":%d,"
                     "\"time\":%ld}",
                  (int) e->engr_type, (int) e->guardobjects,
                  (int) e->nowipeout, e->engr_time);
            break;
        }
    {
        NhRegion *reg = visible_region_at(x, y);

        if (reg)
            osb_f(b, " region={\"gas\":%d,\"glyph\":%d,\"ttl\":%ld}",
                  reg->glyph == cmap_to_glyph(S_poisoncloud), reg->glyph,
                  reg->ttl);
    }
    if (svl.level.objects[x][y]) {
        osb_put(b, " pile=");
        orc_chain(b, svl.level.objects[x][y], TRUE);
    }
}


/* ---- partial lines ------------------------------------------------------
   A `sq`, `mon` or `hero` line written after the first one for the same
   square, monster or hero lists only the fields whose value changed; a field
   that is gone is written with the zero of its kind (0, "", [] or {}). */
struct orc_kv { char *k, *v; };

/* split "head k=v k=v" into its head (the words before the first field) and
   its fields; the text is copied */
static int
orc_split(const char *text, char **head, struct orc_kv *kv, int max)
{
    char *t = strdup(text), *p = t, *start;
    int n = 0, depth = 0, quoted = 0, esc = 0;

    *head = NULL;
    while (*p) {
        start = p;
        for (; *p; p++) {
            if (quoted) {
                if (esc)
                    esc = 0;
                else if (*p == '\\')
                    esc = 1;
                else if (*p == '"')
                    quoted = 0;
                continue;
            }
            if (*p == '"')
                quoted = 1;
            else if (*p == '[' || *p == '{')
                depth++;
            else if (*p == ']' || *p == '}')
                depth--;
            else if (*p == ' ' && depth == 0)
                break;
        }
        if (*p)
            *p++ = '\0';
        {
            char *eq = strchr(start, '=');
            int isfield = eq && eq > start;
            char *c;

            for (c = start; isfield && c < eq; c++)
                if (!isalnum((unsigned char) *c) && *c != '_')
                    isfield = 0;
            if (isfield && n < max) {
                *eq = '\0';
                kv[n].k = start;
                kv[n++].v = eq + 1;
            } else if (!isfield && n == 0) {
                /* a word of the head: keep the text up to here */
                if (!*head)
                    *head = start;
                else
                    start[-1] = ' ';
            }
        }
    }
    if (!*head)
        *head = t;
    kv[n].k = NULL;
    (void) t;
    return n;
}

static const char *
orc_zero(const char *v)
{
    return *v == '[' ? "[]" : *v == '{' ? "{}" : *v == '"' ? "\"\"" : "0";
}

/* the line to write for `now`, given `old` (the last full text, or NULL);
   NULL when nothing differs. Returns a malloc'd string. */
static char *
orc_delta(const char *now, const char *old)
{
    struct orc_kv nk[256], ok[256];
    char *nh, *oh;
    OSB b = { 0, 0, 0 };
    int nn, on, i, j, any = 0;

    if (!old)
        return strdup(now);
    if (!strcmp(now, old))
        return NULL;
    nn = orc_split(now, &nh, nk, 255);
    on = orc_split(old, &oh, ok, 255);
    osb_put(&b, nh);
    for (i = 0; i < nn; i++) {
        for (j = 0; j < on && strcmp(ok[j].k, nk[i].k); j++)
            ;
        if (j == on || strcmp(ok[j].v, nk[i].v)) {
            osb_f(&b, " %s=%s", nk[i].k, nk[i].v);
            any = 1;
        }
    }
    for (j = 0; j < on; j++) {
        for (i = 0; i < nn && strcmp(ok[j].k, nk[i].k); i++)
            ;
        if (i == nn) {
            osb_f(&b, " %s=%s", ok[j].k, orc_zero(ok[j].v));
            any = 1;
        }
    }
    if (!any) {
        free(b.p);
        return NULL;
    }
    return b.p;
}

/* ---- the level block --------------------------------------------------- */
static const char orc_b64[] =
    "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz+/";

/* one plane of a row: each square's value as 2 base-64 characters, a run of
   3 or more equal values as the value and `{n}` */
static void
orc_plane(OSB *b, const char *name, int y, int (*val)(int, int))
{
    int x, run;

    osb_f(b, " %s=", name);
    for (x = 0; x < COLNO; x += run) {
        int v = val(x, y) & 4095;

        for (run = 1; x + run < COLNO && (val(x + run, y) & 4095) == v;
             run++)
            ;
        osb_f(b, "%c%c", orc_b64[v >> 6], orc_b64[v & 63]);
        if (run >= 3)
            osb_f(b, "{%d}", run);
        else if (run == 2)
            osb_f(b, "%c%c", orc_b64[v >> 6], orc_b64[v & 63]);
    }
}

static int orc_v_typ(int x, int y) { return levl[x][y].typ + 128; }
static int orc_v_flg(int x, int y) { return levl[x][y].flags; }
static int orc_v_sv(int x, int y) { return levl[x][y].seenv; }
static int orc_v_rm(int x, int y) { return levl[x][y].roomno; }
static int
orc_v_bit(int x, int y)
{
    struct rm *l = &levl[x][y];

    return l->horizontal | (l->lit << 1) | (l->waslit << 2) | (l->edge << 3)
           | (l->candig << 4);
}

static void
orc_level_flags(OSB *b)
{
    struct levelflags *f = &svl.level.flags;

    osb_f(b, "{\"noteleport\":%d,\"hardfloor\":%d,\"nommap\":%d,"
             "\"shortsighted\":%d,\"has_temple\":%d,\"has_shop\":%d,"
             "\"has_vault\":%d,\"has_zoo\":%d,\"has_court\":%d,"
             "\"has_morgue\":%d,\"has_beehive\":%d,\"has_barracks\":%d,"
             "\"has_swamp\":%d,\"has_town\":%d,\"sokoban_rules\":%d,"
             "\"is_maze_lev\":%d,\"is_cavernous_lev\":%d,\"arboreal\":%d,"
             "\"rndmongen\":%d,\"deathdrops\":%d,\"graveyard\":%d,"
             "\"noautosearch\":%d,\"fumaroles\":%d,\"stormy\":%d,"
             "\"temperature\":%d,\"nfountains\":%d,\"nsinks\":%d,"
             "\"debug_mongen\":%d}",
          f->noteleport, f->hardfloor, f->nommap, f->shortsighted,
          f->has_temple, f->has_shop, f->has_vault, f->has_zoo, f->has_court,
          f->has_morgue, f->has_beehive, f->has_barracks, f->has_swamp,
          f->has_town, f->sokoban_rules, f->is_maze_lev, f->is_cavernous_lev,
          f->arboreal, f->rndmongen, f->deathdrops, f->graveyard,
          f->noautosearch, f->fumaroles, f->stormy, (int) f->temperature,
          (int) f->nfountains, (int) f->nsinks, (int) iflags.debug_mongen);
}

/* Y2 (M6a): svu.updest and svd.dndest, where a level change without stairs
   lands; no line for a level that has neither */
static void
orc_dest_line(OSB *b)
{
    dest_area *up = &svu.updest, *dn = &svd.dndest;

    if (!up->lx && !dn->lx)
        return;
    osb_clear(b);
    osb_f(b, "level dest updest=[%d,%d,%d,%d,%d,%d,%d,%d]",
          (int) up->lx, (int) up->ly, (int) up->hx, (int) up->hy,
          (int) up->nlx, (int) up->nly, (int) up->nhx, (int) up->nhy);
    osb_f(b, " dndest=[%d,%d,%d,%d,%d,%d,%d,%d]",
          (int) dn->lx, (int) dn->ly, (int) dn->hx, (int) dn->hy,
          (int) dn->nlx, (int) dn->nly, (int) dn->nhx, (int) dn->nhy);
    orc_emit(b->p);
}

/* forget the squares and monsters of the level that was left */
static void
orc_reset_level(void)
{
    int x, y, i;

    for (x = 0; x < COLNO; x++)
        for (y = 0; y < ROWNO; y++) {
            free(orc_sq[x][y]);
            orc_sq[x][y] = NULL;
        }
    for (i = 0; i < orc_nmons; i++)
        free(orc_mons[i].text);
    orc_nmons = 0;
}

/* O1 (M5c): svd.doors, the door squares in C's order (add_door); written in
   the level block and again, alone, when the list changes */
static char *orc_doors_last;

static void
orc_doors_line(OSB *b, int force)
{
    int i;

    osb_clear(b);
    osb_f(b, "level doors n=%d", gd.doorindex);
    for (i = 0; i < gd.doorindex && svd.doors; i++)
        osb_f(b, " %d,%d", (int) svd.doors[i].x, (int) svd.doors[i].y);
    if (force || !orc_doors_last || strcmp(orc_doors_last, b->p)) {
        free(orc_doors_last);
        orc_doors_last = strdup(b->p);
        orc_emit(b->p);
    }
}

/* O1 (M6a): the level's regions (svn.n_regions, gr.regions) and timers
   (gt.timer_base), each written in the level block and again when it
   changes, as the doors are */
static char *orc_regions_last, *orc_timers_last;

static void
orc_list_emit(OSB *b, char **last, int force)
{
    if (force || !*last || strcmp(*last, b->p)) {
        free(*last);
        *last = strdup(b->p);
        orc_emit(b->p);
    }
}

static void
orc_region_text(OSB *b, NhRegion *r)
{
    int i;

    osb_f(b, "{\"box\":[%d,%d,%d,%d],\"rects\":[", r->bounding_box.lx,
          r->bounding_box.ly, r->bounding_box.hx, r->bounding_box.hy);
    for (i = 0; i < r->nrects; i++)
        osb_f(b, "%s[%d,%d,%d,%d]", i ? "," : "", r->rects[i].lx,
              r->rects[i].ly, r->rects[i].hx, r->rects[i].hy);
    osb_f(b, "],\"attach_2_u\":%d,\"attach_2_m\":%u,\"ttl\":%ld,"
             "\"expire_f\":%d,\"can_enter_f\":%d,\"enter_f\":%d,"
             "\"can_leave_f\":%d,\"leave_f\":%d,\"inside_f\":%d,"
             "\"player_flags\":%u,\"visible\":%d,\"glyph\":%d,\"arg\":%d,"
             "\"monsters\":[",
          (int) r->attach_2_u, r->attach_2_m, r->ttl, (int) r->expire_f,
          (int) r->can_enter_f, (int) r->enter_f, (int) r->can_leave_f,
          (int) r->leave_f, (int) r->inside_f, r->player_flags,
          (int) r->visible, r->glyph, r->arg.a_int);
    for (i = 0; i < r->n_monst; i++)
        osb_f(b, "%s%u", i ? "," : "", r->monsters[i]);
    osb_put(b, "]");
    if (r->enter_msg) {
        osb_put(b, ",\"enter_msg\":");
        osb_str(b, r->enter_msg);
    }
    if (r->leave_msg) {
        osb_put(b, ",\"leave_msg\":");
        osb_str(b, r->leave_msg);
    }
    osb_put(b, "}");
}

static void
orc_timer_text(OSB *b, timer_element *t)
{
    osb_f(b, "{\"kind\":%d,\"func\":%d,\"when\":%ld", (int) t->kind,
          (int) t->func_index, t->timeout);
    if (t->kind == TIMER_LEVEL)
        osb_f(b, ",\"x\":%ld,\"y\":%ld", t->arg.a_long >> 16,
              t->arg.a_long & 0xffffL);
    else if (t->kind == TIMER_OBJECT && !t->needs_fixup)
        osb_f(b, ",\"o_id\":%u", t->arg.a_obj->o_id);
    osb_put(b, "}");
}

static void
orc_lists(OSB *b, int force)
{
    int i;
    timer_element *t;

    osb_clear(b);
    osb_f(b, "level regions n=%d list=[", svn.n_regions);
    for (i = 0; i < svn.n_regions; i++) {
        if (i)
            osb_put(b, ",");
        orc_region_text(b, gr.regions[i]);
    }
    osb_put(b, "]");
    orc_list_emit(b, &orc_regions_last, force);
    for (i = 0, t = gt.timer_base; t; t = t->next)
        i++;
    osb_clear(b);
    osb_f(b, "level timers n=%d list=[", i);
    for (t = gt.timer_base; t; t = t->next) {
        orc_timer_text(b, t);
        if (t->next)
            osb_put(b, ",");
    }
    osb_put(b, "]");
    orc_list_emit(b, &orc_timers_last, force);
}

/* set while `stash` writes a level block for later (oracle_stash) */
static int orc_stashing;

/* O1 (M6c): `@endgame` (NH_ORACLE_ENDGAME): what the end of the game reads
   and no other line holds, and the bubbles of the Planes of Water and Air in
   C's list order (svb.bbubbles). A line is written when it changed. */
boolean oracle_bubble_up = FALSE; /* mkmaze.c movebubbles: which way the list
                                     was walked last */

static void
orc_end_emit(OSB *b, char **last, int force)
{
    if (force || !*last || strcmp(*last, b->p)) {
        free(*last);
        *last = strdup(b->p);
        orc_emit(b->p);
    }
}

static void
orc_endgame(int force)
{
    static char *last_end = 0, *last_bub = 0;
    static int on = -1;
    OSB *b = &orc_line;
    struct bubble *bb;
    int i, n = 0;

    if (on < 0)
        on = getenv("NH_ORACLE_ENDGAME") != 0;
    if (!on)
        return;
    osb_clear(b);
    osb_f(b, "level endgame tune=%.5s uheard=%d uopened=%d ascended=%d "
             "alignbase=%d,%d ugangr=%d ublesscnt=%d udg_cnt=%u "
             "invpos=%d,%d gehennom=%d pets=%ld conflict=%d",
          svt.tune, (int) u.uevent.uheard_tune,
          (int) u.uevent.uopened_dbridge, (int) u.uevent.ascended,
          (int) u.ualignbase[0], (int) u.ualignbase[1], u.ugangr,
          u.ublesscnt, u.udg_cnt, (int) svi.inv_pos.x, (int) svi.inv_pos.y,
          (int) u.uevent.gehennom_entered, u.uconduct.pets, !!Conflict);
    orc_end_emit(b, &last_end, force);
    if (!svb.bbubbles)
        return;
    osb_clear(b);
    osb_f(b, "level bubbles up=%d list=[", (int) oracle_bubble_up);
    for (bb = svb.bbubbles; bb; bb = bb->next) {
        /* [x, y, dx, dy, width, height, row masks] */
        osb_f(b, "%s[%d,%d,%d,%d,%d,%d", n++ ? "," : "", (int) bb->x,
              (int) bb->y, (int) bb->dx, (int) bb->dy, (int) bb->bm[0],
              (int) bb->bm[1]);
        for (i = 0; i < (int) bb->bm[1]; i++)
            osb_f(b, ",%d", (int) bb->bm[i + 2]);
        osb_put(b, "]");
    }
    osb_put(b, "]");
    orc_end_emit(b, &last_bub, force);
}

/* O1 (M6c): the script's staging that no des.* call or command does:
   `set KEY VALUE`, `jump inv`, `jump X Y`, `beside portal`, `crowd NAME`,
   `identify`; 0 when it could not be done */
static int
orc_free_spot(int x, int y)
{
    struct monst *m;

    if (!isok(x, y))
        return 0;
    if ((m = m_at(x, y)) != 0)
        mongone(m);
    if (!SPACE_POS(levl[x][y].typ) && !IS_DOOR(levl[x][y].typ))
        levl[x][y].typ = ROOM;
    teleds(x, y, TELEDS_NO_FLAGS);
    return 1;
}

/* `ORC_NAME` with `_` for each space */
static void
orc_unscore(char *s)
{
    for (; *s; s++)
        if (*s == '_')
            *s = ' ';
}

/* `set spell NAME N`: the memory of a spell, learned if she does not know it */
static int
orc_set_spell(const char *name, int know)
{
    int otyp, i;

    for (otyp = FIRST_SPELL; otyp <= LAST_SPELL; otyp++)
        if (OBJ_NAME(objects[otyp]) && !strcmpi(OBJ_NAME(objects[otyp]), name))
            break;
    if (otyp > LAST_SPELL)
        return 0;
    for (i = 0; i < MAXSPELL; i++)
        if (svs.spl_book[i].sp_id == NO_SPELL
            || svs.spl_book[i].sp_id == otyp) {
            svs.spl_book[i].sp_id = otyp;
            svs.spl_book[i].sp_lev = objects[otyp].oc_level;
            svs.spl_book[i].sp_know = know;
            return 1;
        }
    return 0;
}

/* `set skill NAME N`: N is P_UNSKILLED (1) ... P_GRAND_MASTER (6) */
static int
orc_set_skill(const char *name, int level)
{
    int i;

    for (i = P_FIRST_WEAPON; i < P_NUM_SKILLS; i++)
        if (!strcmpi(skill_name(i), name)) {
            P_SKILL(i) = level;
            if (P_MAX_SKILL(i) < level)
                P_MAX_SKILL(i) = level;
            return 1;
        }
    return 0;
}

/* O1 (M7a): the `set` items of magic, prayer and the form; 0 for no such key */
static int
orc_set_magic(const char *key, const char *val, const char *val2)
{
    static const char *const attr[A_MAX] = { "str", "int", "wis",
                                             "dex", "con", "cha" };
    char name[64];
    struct obj *o;
    int i, n = atoi(val2 ? val2 : val);

    Strcpy(name, val);
    orc_unscore(name);
    for (i = 0; i < A_MAX; i++)
        if (!strcmp(key, attr[i])) {
            ABASE(i) = n;
            if (AMAX(i) < n)
                AMAX(i) = n;
            disp.botl = TRUE;
            return 1;
        }
    if (!strcmp(key, "blesscnt"))
        u.ublesscnt = n;
    else if (!strcmp(key, "angry"))
        u.ugangr = n;
    else if (!strcmp(key, "alignbase")) {
        /* converted: the current alignment, the original one stays */
        u.ualign.type = u.ualignbase[A_CURRENT] = n;
        disp.botl = TRUE;
    } else if (!strcmp(key, "mtimedone"))
        u.mtimedone = n;
    else if (!strcmp(key, "mh")) {
        u.mh = n;
        if (u.mhmax < n)
            u.mhmax = n;
        disp.botl = TRUE;
    } else if (!strcmp(key, "lycn")) {
        int mndx = name_to_mon(name, (int *) 0);

        if (mndx < LOW_PM && strcmp(name, "none"))
            return 0;
        set_ulycn(mndx);
    } else if (!strcmp(key, "forget")) {
        /* the role's starting spells hold the first letters */
        for (i = 0; i < MAXSPELL; i++)
            svs.spl_book[i].sp_id = NO_SPELL, svs.spl_book[i].sp_know = 0;
    } else if (!strcmp(key, "spell"))
        return val2 && orc_set_spell(name, n);
    else if (!strcmp(key, "skill"))
        return val2 && orc_set_skill(name, n);
    else if (!strcmp(key, "age")) {
        for (o = gi.invent; o; o = o->nobj)
            if (o->invlet == val[0]) {
                o->age = n;
                return 1;
            }
        return 0;
    } else
        return 0;
    return 1;
}

/* O1 (M7b): the character the game gave her, for the trace's header */
void
oracle_chosen(void)
{
    char buf[BUFSZ];
    int i = flags.initrole, j = flags.initrace, k = flags.initgend,
        l = flags.initalign;

    if (i < 0 || j < 0 || k < 0 || l < 0)
        return;
    Sprintf(buf, "%s %s %s %s",
            (flags.female && roles[i].name.f) ? roles[i].name.f
                                              : roles[i].name.m,
            races[j].noun, genders[flags.female ? 1 : 0].adj, aligns[l].adj);
    for (i = 0; buf[i]; i++)
        if (buf[i] == ' ')
            buf[i] = '/';
    {
        char line[BUFSZ];

        Sprintf(line, "=== chosen %s", buf);
        rnglog_note(line);
    }
}

/* O1 (M7b): C's own choice of a character, which the shim leaves out */
void
oracle_choose(void)
{
    if (!genl_player_setup(80)) {
        rnglog_note("!! the choice of a character was quit");
        exit(0);
    }
}

/* O1 (M7b): the `set` items of the hero's food, light, artifacts and
   genocide; 0 for no such key */
static int
orc_set_hero(const char *key, const char *val, const char *val2)
{
    char name[64];
    struct obj *o;
    int n = atoi(val2 ? val2 : val), mndx;

    if (!strcmp(key, "hunger")) {
        u.uhunger = n;
        newuhs(FALSE);
        return 1;
    }
    if (!strcmp(key, "confused")) {
        make_confused((long) n, FALSE);
        return 1;
    }
    if (!strcmp(key, "glib")) {
        make_glib(n);
        return 1;
    }
    if (!strcmp(key, "hallu") || !strcmp(key, "blind")
        || !strcmp(key, "sick") || !strcmp(key, "vomiting")) {
        if (key[0] == 'h')
            make_hallucinated((long) n, FALSE, 0L);
        else if (key[0] == 'b')
            make_blinded((long) n, FALSE);
        else if (key[0] == 's')
            make_sick((long) n, "a scene", FALSE, SICK_VOMITABLE);
        else
            make_vomiting((long) n, FALSE);
        return 1;
    }
    if (!strcmp(key, "genocided")) {
        Strcpy(name, val);
        orc_unscore(name);
        if ((mndx = name_to_mon(name, (int *) 0)) < LOW_PM)
            return 0;
        svm.mvitals[mndx].mvflags |= (G_GENOD | G_NOCORPSE);
        return 1;
    }
    if (strcmp(key, "fuel") && strcmp(key, "rot") && strcmp(key, "artifact")
        && strcmp(key, "hatch"))
        return -1;
    for (o = gi.invent; o; o = o->nobj)
        if (o->invlet == val[0])
            break;
    if (!o || !val2)
        return 0;
    if (!strcmp(key, "fuel"))
        o->age = n; /* a lamp's or candle's turns of light left */
    else if (!strcmp(key, "rot"))
        o->age = svm.moves - n; /* a corpse n turns old */
    else if (!strcmp(key, "hatch")) {
        stop_timer(HATCH_EGG, obj_to_any(o)); /* an egg hatching in n turns */
        return start_timer((long) n, TIMER_OBJECT, HATCH_EGG, obj_to_any(o));
    }
    else {
        Strcpy(name, val2);
        orc_unscore(name);
        o = oname(o, name, ONAME_NO_FLAGS);
        return o->oartifact != 0;
    }
    return 1;
}

#include "orcforms.h"

int
oracle_stage(const char *item)
{
    char key[32], val[64], val2[64];
    struct trap *t;
    int x, y, n, mndx, got;

    if ((got = sscanf(item, "set %31s %63s %63s", key, val, val2)) >= 2) {
        n = atoi(val);
        if ((x = orc_set_forms(key, val, got == 3 ? val2 : (char *) 0)) >= 0)
            return x;
        if ((x = orc_set_hero(key, val, got == 3 ? val2 : (char *) 0)) >= 0)
            return x;
        if (orc_set_magic(key, val, got == 3 ? val2 : (char *) 0))
            return 1;
        if (!strcmp(key, "tune"))
            Sprintf(svt.tune, "%.5s", val);
        else if (!strcmp(key, "uheard"))
            u.uevent.uheard_tune = n;
        else if (!strcmp(key, "record"))
            u.ualign.record = n;
        else if (!strcmp(key, "level"))
            u.ulevel = n; /* the number alone: resist_conflict() reads it */
        else if (!strcmp(key, "luck"))
            u.uluck = n;
        else if (!strcmp(key, "confused"))
            make_confused((long) n, FALSE);
        else if (!strcmp(key, "deaf"))
            make_deaf((long) n, FALSE);
        else if (!strcmp(key, "sanctum")) {
            /* every altar of the level becomes a high altar: des.altar makes
               one only inside a temple */
            for (x = 1; x < COLNO; x++)
                for (y = 0; y < ROWNO; y++)
                    if (IS_ALTAR(levl[x][y].typ))
                        levl[x][y].altarmask |= AM_SHRINE | AM_SANCTUM;
        } else
            return 0;
        return 1;
    }
    if (!strcmp(item, "identify")) {
        identify_pack(0, FALSE);
        return 1;
    }
    if (!strcmp(item, "jump inv"))
        return orc_free_spot(svi.inv_pos.x, svi.inv_pos.y);
    if (sscanf(item, "jump %d %d", &x, &y) == 2)
        return orc_free_spot(x, y);
    if (!strcmp(item, "alone")) {
        /* only the angels stay: no other monster to read a scroll or to die
           first */
        struct monst *mtmp, *next;

        for (mtmp = fmon; mtmp; mtmp = next) {
            next = mtmp->nmon;
            if (!DEADMONSTER(mtmp) && mtmp->data != &mons[PM_ANGEL])
                mongone(mtmp);
        }
        dmonsfree();
        return 1;
    }
    if (!strcmp(item, "beside portal")) {
        for (t = gf.ftrap; t; t = t->ntrap)
            if (t->ttyp == MAGIC_PORTAL)
                return orc_free_spot(t->tx - 1, t->ty);
        return 0;
    }
    if (sscanf(item, "crowd %63[^\n]", val) == 1) {
        if ((mndx = name_to_mon(val, (int *) 0)) < LOW_PM)
            return 0;
        /* every air square of the level: the bubbles of the Water level */
        for (n = 0, x = 1; x < COLNO; x++)
            for (y = 0; y < ROWNO; y++)
                if (levl[x][y].typ == AIR && !MON_AT(x, y) && !u_at(x, y)
                    && makemon(&mons[mndx], x, y, MM_NOGRP))
                    n++;
        return n > 0;
    }
    return 0;
}

static void
orc_level_block(void)
{
    OSB *b = &orc_line;
    int x, y, i;
    stairway *st;

    orc_reset_level();
    osb_clear(b);
    osb_f(b, "level begin dnum=%d dlevel=%d depth=%d ledger=%d cols=%d "
             "rows=%d nroom=%d flags=",
          (int) u.uz.dnum, (int) u.uz.dlevel, (int) depth(&u.uz),
          (int) ledger_no(&u.uz), COLNO, ROWNO, (int) svn.nroom);
    orc_level_flags(b);
    osb_f(b, " special={\"rogue\":%d,\"water\":%d,\"air\":%d,\"fire\":%d,"
             "\"earth\":%d,\"astral\":%d,\"stronghold\":%d,\"knox\":%d,"
             "\"medusa\":%d,\"oracle\":%d,\"valley\":%d,\"sanctum\":%d,"
             "\"wiz1\":%d,\"bigroom\":%d,\"juiblex\":%d,\"mineend\":%d,"
             "\"sokoban\":%d,\"endgame\":%d,\"hell\":%d,\"quest\":%d,"
             "\"mines\":%d,\"wtower\":%d,\"vtower\":%d,\"invocation\":%d}",
          Is_rogue_level(&u.uz), Is_waterlevel(&u.uz), Is_airlevel(&u.uz),
          Is_firelevel(&u.uz), Is_earthlevel(&u.uz), Is_astralevel(&u.uz),
          Is_stronghold(&u.uz), Is_knox(&u.uz), Is_medusa_level(&u.uz),
          Is_oracle_level(&u.uz), Is_valley(&u.uz), Is_sanctum(&u.uz),
          Is_wiz1_level(&u.uz), Is_bigroom(&u.uz), Is_juiblex_level(&u.uz),
          Is_mineend_level(&u.uz), In_sokoban(&u.uz), In_endgame(&u.uz),
          Inhell, In_quest(&u.uz), In_mines(&u.uz), On_W_tower_level(&u.uz),
          In_V_tower(&u.uz), Invocation_lev(&u.uz));
    if (orc_stashing)
        osb_put(b, " stash=1");
    orc_emit(b->p);
    /* O6: the looks C shuffled at the start: each kind whose description is
       not its own, as otyp:descr_idx (o_init.c shuffle, randomize_gem_colors) */
    osb_clear(b);
    osb_f(b, "level looks");
    for (i = 0; i < NUM_OBJECTS; i++)
        if (objects[i].oc_descr_idx != i)
            osb_f(b, " %d:%d", i, (int) objects[i].oc_descr_idx);
    orc_emit(b->p);
    for (y = 0; y < ROWNO; y++) {
        osb_clear(b);
        osb_f(b, "level row %d", y);
        orc_plane(b, "typ", y, orc_v_typ);
        orc_plane(b, "flags", y, orc_v_flg);
        orc_plane(b, "bits", y, orc_v_bit);
        orc_plane(b, "seenv", y, orc_v_sv);
        orc_plane(b, "roomno", y, orc_v_rm);
        orc_emit(b->p);
    }
    for (i = 0; i < svn.nroom; i++) {
        struct mkroom *r = &svr.rooms[i];

        osb_clear(b);
        osb_f(b, "level room %d rtype=%d lx=%d hx=%d ly=%d hy=%d rlit=%d "
                 "irregular=%d doorct=%d nsubrooms=%d fdoor=%d orig_rtype=%d "
                 "resident=%u",
              i, (int) r->rtype, (int) r->lx, (int) r->hx, (int) r->ly,
              (int) r->hy, (int) r->rlit, (int) r->irregular,
              (int) r->doorct, (int) r->nsubrooms, r->fdoor,
              (int) r->orig_rtype, r->resident ? r->resident->m_id : 0);
        orc_emit(b->p);
    }
    orc_doors_line(b, 1);
    orc_dest_line(b);
    for (st = gs.stairs; st; st = st->next) {
        osb_clear(b);
        osb_f(b, "level stair %d,%d up=%d ladder=%d to=%d,%d traversed=%d",
              (int) st->sx, (int) st->sy, (int) st->up, (int) st->isladder,
              (int) st->tolev.dnum, (int) st->tolev.dlevel,
              (int) st->u_traversed);
        orc_emit(b->p);
    }
    /* O7 (F135): the floor in C's order, fobj from its head (the newest
       first): a replay puts the objects down in this order, not by o_id */
    {
        struct obj *fo;

        osb_clear(b);
        osb_put(b, "level floor");
        for (fo = fobj; fo; fo = fo->nobj)
            osb_f(b, " %u", fo->o_id);
        orc_emit(b->p);
    }
    orc_lists(b, 1);
    orc_endgame(1);
    orc_dnum = u.uz.dnum;
    orc_dlevel = u.uz.dlevel;
}

/* ---- monsters ---------------------------------------------------------- */
/* O1 (M5c): the whole of the extensions of a shopkeeper, a priest and a
   vault guard (mextra.h): eshk with its bill, epri, egd with its corridor */
static void
orc_epri(OSB *b, struct epri *e)
{
    osb_f(b, " epri={\"shralign\":%d,\"shroom\":%d,\"shrpos\":[%d,%d],"
             "\"shrdnum\":%d,\"shrdlevel\":%d,\"cheapskate_count\":%u,"
             "\"intone_time\":%ld,\"enter_time\":%ld,"
             "\"hostile_time\":%ld,\"peaceful_time\":%ld}",
          (int) e->shralign, (int) e->shroom, (int) e->shrpos.x,
          (int) e->shrpos.y, (int) e->shrlevel.dnum, (int) e->shrlevel.dlevel,
          e->cheapskate_count, e->intone_time, e->enter_time, e->hostile_time,
          e->peaceful_time);
}

static void
orc_eshk(OSB *b, struct eshk *e)
{
    int i;

    osb_f(b, " eshk={\"following\":%d,\"shk\":[%d,%d],\"shd\":[%d,%d],"
             "\"shoptype\":%d,\"shoproom\":%d,\"billct\":%d,"
             "\"robbed\":%ld,\"credit\":%ld,\"debit\":%ld,\"loan\":%ld,"
             "\"surcharge\":%d,\"dismiss_kops\":%d,"
             "\"shdnum\":%d,\"shdlevel\":%d,\"break_seq\":%ld,"
             "\"seq_peaceful\":%d,\"visitct\":%d,\"customer\":",
          (int) e->following, (int) e->shk.x, (int) e->shk.y,
          (int) e->shd.x, (int) e->shd.y, e->shoptype, (int) e->shoproom,
          e->billct, e->robbed, e->credit, e->debit, e->loan,
          (int) e->surcharge, (int) e->dismiss_kops, (int) e->shoplevel.dnum,
          (int) e->shoplevel.dlevel, e->break_seq, (int) e->seq_peaceful,
          e->visitct);
    osb_str(b, e->customer);
    osb_put(b, ",\"shknam\":");
    osb_str(b, e->shknam);
    osb_put(b, ",\"bill\":[");
    for (i = 0; i < e->billct && i < BILLSZ; i++)
        osb_f(b, "%s[%u,%d,%ld,%ld]", i ? "," : "", e->bill[i].bo_id,
              (int) e->bill[i].useup, e->bill[i].price, e->bill[i].bquan);
    osb_put(b, "]");
    /* X3: bill_p == -1000, the bill left behind (shk.c:295, :776, :5001) */
    if (e->bill_p == (struct bill_x *) -1000)
        osb_put(b, ",\"bill_left\":1");
    osb_put(b, "}");
}

static void
orc_egd(OSB *b, struct egd *e)
{
    int i;

    osb_f(b, " egd={\"fcbeg\":%d,\"fcend\":%d,\"vroom\":%d,"
             "\"gdx\":%d,\"gdy\":%d,\"ogx\":%d,\"ogy\":%d,"
             "\"gddnum\":%d,\"gddlevel\":%d,\"warncnt\":%d,"
             "\"dropgoldcnt\":%d,\"gddone\":%d,\"witness\":%d,"
             "\"fakecorr\":[",
          e->fcbeg, e->fcend, e->vroom, (int) e->gdx, (int) e->gdy,
          (int) e->ogx, (int) e->ogy, (int) e->gdlevel.dnum,
          (int) e->gdlevel.dlevel, (int) e->warncnt, (int) e->dropgoldcnt,
          (int) e->gddone, (int) e->witness);
    for (i = 0; i < e->fcend && i < FCSIZ; i++)
        osb_f(b, "%s[%d,%d,%d,%d]", i ? "," : "", (int) e->fakecorr[i].fx,
              (int) e->fakecorr[i].fy, (int) e->fakecorr[i].ftyp,
              (int) e->fakecorr[i].flags);
    osb_put(b, "]}");
}

static void
orc_mon_text(OSB *b, struct monst *m, int offlevel)
{
    int i;

    osb_clear(b);
    osb_f(b, "mon %u mnum=%d species=%d cham=%d x=%d y=%d mux=%d muy=%d "
             "mhp=%d mhpmax=%d m_lev=%d movement=%d mtame=%d mpeaceful=%d "
             "malign=%d mcansee=%d mcanmove=%d",
          m->m_id, (int) m->mnum, (int) monsndx(m->data), (int) m->cham,
          (int) m->mx, (int) m->my, (int) m->mux, (int) m->muy, m->mhp,
          m->mhpmax, (int) m->m_lev, (int) m->movement, (int) m->mtame,
          (int) m->mpeaceful, (int) m->malign, (int) m->mcansee,
          (int) m->mcanmove);
    osb_put(b, " mtrack=[");
    for (i = 0; i < MTSZ; i++)
        osb_f(b, "%s[%d,%d]", i ? "," : "", (int) m->mtrack[i].x,
              (int) m->mtrack[i].y);
    osb_put(b, "]");
#define MF(f) if (m->f) osb_f(b, " " #f "=%ld", (long) m->f)
    MF(mappearance); MF(m_ap_type); MF(mintrinsics); MF(mextrinsics);
    MF(seen_resistance); MF(mspec_used); MF(female); MF(minvis);
    MF(invis_blkd); MF(perminvis); MF(mcan); MF(mburied); MF(mundetected);
    MF(mspeed); MF(permspeed); MF(mrevived); MF(mcloned); MF(mavenge);
    MF(mflee); MF(mfleetim); MF(msleeping); MF(mblinded); MF(mstun);
    MF(mfrozen); MF(mconf); MF(mtrapped); MF(mleashed); MF(isshk);
    MF(isminion); MF(isgd); MF(ispriest); MF(iswiz); MF(wormno);
    MF(mtemplit); MF(meverseen); MF(mspotted); MF(mwandexp); MF(mgenmklev);
    MF(mstrategy); MF(mtrapseen); MF(mlstmv); MF(mstate); MF(migflags);
    MF(misc_worn_check); MF(weapon_check); MF(meating);
#undef MF
    if (m->mgoal.x || m->mgoal.y)
        osb_f(b, " mgoal=[%d,%d]", (int) m->mgoal.x, (int) m->mgoal.y);
    if (m->mw)
        osb_f(b, " mw=%u", m->mw->o_id);
    if (m->wormno) { /* O7: the tail's squares, the tail end first, and the growth time */
        coord seg[MAXWORMLEN_ORC];
        long grow;
        int k, nseg = oracle_wtail(m->wormno, seg, MAXWORMLEN_ORC, &grow);

        osb_f(b, " wtail={\"grow\":%ld,\"sq\":[", grow);
        for (k = 0; k < nseg; k++)
            osb_f(b, "%s[%d,%d]", k ? "," : "", (int) seg[k].x, (int) seg[k].y);
        osb_put(b, "]}");
    }
    if (offlevel)
        osb_put(b, " offlevel=1");
    if (m->mextra) {
        if (has_mgivenname(m)) {
            osb_put(b, " mgivenname=");
            osb_str(b, MGIVENNAME(m));
        }
        osb_f(b, " mcorpsenm=%d", MCORPSENM(m));
        if (has_emin(m))
            osb_f(b, " emin={\"min_align\":%d,\"renegade\":%d}",
                  (int) EMIN(m)->min_align, (int) EMIN(m)->renegade);
        if (has_edog(m)) {
            struct edog *e = EDOG(m);

            osb_f(b, " edog={\"droptime\":%ld,\"dropdist\":%u,\"apport\":%d,"
                     "\"whistletime\":%ld,\"hungrytime\":%ld,"
                     "\"ogoal\":[%d,%d],\"abuse\":%d,\"revivals\":%d,"
                     "\"mhpmax_penalty\":%d,\"killed_by_u\":%d}",
                  e->droptime, e->dropdist, e->apport, e->whistletime,
                  e->hungrytime, (int) e->ogoal.x, (int) e->ogoal.y,
                  e->abuse, e->revivals, e->mhpmax_penalty,
                  (int) e->killed_by_u);
        }
        if (has_epri(m))
            orc_epri(b, EPRI(m));
        if (has_eshk(m))
            orc_eshk(b, ESHK(m));
        if (has_egd(m))
            orc_egd(b, EGD(m));
    }
    if (m->minvent) {
        osb_put(b, " minvent=");
        orc_chain(b, m->minvent, FALSE);
    }
}

static struct orc_mon *
orc_find_mon(unsigned id)
{
    int i;

    for (i = 0; i < orc_nmons; i++)
        if (orc_mons[i].id == id)
            return &orc_mons[i];
    return NULL;
}

static struct orc_mon *
orc_add_mon(unsigned id)
{
    if (orc_nmons == orc_capmons) {
        orc_capmons = orc_capmons ? orc_capmons * 2 : 64;
        orc_mons = (struct orc_mon *) realloc(orc_mons,
                                              orc_capmons * sizeof *orc_mons);
    }
    orc_mons[orc_nmons].id = id;
    orc_mons[orc_nmons].text = NULL;
    orc_mons[orc_nmons].seen = 0;
    return &orc_mons[orc_nmons++];
}

/* ---- the hero ---------------------------------------------------------- */

/* O1 (M7a, `@magic`): spells, skills, the form and what prayer and magic
   read; written only for a scenario that asks, so an older trace records the
   same bytes again */
static void
orc_hero_magic(OSB *b)
{
    static int on = -1;
    int i, n;

    if (on < 0)
        on = getenv("NH_ORACLE_MAGIC") != 0;
    if (!on)
        return;
    /* [otyp, level, memory], in the order of the spell letters */
    osb_put(b, " spells=[");
    for (i = 0; i < MAXSPELL && svs.spl_book[i].sp_id != NO_SPELL; i++)
        osb_f(b, "%s[%d,%d,%d]", i ? "," : "", (int) svs.spl_book[i].sp_id,
              (int) svs.spl_book[i].sp_lev, svs.spl_book[i].sp_know);
    /* [skill, level, maximum, advance] of each the role can learn */
    osb_put(b, "] skills=[");
    for (i = n = 0; i < P_NUM_SKILLS; i++)
        if (P_MAX_SKILL(i) > P_ISRESTRICTED || P_SKILL(i) > P_ISRESTRICTED)
            osb_f(b, "%s[%d,%d,%d,%d]", n++ ? "," : "", i, (int) P_SKILL(i),
                  (int) P_MAX_SKILL(i), (int) P_ADVANCE(i));
    osb_f(b, "] weaponslots=%d skillsadvanced=%d", u.weapon_slots,
          u.skills_advanced);
    osb_f(b, " mh=%d mhmax=%d mtimedone=%d ulevelmax=%d", u.mh, u.mhmax,
          u.mtimedone, u.ulevelmax);
    /* the hero's own attributes and their peaks, saved while polymorphed */
    osb_put(b, " macurr=[");
    for (i = 0; i < A_MAX; i++)
        osb_f(b, "%s%d", i ? "," : "", (int) u.macurr.a[i]);
    osb_put(b, "] mamax=[");
    for (i = 0; i < A_MAX; i++)
        osb_f(b, "%s%d", i ? "," : "", (int) u.mamax.a[i]);
    osb_put(b, "] amax=[");
    for (i = 0; i < A_MAX; i++)
        osb_f(b, "%s%d", i ? "," : "", (int) AMAX(i));
    osb_put(b, "] uhpinc=[");
    for (i = 0; i < u.ulevel && i < MAXULEV; i++)
        osb_f(b, "%s%d", i ? "," : "", (int) u.uhpinc[i]);
    osb_put(b, "] ueninc=[");
    for (i = 0; i < u.ulevel && i < MAXULEV; i++)
        osb_f(b, "%s%d", i ? "," : "", (int) u.ueninc[i]);
    osb_f(b, "] uspellprot=%d usptime=%d uspmtime=%d ugifts=%d",
          (int) u.uspellprot, (int) u.usptime, (int) u.uspmtime, u.ugifts);
    /* the letter the pack gave last: the next one follows it (assigninvlet) */
    osb_f(b, " lastinvnr=%d", gl.lastinvnr);
    osb_f(b, " umconf=%u", u.umconf);
}

static void orc_hero_forms(OSB *b); /* orcforms.h */

static void
orc_hero_text(OSB *b)
{
    int i, c = 0;
    int tcnt, tpnt;
    coord *tr;

    osb_clear(b);
    osb_f(b, "hero x=%d y=%d dnum=%d dlevel=%d hp=%d hpmax=%d "
             "ulevel=%d str=%d luck=%d uluck=%d moreluck=%d align=%d "
             "alignrecord=%d alignabuse=%d uhave=%d moves=%ld ident=%u "
             "umovement=%d utrap=%u utraptype=%u uswallow=%d ustuck=%u "
             "usteed=%u uundetected=%d uinvulnerable=%d umonnum=%d "
             "umonster=%d ac=%d nv_range=%d xray_range=%d uhunger=%d uhs=%u "
             "role=%d race=%d gold=%ld ux0=%d uy0=%d uz0=%d,%d uinwater=%d "
             "ulycn=%d mfemale=%d uexp=%ld uen=%d uenmax=%d usleep=%d "
             "qexpelled=%d udemigod=%d invoked=%d verbose=%d in_mklev=%d "
             "no_of_wizards=%d debug_mongen=%d uswldtim=%u usick_type=%d "
             "uhppeak=%d ublessed=%d multi=%d mon_moving=%d "
             "int=%d wis=%d dex=%d con=%d cha=%d",
          (int) u.ux, (int) u.uy, (int) u.uz.dnum, (int) u.uz.dlevel,
          u.uhp, u.uhpmax, u.ulevel,
          (int) acurr(A_STR), (int) Luck, (int) u.uluck, (int) u.moreluck,
          (int) u.ualign.type, (int) u.ualign.record, (int) u.ualign.abuse,
          (int) (u.uhave.amulet | u.uhave.bell << 1 | u.uhave.book << 2
                 | u.uhave.menorah << 3 | u.uhave.questart << 4),
          svm.moves, svc.context.ident, (int) u.umovement, u.utrap,
          u.utraptype, (int) u.uswallow, u.ustuck ? u.ustuck->m_id : 0,
          u.usteed ? u.usteed->m_id : 0, (int) u.uundetected,
          (int) u.uinvulnerable, u.umonnum, u.umonster, u.uac, u.nv_range,
          u.xray_range, u.uhunger, u.uhs, (int) gu.urole.mnum,
          (int) gu.urace.mnum, money_cnt(gi.invent), (int) u.ux0, (int) u.uy0,
          (int) u.uz0.dnum, (int) u.uz0.dlevel, (int) u.uinwater, u.ulycn,
          (int) u.mfemale, (long) u.uexp, u.uen, u.uenmax, (int) u.usleep,
          (int) u.uevent.qexpelled, (int) u.uevent.udemigod,
          (int) u.uevent.invoked, (int) flags.verbose, (int) gi.in_mklev,
          (int) svc.context.no_of_wizards, (int) iflags.debug_mongen,
          u.uswldtim, (int) u.usick_type, u.uhppeak, (int) u.ublessed,
          gm.multi, (int) svc.context.mon_moving,
          /* T25: the other five of the six attributes (str is above), the
             base values, as end.c done's adjattrib(A_CON, -1) leaves them */
          (int) ABASE(A_INT), (int) ABASE(A_WIS), (int) ABASE(A_DEX),
          (int) ABASE(A_CON), (int) ABASE(A_CHA));
    /* O1 (M5c): the shops and the vault the hero is in (ushops: room number
       + 3, as C keeps them), the travel goal and how she moves */
    osb_f(b, " uinvault=%d tx=%d ty=%d run=%u travel=%d", u.uinvault,
          (int) u.tx, (int) u.ty, svc.context.run, (int) svc.context.travel);
    osb_put(b, " ushops=[");
    for (i = 0; u.ushops[i]; i++)
        osb_f(b, "%s%d", i ? "," : "", (int) u.ushops[i]);
    osb_put(b, "] ushops0=[");
    for (i = 0; u.ushops0[i]; i++)
        osb_f(b, "%s%d", i ? "," : "", (int) u.ushops0[i]);
    osb_put(b, "]");
    /* M7c: the quest's leader and its end */
    osb_f(b, " leader_m_id=%u leader_is_dead=%d got_thanks=%d qcompleted=%d",
          svq.quest_status.leader_m_id,
          (int) svq.quest_status.leader_is_dead,
          (int) svq.quest_status.got_thanks, (int) u.uevent.qcompleted);
    /* X3 (F197): the o_id of the hero's coins, 0 for none; (F160) the chain
       of delayed killers after svk.killer: [id,format,name] for each */
    {
        struct obj *gold = gi.invent ? findgold(gi.invent) : (struct obj *) 0;
        struct kinfo *kp;

        osb_f(b, " goldoid=%u", gold ? gold->o_id : 0U);
        osb_put(b, " dkillers=[");
        for (kp = svk.killer.next, i = 0; kp; kp = kp->next, i++) {
            osb_f(b, "%s[%d,%d,", i ? "," : "", kp->id, kp->format);
            osb_str(b, kp->name);
            osb_put(b, "]");
        }
        osb_put(b, "]");
    }
    /* O1 (M6a): the pending level change and the dig in progress */
    osb_f(b, " utotype=%d digging={\"effort\":%d,\"level\":[%d,%d],"
             "\"pos\":[%d,%d],\"lastdigtime\":%ld,\"down\":%d,"
             "\"chew\":%d,\"warned\":%d,\"quiet\":%d}",
          (int) u.utotype, svc.context.digging.effort,
          (int) svc.context.digging.level.dnum,
          (int) svc.context.digging.level.dlevel,
          (int) svc.context.digging.pos.x, (int) svc.context.digging.pos.y,
          svc.context.digging.lastdigtime, (int) svc.context.digging.down,
          (int) svc.context.digging.chew, (int) svc.context.digging.warned,
          (int) svc.context.digging.quiet);
    /* F2 (F171, F178): why the hero is helpless, as a text */
    osb_put(b, " multi_reason=");
    osb_str(b, gm.multi_reason ? gm.multi_reason : "");
    /* [property, extrinsic, blocked, intrinsic] for each that is set */
    osb_put(b, " props=[");
    for (i = 1; i <= LAST_PROP; i++) {
        struct prop *p = &u.uprops[i];

        if (p->extrinsic || p->blocked || p->intrinsic) {
            osb_f(b, "%s[%d,%ld,%ld,%ld]", c++ ? "," : "", i, p->extrinsic,
                  p->blocked, p->intrinsic);
        }
    }
    osb_put(b, "]");
    oracle_track(&tcnt, &tpnt, &tr);
    osb_f(b, " track={\"cnt\":%d,\"pnt\":%d,\"sq\":[", tcnt, tpnt);
    for (i = 0; i < tcnt; i++) {
        /* newest last: the ring read from its oldest square */
        int k = (tpnt - tcnt + i + 100 * 2) % 100;

        osb_f(b, "%s[%d,%d]", i ? "," : "", (int) tr[k].x, (int) tr[k].y);
    }
    osb_put(b, "]}");
    orc_hero_magic(b);
    orc_hero_forms(b);
    osb_put(b, " pack=");
    orc_chain(b, gi.invent, FALSE);
}

/* ---- full state and changes -------------------------------------------- */
static void
orc_vitals(int all)
{
    int i;
    char buf[96];

    if (!orc_vit_init || all) {
        for (i = LOW_PM; i < NUMMONS; i++) {
            orc_vit[i].born = orc_vit[i].died = 0;
            orc_vit[i].flags = (uchar) (mons[i].geno & G_NOCORPSE);
        }
        orc_vit_init = 1;
    }
    for (i = LOW_PM; i < NUMMONS; i++) {
        struct mvitals *v = &svm.mvitals[i];

        if (v->born != orc_vit[i].born || v->died != orc_vit[i].died
            || v->mvflags != orc_vit[i].flags) {
            snprintf(buf, sizeof buf, "vitals %d born=%d died=%d flags=%d", i,
                     (int) v->born, (int) v->died, (int) v->mvflags);
            orc_emit(buf);
            orc_vit[i].born = v->born;
            orc_vit[i].died = v->died;
            orc_vit[i].flags = v->mvflags;
        }
    }
}

/* write the lines that differ from what was written last; `all` first
   starts a level block: the level, every square with something on it, every
   monster, the hero and the vitals */
static void
orc_diff(int all)
{
    OSB *b = &orc_line;
    int x, y, i;
    struct monst *m;

    if (!all && (u.uz.dnum != orc_dnum || u.uz.dlevel != orc_dlevel))
        all = 1;
    if (all) {
        orc_level_block();
        free(orc_hero);
        orc_hero = NULL;
    }
    for (y = 0; y < ROWNO; y++)
        for (x = 1; x < COLNO; x++) {
            orc_sq_text(b, x, y);
            if (all) {
                /* the rows of the block hold the terrain; a square with a
                   trap, an engraving or objects is written as well */
                orc_sq[x][y] = strdup(b->p);
                if (strstr(b->p, " trap=") || strstr(b->p, " engr=")
                    || strstr(b->p, " region=") || strstr(b->p, " pile="))
                    orc_emit(b->p);
            } else {
                char *d = orc_delta(b->p, orc_sq[x][y]);

                if (d) {
                    free(orc_sq[x][y]);
                    orc_sq[x][y] = strdup(b->p);
                    orc_emit(d);
                    free(d);
                }
            }
        }
    if (!all) {
        orc_doors_line(b, 0);
        orc_lists(b, 0);
        orc_endgame(0);
    }
    for (i = 0; i < orc_nmons; i++)
        orc_mons[i].seen = 0;
    for (m = fmon; m; m = m->nmon) {
        struct orc_mon *o = orc_find_mon(m->m_id);

        orc_mon_text(b, m, 0);
        if (!o)
            o = orc_add_mon(m->m_id);
        o->seen = 1;
        {
            char *d = orc_delta(b->p, o->text);

            if (d) {
                free(o->text);
                o->text = strdup(b->p);
                orc_emit(d);
                free(d);
            }
        }
    }
    for (i = 0; i < orc_nmons;) {
        if (!orc_mons[i].seen) {
            char buf[48];

            snprintf(buf, sizeof buf, "mongone %u", orc_mons[i].id);
            orc_emit(buf);
            free(orc_mons[i].text);
            orc_mons[i] = orc_mons[--orc_nmons];
        } else
            i++;
    }
    if (orc_stashing)
        return;
    orc_hero_text(b);
    {
        char *d = orc_delta(b->p, orc_hero);

        if (d) {
            free(orc_hero);
            orc_hero = strdup(b->p);
            orc_emit(d);
            free(d);
        }
    }
    orc_vitals(all);
    fflush(rnglog_out());
}

/* ---- the plain level (O1, M5c) ------------------------------------------
   NH_ORACLE_PLAINLEVEL: the Dungeons of Doom name a file of themed rooms
   (dat/dungeon.lua:13), so makerooms (mklev.c:415) asks Lua for every room.
   For a `level-*` scenario the kit takes the path of create_room (mklev.c:423):
   the file name of the dungeon is emptied, and a theme state that an earlier
   level loaded is closed and forgotten (nhl_done, gl.luathemes), so that
   makerooms and themerooms_post_level_generate find no themes. The kit runs C
   with -D and pick_room has `|| wizard` (mkroom.c:237): flags.debug is 0
   while makelevel runs. */
static int orc_saved_debug = -1;

void
oracle_mklev_begin(void)
{
    lua_State *themes;

    if (getenv("NH_ORACLE_NODEBUG")) { /* O1 (M6b): until oracle_mklev_done */
        orc_saved_debug = flags.debug;
        flags.debug = FALSE;
    }
    if (!getenv("NH_ORACLE_PLAINLEVEL"))
        return;
    themes = (lua_State *) gl.luathemes[u.uz.dnum];
    if (themes) {
        nhl_done(themes);
        gl.luathemes[u.uz.dnum] = (genericptr_t) 0;
    }
    svd.dungeons[u.uz.dnum].themerms[0] = '\0';
    if (orc_saved_debug < 0)
        orc_saved_debug = flags.debug;
    flags.debug = FALSE;
}

void
oracle_mklev_end(void)
{
    if (getenv("NH_ORACLE_NODEBUG"))
        return; /* restored after level_finalize_topology */
    if (orc_saved_debug >= 0)
        flags.debug = orc_saved_debug;
    orc_saved_debug = -1;
}

/* NH_ORACLE_PLAINLEVEL=topologize: C's path without themed rooms sets
   roomno only in level_finalize_topology (mklev.c:1561), after makecorridors,
   so finddpos (good_rm_wall_doorpos, mklev.c:100) finds no door and the level
   has no corridor. This variant sets roomno of each room as it is made, as
   the Lua path does (sp_lev.c build_room), so that the rest of makelevel runs
   as in a game: doors, corridors, niches, shops, temples. A deviation from C,
   named so by the switch. `fill` also sets needfill = FILL_NORMAL. */
void
oracle_room_made(void)
{
    const char *v = getenv("NH_ORACLE_PLAINLEVEL");

    if (v && svn.nroom > 0
        && (!strcmp(v, "topologize") || !strcmp(v, "fill"))) {
        struct mkroom *r = &svr.rooms[svn.nroom - 1];

        topologize(r);
        /* `fill`: what sp_lev.c build_room sets after that, so that
           fill_ordinary_room makes monsters, traps and furniture */
        if (!strcmp(v, "fill"))
            r->needfill = FILL_NORMAL;
    }
}

/* ---- entry points ------------------------------------------------------ */
void
oracle_full(void)
{
    orc_init();
    if (!orc_state_on || !rnglog_enabled)
        return;
    orc_diff(1);
    orc_ready = 1;
}

void
oracle_changed(void)
{
    orc_init();
    if (!orc_ready || !rnglog_enabled)
        return;
    orc_diff(0);
}

/* O6: before the log is switched on, C's view is made from the map as it is
   now. A scene that changes terrain after finalize_level (des.terrain) asks
   for no new view, so C would go on seeing through a new wall.
   F94: a recalculation alone is not enough. des.terrain sets levl[][].typ
   only (sel_set_ter, set_levltyp in mkmaze.c), with no block_point, and
   vision_recalc reads the table of clear squares (is_clear, vision.c) that
   vision_reset built in finalize_level (makemap_prepost, cmd.c). So the
   table is built again from the map first, as goto_level does. */
void
oracle_vision_refresh(void)
{
    if (program_state.in_moveloop && u.ux) {
        vision_reset();
        gv.vision_full_recalc = 1;
        vision_recalc(0);
    }
}

/* O1 (M6a): `stash`, before `log on`, keeps the block of the level the hero
   is on (a destination she visits first, so that C restores it) and writes it
   at `log on` ahead of the current level's */
static char *orc_stash;
static size_t orc_stash_len;

void
oracle_stash(void)
{
    FILE *mem;
    char *text = NULL;
    size_t len = 0;

    orc_init();
    if (!orc_state_on || !program_state.in_moveloop
        || !(mem = open_memstream(&text, &len)))
        return;
    orc_tab = mem;
    orc_stashing = 1;
    orc_diff(1);
    orc_stashing = 0;
    orc_tab = NULL;
    fclose(mem);
    orc_reset_level();
    orc_dnum = orc_dlevel = -1;
    orc_stash = (char *) realloc(orc_stash, orc_stash_len + len + 1);
    memcpy(orc_stash + orc_stash_len, text, len + 1);
    orc_stash_len += len;
    free(text);
}

/* O1 (M6a): `@nowizard` clears flags.debug at `log on`, restores it at
   `log off`: in wizard mode C asks about teleports and does not let lava
   kill. A named deviation of the kit. */
static int orc_saved_wizard = -1;

void
oracle_log_off(void)
{
    if (orc_saved_wizard >= 0)
        flags.debug = orc_saved_wizard;
    orc_saved_wizard = -1;
}

/* the log was switched on: the first block, unless a block was written */
static void orc_dgn_block(void); /* orclevel.h */

void
oracle_log_on(void)
{
    orc_init();
    if (getenv("NH_ORACLE_NODEBUG")) { /* O1 (M6b): the dungeon, no level */
        orc_dgn_block();
        return;
    }
    if (getenv("NH_ORACLE_NOWIZARD") && orc_saved_wizard < 0) {
        orc_saved_wizard = flags.debug;
        flags.debug = FALSE;
    }
    if (orc_stash) {
        fputs(orc_stash, rnglog_out());
        free(orc_stash);
        orc_stash = NULL;
        orc_stash_len = 0;
    }
    if (orc_state_on && program_state.in_moveloop)
        oracle_full();
}

/* `trapset X Y once N`: a field of struct trap that no des.* call sets
   (vault_tele wants a teleport trap with once=1, mklev.c makevtele) */
int
oracle_trapset(const char *args)
{
    int x, y, n;
    struct trap *t;

    if (sscanf(args, "%d %d once %d", &x, &y, &n) != 3
        || !(t = t_at((coordxy) x, (coordxy) y)))
        return 0;
    t->once = n;
    return 1;
}

/* `maketrap X Y TTYP`: maketrap (trap.c) at a square of the scene. des.trap
   puts a vibrating square at the invocation square of its own choice
   (sp_lev.c create_trap), not where the scene asks */
int
oracle_maketrap(const char *args)
{
    int x, y, typ;

    if (sscanf(args, "%d %d %d", &x, &y, &typ) != 3)
        return 0;
    return maketrap((coordxy) x, (coordxy) y, typ) != 0;
}

/* a mark of newgame(): the whole state at makedog, changes at later ones */
void
oracle_step(const char *name)
{
    orc_init();
    if (!orc_state_on)
        return;
    if (!strcmp(name, "makedog"))
        oracle_full();
    else
        oracle_changed();
}

/* right before rhack(0) in moveloop_core */
void
oracle_turn(void)
{
    orc_init();
    if (orc_turns_on)
        oracle_changed();
}

/* ---- calls ------------------------------------------------------------- */
static void
orc_call_begin(const char *fn, struct monst *m, const char *args)
{
    char buf[512];

    oracle_changed();
    snprintf(buf, sizeof buf, "call %s %u%s%s", fn, m ? m->m_id : 0,
             args[0] ? " " : "", args);
    if (!m)
        snprintf(buf, sizeof buf, "call %s -%s%s", fn, args[0] ? " " : "",
                 args);
    orc_emit(buf);
}

static void
orc_call_end(const char *fn, const char *ret)
{
    char buf[128];

    oracle_changed();
    snprintf(buf, sizeof buf, "ret %s %s", fn, ret);
    orc_emit(buf);
    fflush(rnglog_out());
}

static const char *
orc_sp(struct permonst *p, char *buf)
{
    if (!p)
        return "-";
    snprintf(buf, 16, "%d", (int) monsndx(p));
    return buf;
}

/* the real functions: the patch renames their definitions */
extern int postmov(struct monst *, struct permonst *, coordxy, coordxy, int,
                   unsigned, boolean, boolean, boolean);
extern int mfndpos_real(struct monst *, struct mfndposdata *, long);
extern void set_apparxy_real(struct monst *);
extern int m_move_real(struct monst *, int);
extern int postmov_real(struct monst *, struct permonst *, coordxy, coordxy,
                        int, unsigned, boolean, boolean, boolean);
extern int dog_move_real(struct monst *, int);
extern void m_dowear_real(struct monst *, boolean);
extern int mon_wield_item_real(struct monst *);
extern boolean mpickstuff_real(struct monst *);
extern boolean onscary_real(coordxy, coordxy, struct monst *);
extern struct monst *makemon_real(struct permonst *, coordxy, coordxy,
                                  mmflags_nht);
extern int newcham_real(struct monst *, struct permonst *, unsigned);
extern void mon_arrive_real(struct monst *, int);
extern void u_collide_m_real(struct monst *);
extern void mnexto_real(struct monst *, unsigned);

int
mfndpos(struct monst *mon, struct mfndposdata *data, long flag)
{
    char a[96], r[24];
    int on = orc_call_on("mfndpos"), n, i;

    if (on) {
        snprintf(a, sizeof a, "flag=0x%lx", (unsigned long) flag);
        orc_call_begin("mfndpos", mon, a);
    }
    n = mfndpos_real(mon, data, flag);
    if (on) {
        oracle_changed();
        for (i = 0; i < data->cnt; i++) {
            snprintf(a, sizeof a, "poss %d,%d info=0x%lx",
                     (int) data->poss[i].x, (int) data->poss[i].y,
                     (unsigned long) data->info[i]);
            orc_emit(a);
        }
        snprintf(r, sizeof r, "%d", n);
        orc_call_end("mfndpos", r);
    }
    return n;
}

void
set_apparxy(struct monst *mtmp)
{
    int on = orc_call_on("set_apparxy");

    if (on)
        orc_call_begin("set_apparxy", mtmp, "");
    set_apparxy_real(mtmp);
    if (on)
        orc_call_end("set_apparxy", "-");
}

int
m_move(struct monst *mtmp, int after)
{
    char a[32], r[24];
    int on = orc_call_on("m_move"), n;

    if (on) {
        snprintf(a, sizeof a, "after=%d", after);
        orc_call_begin("m_move", mtmp, a);
    }
    n = m_move_real(mtmp, after);
    if (on) {
        snprintf(r, sizeof r, "%d", n);
        orc_call_end("m_move", r);
    }
    return n;
}

int
postmov(struct monst *mtmp, struct permonst *ptr, coordxy omx, coordxy omy,
        int mmoved, unsigned seenflgs, boolean can_tunnel,
        boolean can_unlock, boolean can_open)
{
    char a[256], r[24], sp[16];
    int on = orc_call_on("postmov"), n;

    if (on) {
        snprintf(a, sizeof a,
                 "ptr=%s omx=%d omy=%d mmoved=%d seenflgs=%u can_tunnel=%d "
                 "can_unlock=%d can_open=%d",
                 orc_sp(ptr, sp), (int) omx, (int) omy, mmoved, seenflgs,
                 (int) can_tunnel, (int) can_unlock, (int) can_open);
        orc_call_begin("postmov", mtmp, a);
    }
    n = postmov_real(mtmp, ptr, omx, omy, mmoved, seenflgs, can_tunnel,
                     can_unlock, can_open);
    if (on) {
        snprintf(r, sizeof r, "%d", n);
        orc_call_end("postmov", r);
    }
    return n;
}

int
dog_move(struct monst *mtmp, int after)
{
    char a[32], r[24];
    int on = orc_call_on("dog_move"), n;

    if (on) {
        snprintf(a, sizeof a, "after=%d", after);
        orc_call_begin("dog_move", mtmp, a);
    }
    n = dog_move_real(mtmp, after);
    if (on) {
        snprintf(r, sizeof r, "%d", n);
        orc_call_end("dog_move", r);
    }
    return n;
}

void
m_dowear(struct monst *mon, boolean creation)
{
    char a[32];
    int on = orc_call_on("m_dowear");

    if (on) {
        snprintf(a, sizeof a, "creation=%d", (int) creation);
        orc_call_begin("m_dowear", mon, a);
    }
    m_dowear_real(mon, creation);
    if (on)
        orc_call_end("m_dowear", "-");
}

int
mon_wield_item(struct monst *mon)
{
    char r[24];
    int on = orc_call_on("mon_wield_item"), n;

    if (on)
        orc_call_begin("mon_wield_item", mon, "");
    n = mon_wield_item_real(mon);
    if (on) {
        snprintf(r, sizeof r, "%d", n);
        orc_call_end("mon_wield_item", r);
    }
    return n;
}

boolean
mpickstuff(struct monst *mtmp)
{
    char r[24];
    int on = orc_call_on("mpickstuff");
    boolean n;

    if (on)
        orc_call_begin("mpickstuff", mtmp, "");
    n = mpickstuff_real(mtmp);
    if (on) {
        snprintf(r, sizeof r, "%d", (int) n);
        orc_call_end("mpickstuff", r);
    }
    return n;
}

boolean
onscary(coordxy x, coordxy y, struct monst *mtmp)
{
    char a[48], r[24];
    int on = orc_call_on("onscary");
    boolean n;

    if (on) {
        snprintf(a, sizeof a, "x=%d y=%d", (int) x, (int) y);
        orc_call_begin("onscary", mtmp, a);
    }
    n = onscary_real(x, y, mtmp);
    if (on) {
        snprintf(r, sizeof r, "%d", (int) n);
        orc_call_end("onscary", r);
    }
    return n;
}

struct monst *
makemon(struct permonst *ptr, coordxy x, coordxy y, mmflags_nht mmflags)
{
    char a[96], r[24], sp[16];
    int on = orc_call_on("makemon");
    struct monst *m;

    if (on) {
        snprintf(a, sizeof a, "ptr=%s x=%d y=%d mmflags=0x%lx",
                 orc_sp(ptr, sp), (int) x, (int) y, (unsigned long) mmflags);
        orc_call_begin("makemon", NULL, a);
    }
    m = makemon_real(ptr, x, y, mmflags);
    if (on) {
        snprintf(r, sizeof r, "%u", m ? m->m_id : 0);
        orc_call_end("makemon", r);
    }
    return m;
}

int
newcham(struct monst *mtmp, struct permonst *mdat, unsigned ncflags)
{
    char a[96], r[24], sp[16];
    int on = orc_call_on("newcham"), n;

    if (on) {
        snprintf(a, sizeof a, "mdat=%s ncflags=0x%x", orc_sp(mdat, sp),
                 ncflags);
        orc_call_begin("newcham", mtmp, a);
    }
    n = newcham_real(mtmp, mdat, ncflags);
    if (on) {
        snprintf(r, sizeof r, "%d", n);
        orc_call_end("newcham", r);
    }
    return n;
}

void
mon_arrive(struct monst *mtmp, int when)
{
    char a[32];
    int on = orc_call_on("mon_arrive");

    if (on) {
        oracle_changed();
        orc_mon_text(&orc_line, mtmp, 1);
        orc_emit(orc_line.p);
        snprintf(a, sizeof a, "when=%d", when);
        orc_call_begin("mon_arrive", mtmp, a);
    }
    mon_arrive_real(mtmp, when);
    if (on)
        orc_call_end("mon_arrive", "-");
}

/* Q1: the arrival of the hero on a square a monster holds (do.c) and the monster's move next to her
   (mon.c): the calls a scene about a crowded stair asserts */
void
u_collide_m(struct monst *mtmp)
{
    int on = orc_call_on("u_collide_m");

    if (on) {
        oracle_changed();
        orc_mon_text(&orc_line, mtmp, 0);
        orc_emit(orc_line.p);
        orc_call_begin("u_collide_m", mtmp, "");
    }
    u_collide_m_real(mtmp);
    if (on)
        orc_call_end("u_collide_m", "-");
}

void
mnexto(struct monst *mtmp, unsigned rlocflags)
{
    char a[32];
    int on = orc_call_on("mnexto");

    if (on) {
        snprintf(a, sizeof a, "rlocflags=0x%x", rlocflags);
        orc_call_begin("mnexto", mtmp, a);
    }
    mnexto_real(mtmp, rlocflags);
    if (on)
        orc_call_end("mnexto", "-");
}

/* ---- tables (script item `table <name> ...`, written to NH_ORACLE_TABLE) */
static void
orc_table_open(void)
{
    if (!orc_tab) {
        const char *p = getenv("NH_ORACLE_TABLE");

        orc_tab = p ? fopen(p, "w") : stderr;
        orc_diff(1);
    }
}

/* one plane of 0/1 values of row y: runs of 3 or more as `c{n}` */
static void
orc_bplane(OSB *b, const char *name, int y, int (*val)(int, int))
{
    int x, run;

    osb_f(b, " %s=", name);
    for (x = 0; x < COLNO; x += run) {
        int v = val(x, y) ? 1 : 0;

        for (run = 1; x + run < COLNO && (val(x + run, y) ? 1 : 0) == v;
             run++)
            ;
        if (run >= 3)
            osb_f(b, "%d{%d}", v, run);
        else
            osb_f(b, "%s", run == 2 ? (v ? "11" : "00") : (v ? "1" : "0"));
    }
}

static int orc_s_could(int x, int y) { return x >= 1 && couldsee(x, y); }
static int orc_s_can(int x, int y) { return x >= 1 && cansee(x, y); }
static int orc_s_lit(int x, int y) { return x >= 1 && levl[x][y].lit; }
static int orc_s_temp(int x, int y) { return x >= 1 && templit(x, y); }

/* the rows of the four planes; a row with no bit set is left out */
static void
orc_sight_rows(OSB *b)
{
    int x, y;

    for (y = 0; y < ROWNO; y++) {
        int any = 0;

        for (x = 1; x < COLNO; x++)
            any |= orc_s_could(x, y) | orc_s_can(x, y) | orc_s_lit(x, y)
                   | orc_s_temp(x, y);
        if (!any)
            continue;
        osb_clear(b);
        osb_f(b, "row %d", y);
        orc_bplane(b, "couldsee", y, orc_s_could);
        orc_bplane(b, "cansee", y, orc_s_can);
        orc_bplane(b, "lit", y, orc_s_lit);
        orc_bplane(b, "templit", y, orc_s_temp);
        orc_emit(b->p);
    }
}

static void
orc_sight_group(int n, int x, int y, const char *cond)
{
    OSB *b = &orc_line;
    struct obj *lamp = 0, *boulder = 0;
    int dx, dy, bx = 0, by = 0;

    u_on_newpos(x, y);
    if (!strcmp(cond, "blind")) {
        HBlinded = 1000L;
    } else if (!strcmp(cond, "pit")) {
        u.utrap = 5;
        u.utraptype = TT_PIT;
    } else if (!strcmp(cond, "lamp")) {
        lamp = mksobj(OIL_LAMP, TRUE, FALSE);
        lamp->age = 1000;
        lamp = addinv(lamp);
        begin_burn(lamp, FALSE);
    } else if (!strcmp(cond, "boulder")) {
        for (dx = 1; dx >= -1 && !boulder; dx--)
            for (dy = 0; dy >= -1 || dy == 0; dy = dy == 0 ? 1 : dy - 2) {
                if ((dx || dy) && isok(x + dx, y + dy)
                    && ACCESSIBLE(levl[x + dx][y + dy].typ)
                    && !OBJ_AT(x + dx, y + dy)) {
                    bx = x + dx, by = y + dy;
                    boulder = mksobj_at(BOULDER, bx, by, TRUE, FALSE);
                    block_point(bx, by);
                    break;
                }
                if (dy == -1)
                    break;
            }
    }
    gv.vision_full_recalc = 1;
    vision_recalc(0);
    osb_clear(b);
    osb_f(b, "group %d at=%d,%d cond=%s", n, x, y, cond);
    orc_emit(b->p);
    if (boulder) {
        orc_sq_text(b, bx, by);
        orc_emit(b->p);
    }
    orc_hero_text(b);
    orc_emit(b->p);
    orc_sight_rows(b);
    if (boulder) {
        delobj(boulder);
        unblock_point(bx, by);
    }
    if (lamp) {
        end_burn(lamp, TRUE);
        freeinv(lamp);
        obfree(lamp, (struct obj *) 0);
    }
    HBlinded = 0L;
    u.utrap = 0;
    gv.vision_full_recalc = 1;
    vision_recalc(0);
}

static void
orc_table_sight(const char *args)
{
    static const char *conds[] = { "normal", "blind", "pit", "lamp",
                                   "boulder" };
    char buf[512], *tok;
    int n = 0, i, x, y;

    orc_table_open();
    snprintf(buf, sizeof buf, "%s", args);
    for (tok = strtok(buf, " "); tok; tok = strtok(NULL, " "))
        if (sscanf(tok, "%d,%d", &x, &y) == 2)
            for (i = 0; i < 5; i++)
                orc_sight_group(n++, x, y, conds[i]);
    fflush(orc_tab);
}

/* the names of one monster: x_monnam over every article, with and without
   an adjective, every mask the wrappers use, called or not; then each
   wrapper */
static void
orc_name_row(OSB *b, struct monst *m, const char *what, const char *text)
{
    osb_clear(b);
    osb_f(b, "name %u %s text=", m->m_id, what);
    osb_str(b, text);
    orc_emit(b->p);
}

static void
orc_names_of(struct monst *m, const char *label)
{
    static const int masks[] = { 0, SUPPRESS_SADDLE, SUPPRESS_IT,
                                 SUPPRESS_IT | SUPPRESS_SADDLE, AUGMENT_IT,
                                 AUGMENT_IT | SUPPRESS_SADDLE,
                                 SUPPRESS_NAME, EXACT_NAME };
    OSB *b = &orc_line;
    char what[160], tmp[BUFSZ];
    int art, adj, mk, called;

    osb_clear(b);
    osb_f(b, "group %s mon=%u", label, m->m_id);
    orc_emit(b->p);
    orc_hero_text(b);
    orc_emit(b->p);
    orc_mon_text(b, m, 0);
    orc_emit(b->p);
    for (art = 0; art <= 3; art++)
        for (adj = 0; adj <= 1; adj++)
            for (mk = 0; mk < 8; mk++)
                for (called = 0; called <= 1; called++) {
                    snprintf(what, sizeof what,
                             "x_monnam article=%d adjective=%s suppress=0x%x "
                             "called=%d", art, adj ? "\"big\"" : "\"\"",
                             masks[mk], called);
                    orc_name_row(b, m, what,
                                 x_monnam(m, art, adj ? "big" : (char *) 0,
                                          masks[mk], called));
                }
#define W(nm, call) orc_name_row(b, m, "wrapper=" nm, call)
#define A(nm, art) do { snprintf(tmp, sizeof tmp, "wrapper=" nm " article=%d", \
                                 art); \
        orc_name_row(b, m, tmp, noname_monnam(m, art)); } while (0)
    W("l_monnam", l_monnam(m));
    W("mon_nam", mon_nam(m));
    W("Monnam", Monnam(m));
    W("noit_mon_nam", noit_mon_nam(m));
    W("noit_Monnam", noit_Monnam(m));
    W("some_mon_nam", some_mon_nam(m));
    W("Some_Monnam", Some_Monnam(m));
    for (art = 0; art <= 3; art++)
        A("noname_monnam", art);
    W("m_monnam", m_monnam(m));
    W("y_monnam", y_monnam(m));
    W("YMonnam", YMonnam(m));
    W("Adjmonnam adjective=\"big\"", Adjmonnam(m, "big"));
    W("a_monnam", a_monnam(m));
    W("Amonnam", Amonnam(m));
    W("distant_monnam article=0", distant_monnam(m, 0, tmp));
    W("distant_monnam article=1", distant_monnam(m, 1, tmp));
#undef W
#undef A
}

static struct monst *
orc_stage(int mndx, int x, int y)
{
    return makemon_real(&mons[mndx], (coordxy) x, (coordxy) y,
                        MM_NOGRP | MM_NOMSG | MM_NONAME | MM_ADJACENTOK);
}

/* `table names x,y` x10: the squares of seen, unseen, named, invisible,
   saddled, tame, peaceful, unique, disguised as an object, disguised as a
   monster */
static void
orc_table_names(const char *args)
{
    char buf[512], *tok;
    int xs[10], ys[10], n = 0, i;
    struct monst *m[10];
    struct obj *sad;

    snprintf(buf, sizeof buf, "%s", args);
    for (tok = strtok(buf, " "); tok && n < 10; tok = strtok(NULL, " "))
        if (sscanf(tok, "%d,%d", &xs[n], &ys[n]) == 2)
            n++;
    if (n < 10)
        return;
    m[0] = orc_stage(PM_JACKAL, xs[0], ys[0]);
    m[1] = orc_stage(PM_JACKAL, xs[1], ys[1]);
    m[2] = orc_stage(PM_JACKAL, xs[2], ys[2]);
    m[3] = orc_stage(PM_JACKAL, xs[3], ys[3]);
    m[4] = orc_stage(PM_PONY, xs[4], ys[4]);
    m[5] = orc_stage(PM_LITTLE_DOG, xs[5], ys[5]);
    m[6] = orc_stage(PM_GNOME, xs[6], ys[6]);
    m[7] = orc_stage(PM_MEDUSA, xs[7], ys[7]);
    m[8] = orc_stage(PM_GIANT_MIMIC, xs[8], ys[8]);
    m[9] = orc_stage(PM_GIANT_MIMIC, xs[9], ys[9]);
    for (i = 0; i < 10; i++)
        if (!m[i])
            return;
    for (i = 0; i < 10; i++)
        if (m[i]->mpeaceful && i != 6 && i != 5)
            m[i]->mpeaceful = 0;
    christen_monst(m[2], "Fang");
    mon_set_minvis(m[3], FALSE);
    m[3]->minvis = 1;
    sad = mksobj(SADDLE, TRUE, FALSE);
    mpickobj(m[4], sad);
    sad->owornmask = W_SADDLE;
    m[4]->misc_worn_check |= W_SADDLE;
    newedog(m[5]);
    initedog(m[5], TRUE);
    m[6]->mpeaceful = 1;
    /* the second mimic pretends to be a monster, the first an object */
    m[8]->m_ap_type = M_AP_OBJECT;
    m[8]->mappearance = BOULDER;
    m[9]->m_ap_type = M_AP_MONSTER;
    m[9]->mappearance = PM_JACKAL;
    orc_table_open();
    gv.vision_full_recalc = 1;
    vision_recalc(0);
    orc_diff(0);
    {
        static const char *labels[] = { "seen", "unseen", "named", "invisible",
                                        "saddled", "tame", "peaceful",
                                        "unique", "disguised_object",
                                        "disguised_monster" };
        for (i = 0; i < 10; i++)
            orc_names_of(m[i], labels[i]);
    }
    fflush(orc_tab);
}

/* `table mondata`: every predicate of include/mondata.h that X0 generated
   (orcmondata.h) over every species, tab separated, one row per species,
   the raw value of the macro (a mask for infravision and the like) */
static void
orc_table_mondata(const char *args)
{
    const char *path = getenv("NH_ORACLE_TABLE");
    FILE *f = path ? fopen(path, "w") : stderr;
    int i;
    struct permonst *ptr;

    (void) args;
    fprintf(f, "species\tname");
#define P(n) fprintf(f, "\t%s", #n);
#include "orcmondata.h"
#undef P
    fprintf(f, "\n");
    for (i = LOW_PM; i < NUMMONS; i++) {
        ptr = &mons[i];
        fprintf(f, "%d\t%s", i, ptr->pmnames[NEUTRAL]
                                    ? ptr->pmnames[NEUTRAL]
                                    : ptr->pmnames[MALE]);
#define P(n) fprintf(f, "\t%ld", (long) (n(ptr)));
#include "orcmondata.h"
#undef P
        fprintf(f, "\n");
    }
    fclose(f);
}

/* the driver's `mkmon <mndx|-> <x> <y> <flags>` item: one call of makemon
   from the script, outside any game command (makemon-all, makemon-random) */
void
oracle_mkmon(int mndx, int x, int y, unsigned long flags)
{
    (void) makemon(mndx < 0 ? (struct permonst *) 0 : &mons[mndx],
                   (coordxy) x, (coordxy) y, (mmflags_nht) flags);
}

/* the driver's `makedog` item: the pet of the options, as at the start */
void
oracle_makedog(void)
{
    (void) makedog();
}

/* the driver's `hungry N` item: each pet's hungrytime is moves + N */
void
oracle_hungry(int n)
{
    struct monst *m;

    for (m = fmon; m; m = m->nmon)
        if (m->mtame && has_edog(m))
            EDOG(m)->hungrytime = svm.moves + n;
    oracle_changed(); /* Q1: the new state is written now, before the next key */
}

/* the driver's `monset NAME FIELD VALUE` item: change every monster of the species NAME
   (underscores for spaces): hp, hpmax, tame (VALUE 1: tamedog), asleep, peaceful, traps (mtrapseen).
   Returns how many monsters it changed: the driver fails a monset that changed none */
int
oracle_monset(const char *args)
{
    char nm[64], f[32], *c;
    long v = 0;
    int mndx, n = 0;
    struct monst *m;

    if (sscanf(args, "%63s %31s %ld", nm, f, &v) < 2)
        return 0;
    for (c = nm; *c; c++)
        if (*c == '_')
            *c = ' ';
    mndx = name_to_mon(nm, (int *) 0);
    if (mndx < 0)
        return 0;
    for (m = fmon; m; m = m->nmon) {
        /* a shapeshifter is of its species by cham too (a vampire made as a bat or a fog cloud) */
        if (monsndx(m->data) != mndx && m->cham != mndx)
            continue;
        n++;
        if (!strcmp(f, "hp"))
            m->mhp = (int) v;
        else if (!strcmp(f, "hpmax"))
            m->mhpmax = (int) v;
        else if (!strcmp(f, "tame"))
            (void) tamedog(m, (struct obj *) 0, FALSE);
        else if (!strcmp(f, "asleep")) /* Q1: msleeping = v, as des.monster's asleep */
            m->msleeping = (unsigned) v;
        else if (!strcmp(f, "peaceful"))
            m->mpeaceful = (unsigned) v;
        else if (!strcmp(f, "frozen")) /* O1 (M7c): cannot move for v turns */
            m->mfrozen = (unsigned) v, m->mcanmove = !v;
        else if (!strcmp(f, "stun"))
            m->mstun = (unsigned) v;
        else if (!strcmp(f, "conf"))
            m->mconf = (unsigned) v;
        else if (!strcmp(f, "blind"))
            m->mcansee = !v, m->mblinded = 0;
        else if (!strcmp(f, "can"))
            m->mcan = (unsigned) v;
        else if (!strcmp(f, "trapped"))
            m->mtrapped = (unsigned) v;
        else if (!strcmp(f, "traps"))
            m->mtrapseen = (unsigned long) v;
        else if (!strcmp(f, "flee")) { /* O6: flees for v turns (0: until it stops by itself) */
            m->mflee = 1;
            m->mfleetim = (unsigned) v;
        }
    }
    /* Q1 (F107): the state after the change is written now, before the next key: a replay
       that follows the lines applies it, and the first key sees the pets tame */
    oracle_changed();
    return n;
}

#include "orcattack.h"

/* the driver's `table <name> <args>` item */
void
oracle_table(const char *what)
{
    if (!strncmp(what, "sight", 5))
        orc_table_sight(what + 5);
    else if (!strncmp(what, "names", 5))
        orc_table_names(what + 5);
    else if (!strncmp(what, "mondata", 7))
        orc_table_mondata(what + 7);
    else if (!strncmp(what, "mhitm", 5))
        orc_table_mhitm(what + 5);
}

/* ---- the dungeon and the levels (O1, M6b) */
#include "orclevel.h"
