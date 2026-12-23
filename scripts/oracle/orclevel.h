/* Oracle kit (scripts/oracle), O1 (M6b): the dungeon and the levels.
   build.sh copies this file to src/orclevel.h of its C copy; oraclestate.h
   includes it at its end. Everything here runs only for a scenario with
   `@nodebug` (NH_ORACLE_NODEBUG), so that no older trace changes: the block
   of the dungeon (`level dgn ...`), the two marks around load_special and the
   mark at the end of mklev (`level mark ...`), the added lines of a level
   block, and the script item `mklv`, which makes a level of the dungeon by
   C's own mklev. The formats are in tests/oracle/README.md. */

/* the kit switch that stands in for `wizard` in makemaz (SPLEVTYPE) and in
   nhl_get_debug_themerm_name (THEMERM, THEMERMFILL) */
int
oracle_lvl(void)
{
    return getenv("NH_ORACLE_NODEBUG") != NULL;
}

/* ---- the dungeon ------------------------------------------------------- */
static int orc_dgn_on, orc_dgn_saved = -1;
static OSB orc_dgn_draws;

/* around init_dungeons (allmain.c): no debug mode (init_level and
   init_dungeon_dungeons draw less in it), and the draws are kept */
void
oracle_dgn_begin(void)
{
    if (!oracle_lvl())
        return;
    orc_dgn_on = 1;
    orc_dgn_saved = flags.debug;
    flags.debug = FALSE;
}

void
oracle_dgn_end(void)
{
    orc_dgn_on = 0;
    if (orc_dgn_saved >= 0)
        flags.debug = orc_dgn_saved;
    orc_dgn_saved = -1;
}

void
oracle_dgn_note(const char *call, int r)
{
    if (orc_dgn_on)
        osb_f(&orc_dgn_draws, " %s=%d", call, r);
}

static int
orc_dflags(d_flags f)
{
    return f.town | f.hellish << 1 | f.maze_like << 2 | f.rogue_like << 3
           | f.align << 4 | f.unconnected << 7;
}

static void
orc_dgn_branches(OSB *b)
{
    branch *br;

    /* id,type,end1 dnum,end1 dlevel,end2 dnum,end2 dlevel,end1_up */
    osb_clear(b);
    osb_put(b, "level dgn branches list=[");
    for (br = svb.branches; br; br = br->next)
        osb_f(b, "[%d,%d,%d,%d,%d,%d,%d]%s", br->id, br->type,
              (int) br->end1.dnum, (int) br->end1.dlevel,
              (int) br->end2.dnum, (int) br->end2.dlevel, (int) br->end1_up,
              br->next ? "," : "");
    osb_put(b, "]");
    orc_emit(b->p);
}

static void
orc_dgn_block(void)
{
    OSB *b = &orc_line;
    s_level *s;
    int i;

    if (orc_dgn_draws.p) {
        osb_clear(b);
        osb_f(b, "level dgn draws%s", orc_dgn_draws.p);
        orc_emit(b->p);
    }
    osb_clear(b);
    osb_f(b, "level dgn begin n=%d tune=%s", svn.n_dgns, svt.tune);
    orc_emit(b->p);
    for (i = 0; i < svn.n_dgns; i++) {
        dungeon *d = &svd.dungeons[i];

        osb_clear(b);
        osb_f(b, "level dgn dungeon %d name=", i);
        osb_str(b, d->dname);
        osb_put(b, " proto=");
        osb_str(b, d->proto);
        osb_put(b, " fill=");
        osb_str(b, d->fill_lvl);
        osb_put(b, " themes=");
        osb_str(b, d->themerms);
        osb_f(b, " flags=%d entry=%d num=%d ledger=%d depth=%d",
              orc_dflags(d->flags), (int) d->entry_lev, (int) d->num_dunlevs,
              d->ledger_start, d->depth_start);
        orc_emit(b->p);
    }
    orc_dgn_branches(b);
    /* name,dnum,dlevel,rndlevs,flags, in sp_levchn's order */
    osb_clear(b);
    osb_put(b, "level dgn levels list=[");
    for (s = svs.sp_levchn; s; s = s->next) {
        osb_put(b, "[");
        osb_str(b, s->proto);
        osb_f(b, ",%d,%d,%d,%d]%s", (int) s->dlevel.dnum,
              (int) s->dlevel.dlevel, (int) s->rndlevs, orc_dflags(s->flags),
              s->next ? "," : "");
    }
    osb_put(b, "]");
    orc_emit(b->p);
}

/* ---- what a level block gains ------------------------------------------ */
static void
orc_parent(OSB *b, struct mkroom *sub)
{
    int i, j;

    for (i = 0; i < svn.nroom + gn.nsubroom; i++) {
        struct mkroom *r = i < svn.nroom ? &svr.rooms[i]
                                         : &gs.subrooms[i - svn.nroom];

        for (j = 0; j < r->nsubrooms; j++)
            if (r->sbrooms[j] == sub) {
                osb_f(b, " parent=\"%c%d\"", i < svn.nroom ? 'r' : 's',
                      i < svn.nroom ? i : i - svn.nroom);
                return;
            }
    }
}

static void
orc_level_rooms(OSB *b)
{
    int i;

    for (i = 0; i < svn.nroom; i++) {
        struct mkroom *r = &svr.rooms[i];

        osb_clear(b);
        osb_f(b, "level roomx %d needfill=%d needjoining=%d roomnoidx=%d", i,
              (int) r->needfill, (int) r->needjoining, (int) r->roomnoidx);
        orc_emit(b->p);
    }
    for (i = 0; i < gn.nsubroom; i++) {
        struct mkroom *r = &gs.subrooms[i];

        osb_clear(b);
        osb_f(b, "level subroom %d rtype=%d orig_rtype=%d lx=%d hx=%d ly=%d "
                 "hy=%d rlit=%d irregular=%d doorct=%d fdoor=%d needfill=%d "
                 "needjoining=%d roomnoidx=%d nsubrooms=%d resident=%u",
              i, (int) r->rtype, (int) r->orig_rtype, (int) r->lx,
              (int) r->hx, (int) r->ly, (int) r->hy, (int) r->rlit,
              (int) r->irregular, (int) r->doorct, r->fdoor,
              (int) r->needfill, (int) r->needjoining, (int) r->roomnoidx,
              (int) r->nsubrooms, r->resident ? r->resident->m_id : 0);
        orc_parent(b, r);
        orc_emit(b->p);
    }
}

static void
orc_level_extras(void)
{
    OSB *b = &orc_line;
    struct levelflags *f = &svl.level.flags;
    exclusion_zone *z;
    int x, y;

    osb_clear(b);
    osb_f(b, "level flags2 hero_memory=%d wizard_bones=%d corrmaze=%d "
             "stasis_until=%ld themes=%d",
          f->hero_memory, f->wizard_bones, f->corrmaze, f->stasis_until,
          gl.luathemes[u.uz.dnum] != 0);
    orc_emit(b->p);
    /* zonetype,lx,ly,hx,hy */
    osb_clear(b);
    osb_put(b, "level exclusion list=[");
    for (z = sve.exclusion_zones; z; z = z->next)
        osb_f(b, "[%d,%d,%d,%d,%d]%s", (int) z->zonetype, (int) z->lx,
              (int) z->ly, (int) z->hx, (int) z->hy, z->next ? "," : "");
    osb_put(b, "]");
    orc_emit(b->p);
    orc_level_rooms(b);
    for (x = 1; x < COLNO; x++)
        for (y = 0; y < ROWNO; y++)
            if (IS_DRAWBRIDGE(levl[x][y].typ)) {
                osb_clear(b);
                osb_f(b, "level bridge %d %d typ=%d mask=%d", x, y,
                      (int) levl[x][y].typ, (int) levl[x][y].drawbridgemask);
                orc_emit(b->p);
            }
    if (svl.level.buriedobjlist) {
        osb_clear(b);
        osb_put(b, "level buried list=");
        orc_chain(b, svl.level.buriedobjlist, FALSE);
        orc_emit(b->p);
    }
}

/* the whole block of the level being made */
static void
orc_made_block(void)
{
    orc_init();
    if (!orc_state_on || !rnglog_enabled)
        return;
    orc_diff(1);
    orc_level_extras();
}

/* ---- des calls --------------------------------------------------------- */
/* Whether each call of a des function in this level made a core draw, by
   function and in the order of its calls: a replay knows from it that a des
   function it has only a stub of would have drawn */
#define ORC_DES_NAMES 64
#define ORC_DES_CALLS 8192
static struct orc_des_fn {
    char name[32];
    int n;
    char drew[ORC_DES_CALLS + 1];
} orc_des[ORC_DES_NAMES];

/* the closure around a des function: upvalues are its name and itself */
static int
orc_des_call(lua_State *L)
{
    const char *name = lua_tostring(L, lua_upvalueindex(1));
    lua_CFunction fn = lua_tocfunction(L, lua_upvalueindex(2));
    struct orc_des_fn *f;
    long before = oracle_draws;
    int i, at, n;

    for (i = 0; i < ORC_DES_NAMES - 1; i++)
        if (!orc_des[i].name[0] || !strcmp(orc_des[i].name, name))
            break;
    f = &orc_des[i];
    if (!f->name[0])
        Snprintf(f->name, sizeof f->name, "%s", name);
    at = f->n < ORC_DES_CALLS ? f->n++ : ORC_DES_CALLS - 1;
    f->drew[at] = '0';
    n = (*fn)(L); /* des functions use no upvalues of their own */
    if (oracle_draws != before)
        f->drew[at] = '1';
    return n;
}

/* nhl_init's l_register_des: wrap every function of the table `des` */
void
oracle_wrap_des(lua_State *L)
{
    if (!oracle_lvl())
        return;
    lua_getglobal(L, "des");
    lua_pushnil(L);
    while (lua_next(L, -2)) {
        lua_CFunction fn = lua_tocfunction(L, -1);
        const char *key = lua_tostring(L, -2);

        lua_pop(L, 1);
        if (!fn)
            continue;
        lua_pushfstring(L, "lspo_%s", key);
        lua_pushcfunction(L, fn);
        lua_pushcclosure(L, orc_des_call, 2);
        lua_setfield(L, -3, key); /* an existing key, so lua_next goes on */
    }
    lua_pop(L, 1);
}

/* `level des <function>=<01...> ...` */
static void
orc_des_line(void)
{
    OSB *b = &orc_line;
    int i;

    osb_clear(b);
    osb_put(b, "level des");
    for (i = 0; i < ORC_DES_NAMES && orc_des[i].name[0]; i++) {
        orc_des[i].drew[orc_des[i].n] = '\0';
        osb_f(b, " %s=", orc_des[i].name);
        osb_put(b, orc_des[i].drew);
    }
    orc_emit(b->p);
}

/* ---- the marks --------------------------------------------------------- */
static unsigned long orc_mk_seed;
/* `align` of the dungeon's themes before the level: `a,b,c`, or `-` when they
   were not loaded yet (dat/nhlib.lua shuffles it when a state is made) */
static char orc_mk_align[64];

static void
orc_read_align(void)
{
    lua_State *L = (lua_State *) gl.luathemes[u.uz.dnum];
    int i;

    Strcpy(orc_mk_align, "-");
    if (!L)
        return;
    lua_getglobal(L, "align");
    orc_mk_align[0] = '\0';
    for (i = 1; i <= 3; i++) {
        lua_rawgeti(L, -1, i);
        if (i > 1)
            Strcat(orc_mk_align, ",");
        Strcat(orc_mk_align, lua_tostring(L, -1));
        lua_pop(L, 1);
    }
    lua_pop(L, 1);
}

static unsigned long long
orc_fnv(unsigned long long h, const void *p, size_t n)
{
    const unsigned char *c = (const unsigned char *) p;

    while (n--)
        h = (h ^ *c++) * 0x100000001b3ULL;
    return h;
}

/* FNV-1a 64 of the core generator: n (8 bytes), m[], a, b, c, then the
   results not yet taken, r[0..n-1], all little-endian */
static unsigned long long
orc_core_hash(void)
{
    struct isaac64_ctx *c = &rnglist[CORE].rng_state;
    unsigned long long h = 0xcbf29ce484222325ULL, n = c->n;

    h = orc_fnv(h, &n, sizeof n);
    h = orc_fnv(h, c->m, sizeof c->m);
    h = orc_fnv(h, &c->a, sizeof c->a);
    h = orc_fnv(h, &c->b, sizeof c->b);
    h = orc_fnv(h, &c->c, sizeof c->c);
    return orc_fnv(h, c->r, (size_t) n * sizeof c->r[0]);
}

static void
orc_mark(const char *which, const char *file)
{
    OSB *b = &orc_line;

    orc_init();
    if (!oracle_lvl() || !rnglog_enabled)
        return;
    osb_clear(b);
    osb_f(b, "level mark %s file=%s draws=%ld core=0x%016llx seed=%lu "
             "themes=%d align=%s",
          which, file, oracle_draws, orc_core_hash(), orc_mk_seed,
          gl.luathemes[u.uz.dnum] != 0, orc_mk_align);
    orc_emit(b->p);
}

void
oracle_mklev_seeded(void)
{
    oracle_draws = 0;
    orc_mk_seed = oracle_last_seed;
    memset(orc_des, 0, sizeof orc_des);
    if (oracle_lvl())
        orc_read_align();
}

void
oracle_load_enter(const char *file)
{
    orc_mark("enter", file);
}

void
oracle_load_leave(const char *file)
{
    orc_mark("leave", file);
    if (oracle_lvl())
        orc_made_block();
}

/* after level_finalize_topology, before mklev's second reseed */
void
oracle_mklev_done(void)
{
    if (!oracle_lvl())
        return;
    orc_des_line();
    orc_mark("end", "-");
    orc_made_block();
    if (orc_saved_debug >= 0)
        flags.debug = orc_saved_debug;
    orc_saved_debug = -1;
}

/* ---- `mklv` ------------------------------------------------------------ */
/* `mklv NAME [N]`: NAME is a special level's proto (the level N below it,
   0 by default) or a dungeon's name with `_` for a space (its level N; N < 0
   counts from the bottom, -1 the last) */
static int
orc_find_place(const char *name, int n, d_level *to)
{
    s_level *s;
    int i, k;
    char dname[sizeof svd.dungeons[0].dname];

    for (s = svs.sp_levchn; s; s = s->next)
        if (!strcmp(s->proto, name)) {
            to->dnum = s->dlevel.dnum;
            to->dlevel = s->dlevel.dlevel + n;
            return to->dlevel >= 1
                   && to->dlevel <= svd.dungeons[to->dnum].num_dunlevs;
        }
    for (i = 0; i < svn.n_dgns; i++) {
        Strcpy(dname, svd.dungeons[i].dname);
        for (k = 0; dname[k]; k++)
            if (dname[k] == ' ')
                dname[k] = '_';
        if (!strcmp(dname, name)) {
            to->dnum = i;
            to->dlevel = n < 0 ? svd.dungeons[i].num_dunlevs + 1 + n : n;
            return to->dlevel >= 1
                   && to->dlevel <= svd.dungeons[i].num_dunlevs;
        }
    }
    return 0;
}

/* make a level at its own place, as #wizmakemap does (wizcmds.c wiz_makemap):
   discard the level the hero is on, move u.uz, mklev. The hero stands off the
   map, so that no square is kept free for her */
int
oracle_mklv(const char *args)
{
    char name[64];
    int n = 0;
    d_level to;

    if (sscanf(args, "%63s %d", name, &n) < 1
        || !orc_find_place(name, n, &to))
        return 0;
    makemap_prepost(TRUE, FALSE);
    assign_level(&u.uz0, &u.uz);
    assign_level(&u.uz, &to);
    assign_level(&u.utolev, &to);
    if (dunlev(&u.uz) > dunlev_reached(&u.uz))
        dunlev_reached(&u.uz) = dunlev(&u.uz);
    u.ux = u.uy = 0;
    orc_reset_level();
    mklev();
    return 1;
}

/* `mapseen`: a staging file's des.reset_level runs makemap_prepost, which
   drops the level's #overview record (cmd.c rm_mapseen), and no mklev makes a
   new one. This is mklev's init_mapseen (mklev.c:1582) for the staged level. */
void
oracle_mapseen(void)
{
    init_mapseen(&u.uz);
}
