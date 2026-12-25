/* Oracle kit: drive libnethack from a script and log what the game shows
   next to its RNG draws. Built and run only by scripts/oracle (macOS).

   usage: driver <script> [nethack args]
   The trace goes to $NH_RNGLOG (stderr if unset). $NH_DRIVER_TIMEOUT sets
   the watchdog in seconds (default 30). A set $NH_RNGLOG_ON starts logging
   before the first draw, from process start (record.py: `@log start`);
   the log then begins with "=== log on".

   Script lines (one per input; ';' starts a comment):
     key X        a key: one character, ^X for control, \n, \e
     ext NAME     an extended command, picked from extcmdlist[] by name
     line TEXT    the answer to a getlin() prompt
     yn X         the answer to a yn_function() prompt (also getobj, getdir)
     yn $         the last letter the prompt offers: "[de or ?*]" gives e
                  (the item a scenario added last; the starting kit varies)
     log on|off   start or stop logging RNG draws
   mkmon M X Y F  call makemon(&mons[M] or NULL for "-", X, Y, flags F in hex)
                  without any game command: `cmd mkmon ...`, then the draws
   makedog        call makedog(): the starting pet (option pettype) next to the hero
   monset NAME FIELD N  change every monster NAME (_ for space): hp, hpmax, tame (1), peaceful, traps
   stash          keep the block of this level, written at `log on`
   set KEY V      tune, uheard, record, luck, confused, deaf (oraclestate.h)
   alone: only the angels stay on the level
   jump inv|X Y   teleds the hero there; beside portal: west of the portal
   crowd NAME     a NAME on every air square; identify: identify_pack
   maketrap X Y T call maketrap(x, y, trap type T)
   trapset X Y once N   set the `once` of the trap at X,Y
   hungry N       every pet's hungrytime = moves + N (N may be negative)
   table NAME ..  write a table to $NH_ORACLE_TABLE (sight, names, mondata)
     mark NAME    write "=== mark NAME" into the log
     yn-default X answer X to every later yn prompt the script does not
                  answer itself (endings: "Die?" and the DYWYPI questions)
     pick XY      the rows to select in the menu C asks next, by letter
     pick? XY     the same, but a letter with no row is skipped, and a
                  "pick?" no menu asks for is dropped (a scroll of identify
                  asks for as many rows as a roll allows, or none)
   A yn prompt whose next script line is not "yn X" takes yn-default, or
   the prompt's own default. A menu whose next script line is not "pick"
   selects nothing (select_menu returns 0). "pickrow TEXT" selects the first
   row whose text holds TEXT. Menu letters are tty's: a row
   C gives no letter gets the next of a-z, A-Z if it is selectable (a
   non-zero identifier), as tty_end_menu assigns them on a page that holds
   the whole menu. Log lines: rng, msg, ask, menu, win, cmd, ===. */
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <signal.h>
#include <unistd.h>
#include <execinfo.h>

int nhmain(int argc, char *argv[]);
typedef void (*shim_cb)(const char *name, void *ret_ptr, const char *fmt, ...);
void shim_graphics_set_callback(shim_cb cb);
extern int rnglog_enabled;
void rnglog_note(const char *);
void oracle_log_on(void);
void oracle_log_off(void);
void oracle_stash(void);
void oracle_chosen(void);
void oracle_choose(void);
int oracle_trapset(const char *);
int oracle_maketrap(const char *);
void oracle_vision_refresh(void);
void oracle_table(const char *);
void oracle_mkmon(int, int, int, unsigned long);
void oracle_makedog(void);
void oracle_hungry(int);
int oracle_mklv(const char *);
void oracle_mapseen(void);
#ifdef ORACLE_COVERAGE
/* coverage.sh: count only the lines the recorded part runs, as the trace shows
   them: reset the counters at `log on`; at `log off` write them (to the usual
   file) and send what runs afterwards (the probe, the end of the game) to a
   file nobody merges */
extern void __llvm_profile_reset_counters(void);
extern int __llvm_profile_write_file(void);
extern const char *__llvm_profile_get_filename(void);
extern void __llvm_profile_set_filename(const char *);
static void cov_off(void) {
    char dead[1200];
    __llvm_profile_write_file();
    __llvm_profile_reset_counters();
    snprintf(dead, sizeof dead, "%s.dead", __llvm_profile_get_filename());
    __llvm_profile_set_filename(dead);
}
#endif
int oracle_monset(const char *);
int oracle_stage(const char *);

struct ext_func_tab {
    unsigned char key;
    const char *ef_txt, *ef_desc;
    int (*ef_funct)(void);
    unsigned flags;
    const char *f_text;
};
extern struct ext_func_tab extcmdlist[];

#define NHW_MESSAGE 1
#define PICK_NONE 0
#define PICK_ONE 1
#define MAXITEMS 4096
#define MAXROWS 512

/* C's anything (8 bytes) and menu_item, as include/wintype.h has them */
typedef union { void *a_void; long long a_int64; } any_t;
struct menu_item { any_t item; long count; unsigned itemflags; };

static char *items[MAXITEMS];
static int nitems, pos, wintype[64], nwin;
static char yn_default;
static int script_done;
/* the selectable rows of each window's menu: letter and identifier */
static struct { char letter; any_t id; const char *text; } rows[64][MAXROWS];
static int nrows[64], nauto[64];

static void note(const char *tag, const char *s) {
    char buf[1024];
    snprintf(buf, sizeof buf, "%s %s", tag, s ? s : "");
    rnglog_note(buf);
}

static void load_script(const char *path) {
    char line[512];
    FILE *f = fopen(path, "r");
    if (!f) { perror(path); exit(2); }
    while (fgets(line, sizeof line, f)) {
        line[strcspn(line, "\n")] = 0;
        if (!line[0] || line[0] == ';') continue;
        if (nitems == MAXITEMS) { fprintf(stderr, "script too long\n"); exit(2); }
        items[nitems++] = strdup(line);
    }
    fclose(f);
}

/* run directives; return the next input item, or exit when none is left */
static const char *next_item(void) {
    while (pos < nitems) {
        const char *it = items[pos];
        if (!strcmp(it, "log on")) {
            oracle_vision_refresh(); /* O6: a new view before the first line */
            rnglog_enabled = 1;
#ifdef ORACLE_COVERAGE
            __llvm_profile_reset_counters();
#endif
        }
        else if (!strcmp(it, "log off")) {
            oracle_log_off();
            rnglog_enabled = 0;
#ifdef ORACLE_COVERAGE
            cov_off();
#endif
        }
        else if (!strncmp(it, "yn-default ", 11)) yn_default = it[11];
        else if (!strncmp(it, "table ", 6)) oracle_table(it + 6);
        else if (!strncmp(it, "monset ", 7)) {
            note("cmd", it);
            /* a monset of a species no monster has would do nothing: say so */
            if (!oracle_monset(it + 7)) { note("!! monset changed no monster", it + 7); exit(3); }
        }
        else if (!strcmp(it, "stash")) {
            note("===", it);
            oracle_stash();
            pos++;
            continue;
        }
        else if (!strncmp(it, "maketrap ", 9)) {
            note("cmd", it);
            if (!oracle_maketrap(it + 9)) { note("!! maketrap made no trap", it + 9); exit(3); }
        }
        else if (!strncmp(it, "trapset ", 8)) {
            note("cmd", it);
            if (!oracle_trapset(it + 8)) { note("!! trapset found no trap", it + 8); exit(3); }
        }
        else if (!strncmp(it, "hungry ", 7)) {
            note("cmd", it);
            oracle_hungry(atoi(it + 7));
        }
        else if (!strcmp(it, "mapseen")) {
            oracle_mapseen();
            note("cmd", it);
        }
        else if (!strncmp(it, "mklv ", 5)) {
            note("cmd", it); /* O1 (M6b): a level of the dungeon, by mklev */
            if (!oracle_mklv(it + 5)) { note("!! mklv found no such place", it + 5); exit(3); }
        }
        else if (!strncmp(it, "set ", 4) || !strncmp(it, "jump ", 5)
                 || !strcmp(it, "alone")
                 || !strncmp(it, "beside ", 7) || !strncmp(it, "crowd ", 6)
                 || !strcmp(it, "identify")) {
            note("cmd", it); /* O1 (M6c): staging no command does */
            if (!oracle_stage(it)) { note("!! could not stage", it); exit(3); }
        }
        else if (!strcmp(it, "makedog")) {
            note("cmd", it);
            oracle_makedog(); /* the starting pet, next to the hero */
        }
        else if (!strncmp(it, "mkmon ", 6)) {
            int m, x, y;
            unsigned long fl;
            char sp[16];

            if (sscanf(it + 6, "%15s %d %d %lx", sp, &x, &y, &fl) == 4) {
                m = sp[0] == '-' ? -1 : atoi(sp);
                note("cmd", it); /* the item, so the trace shows what asked */
                oracle_mkmon(m, x, y, fl);
            }
        }
        else if (strncmp(it, "mark ", 5)) {
            if (strncmp(it, "pick? ", 6)) return it;
        }
        if (!strcmp(it, "mark probe"))
            oracle_chosen(); /* before the mark: not in the probe's lines */
        note("===", it);
        if (!strcmp(it, "log on"))
            oracle_log_on(); /* the first state lines, if the scenario asks */
        pos++;
    }
    note("===", "script done");
    script_done = 1;
    exit(0);
}

/* consume the next item, which must start with prefix; return its argument */
static const char *take(const char *prefix) {
    const char *it = next_item();
    size_t n = strlen(prefix);
    if (strncmp(it, prefix, n)) { note("!! expected", prefix); note("!! got", it); exit(3); }
    pos++;
    note("cmd", it);
    return it + n;
}

static int key_of(const char *k) {
    if (!strcmp(k, "\\n")) return '\n';
    if (!strcmp(k, "\\e")) return 27;
    if (k[0] == '^' && k[1]) return k[1] & 0x1f;
    return (unsigned char) k[0];
}

static int ext_index(const char *name) {
    for (int i = 0; extcmdlist[i].ef_txt; i++)
        if (!strcmp(extcmdlist[i].ef_txt, name)) return i;
    note("!! unknown extended command", name);
    exit(3);
}

/* the last inventory letter in a getobj prompt such as "[a-cf or ?*]"; the gold
   of "[$ or ?*]" where no letter is offered */
static char last_offered(const char *q) {
    const char *b = q ? strrchr(q, '[') : NULL;
    char c = 0;
    for (; b && *b && *b != ']' && *b != ' '; b++)
        if ((*b >= 'a' && *b <= 'z') || (*b >= 'A' && *b <= 'Z')
            || (!c && *b == '$'))
            c = *b;
    if (!c) { note("!! no letter offered in", q); exit(3); }
    return c;
}

static char yn_answer(const char *q, int def) {
    const char *it;
    char buf[8];
    note("ask", q);
    if (q && strstr(q, "Destroy old game")) { note("cmd", "yn y"); return 'y'; }
    it = next_item();
    if (!strcmp(it, "yn $")) {
        pos++;
        snprintf(buf, sizeof buf, "yn %c", last_offered(q));
        note("cmd", buf);
        return buf[3];
    }
    if (!strncmp(it, "yn ", 3)) return take("yn ")[0];
    snprintf(buf, sizeof buf, "yn %c", yn_default ? yn_default : (def ? def : '?'));
    note("cmd", buf);
    return yn_default ? yn_default : (char) def;
}

/* remember a selectable row; letters as tty_end_menu gives them */
static void add_row(int w, const any_t *id, int ch, const char *text) {
    int k;
    if (w < 1 || w > 63 || !id || !id->a_void || nrows[w] == MAXROWS) return;
    if (!ch && (k = nauto[w]++) < 52) ch = k < 26 ? 'a' + k : 'A' + k - 26;
    rows[w][nrows[w]].letter = (char) ch;
    rows[w][nrows[w]].text = strdup(text ? text : "");
    rows[w][nrows[w]++].id = *id;
}

static void menu_fail(const char *why, const char *pick) {
    note(why, pick);
    exit(3);
}

/* answer select_menu: 0 unless the next script line is "pick LETTERS" */
static int pick_rows(int w, int how, struct menu_item **out) {
    const char *letters;
    struct menu_item *sel;
    int k, n, r;
    char got[64] = "";
    int optional = pos < nitems && !strncmp(items[pos], "pick? ", 6);
    static char by_name[2];
    if (pos < nitems && !strncmp(items[pos], "pickrow ", 8)) {
        const char *want = items[pos++] + 8;
        char buf[96];

        for (r = 0; r < nrows[w] && !strstr(rows[w][r].text, want); r++) ;
        if (r == nrows[w]) menu_fail("!! no menu row with", want);
        by_name[0] = rows[w][r].letter;
        snprintf(buf, sizeof buf, "cmd pickrow %s", want);
        rnglog_note(buf);
        letters = by_name;
        goto chosen;
    }
    if (pos >= nitems || (strncmp(items[pos], "pick ", 5) && !optional))
        return 0;
    if (optional) {
        char buf[80];
        letters = items[pos++] + 6;
        for (k = 0; letters[k]; k++) {
            for (r = 0; r < nrows[w] && rows[w][r].letter != letters[k]; r++) ;
            if (r < nrows[w] && strlen(got) < sizeof got - 1)
                strncat(got, &letters[k], 1);
        }
        if (got[0]) {
            snprintf(buf, sizeof buf, "cmd pick %s", got);
            rnglog_note(buf);
        }
        letters = got;
    } else
        letters = take("pick ");
chosen:
    n = (int) strlen(letters);
    if (!n) return 0;
    if (how == PICK_NONE || (how == PICK_ONE && n != 1) || w < 1 || w > 63)
        menu_fail("!! this menu cannot take pick", letters);
    sel = calloc((size_t) n, sizeof *sel);
    for (k = 0; k < n; k++) {
        for (r = 0; r < nrows[w] && rows[w][r].letter != letters[k]; r++) ;
        if (r == nrows[w]) menu_fail("!! no menu row for pick", letters);
        sel[k].item = rows[w][r].id;
        sel[k].count = -1;
    }
    *out = sel;
    return n;
}

static void cb(const char *name, void *ret, const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    (void) fmt;
    if (!strcmp(name, "shim_player_selection")) {
        if (getenv("NH_ORACLE_CHOOSE")) oracle_choose();
    } else if (!strcmp(name, "shim_create_nhwindow")) {
        int t = va_arg(ap, int);
        if (nwin < 63) wintype[++nwin] = t;
        *(int *) ret = nwin;
    } else if (!strcmp(name, "shim_putstr")) {
        int w = va_arg(ap, int); (void) va_arg(ap, int);
        const char *s = va_arg(ap, const char *);
        note(w > 0 && w < 64 && wintype[w] == NHW_MESSAGE ? "msg" : "win", s);
    } else if (!strcmp(name, "shim_start_menu")) {
        int w = va_arg(ap, int);
        if (w > 0 && w < 64) nrows[w] = nauto[w] = 0;
    } else if (!strcmp(name, "shim_add_menu")) {
        int w = va_arg(ap, int);
        const any_t *id;
        int ch;
        (void) va_arg(ap, void *);
        id = va_arg(ap, const any_t *);
        ch = va_arg(ap, int);
        for (int i = 0; i < 3; i++) (void) va_arg(ap, int);
        {
            const char *text = va_arg(ap, const char *);

            add_row(w, id, ch, text);
            note("menu", text);
        }
    } else if (!strcmp(name, "shim_end_menu")) {
        (void) va_arg(ap, int);
        const char *q = va_arg(ap, const char *);
        if (q && *q) note("ask", q);
    } else if (!strcmp(name, "shim_select_menu")) {
        int w = va_arg(ap, int), how = va_arg(ap, int);
        *(int *) ret = pick_rows(w, how, va_arg(ap, struct menu_item **));
    } else if (!strcmp(name, "shim_raw_print") || !strcmp(name, "shim_raw_print_bold")) {
        note("msg", va_arg(ap, const char *));
    } else if (!strcmp(name, "shim_nhgetch") || !strcmp(name, "shim_nh_poskey")) {
        *(int *) ret = key_of(take("key "));
    } else if (!strcmp(name, "shim_get_ext_cmd")) {
        *(int *) ret = ext_index(take("ext "));
    } else if (!strcmp(name, "shim_getlin")) {
        const char *q = va_arg(ap, const char *);
        char *buf = va_arg(ap, char *);
        note("ask", q);
        strcpy(buf, take("line "));
        if (!strcmp(buf, "\\s")) /* a blank answer: record.py strips lines */
            strcpy(buf, " ");
    } else if (!strcmp(name, "shim_yn_function")) {
        const char *q = va_arg(ap, const char *);
        (void) va_arg(ap, const char *);
        *(char *) ret = yn_answer(q, va_arg(ap, int));
    }
    va_end(ap);
}

static void on_alarm(int sig) {
    void *bt[64];
    int n = backtrace(bt, 64);
    (void) sig;
    rnglog_note("!! timeout; backtrace on stderr");
    backtrace_symbols_fd(bt, n, 2);
    _exit(4);
}

/* the game ends the process itself after done(); say so in the log */
static void on_exit_note(void) {
    if (!script_done) rnglog_note("=== game exit");
}

int main(int argc, char *argv[]) {
    const char *t = getenv("NH_DRIVER_TIMEOUT");
    signal(SIGALRM, on_alarm);
    alarm(t ? (unsigned) atoi(t) : 30);
    if (argc < 2) { fprintf(stderr, "usage: driver script [nethack args]\n"); return 2; }
    load_script(argv[1]);
    if (getenv("NH_RNGLOG_ON")) {
        rnglog_enabled = 1;
        rnglog_note("=== log on");
    }
    atexit(on_exit_note);
    shim_graphics_set_callback(cb);
    argv[1] = argv[0];
    return nhmain(argc - 1, argv + 1);
}

/* libnhmain.c lags unixmain.c in 5.0: stubs for what it no longer defines */
int whoami(void) { return 0; }
void get_nhuuid(void) { }
void free_nhuuid(void) { }
