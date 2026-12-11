/* Oracle kit: drive libnethack from a script and log what the game shows
   next to its RNG draws. Built and run only by scripts/oracle (macOS).

   usage: driver <script> [nethack args]
   The trace goes to $NH_RNGLOG (stderr if unset). $NH_DRIVER_TIMEOUT sets
   the watchdog in seconds (default 30).

   Script lines (one per input; ';' starts a comment):
     key X        a key: one character, ^X for control, \n, \e
     ext NAME     an extended command, picked from extcmdlist[] by name
     line TEXT    the answer to a getlin() prompt
     yn X         the answer to a yn_function() prompt (also getobj, getdir)
     yn $         the last letter the prompt offers: "[de or ?*]" gives e
                  (the item a scenario added last; the starting kit varies)
     log on|off   start or stop logging RNG draws
     mark NAME    write "=== mark NAME" into the log
     yn-default X answer X to every later yn prompt the script does not
                  answer itself (endings: "Die?" and the DYWYPI questions)
   A yn prompt whose next script line is not "yn X" takes yn-default, or
   the prompt's own default. Log lines: rng, msg, ask, menu, win, cmd, ===. */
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

struct ext_func_tab {
    unsigned char key;
    const char *ef_txt, *ef_desc;
    int (*ef_funct)(void);
    unsigned flags;
    const char *f_text;
};
extern struct ext_func_tab extcmdlist[];

#define NHW_MESSAGE 1
#define MAXITEMS 4096

static char *items[MAXITEMS];
static int nitems, pos, wintype[64], nwin;
static char yn_default;
static int script_done;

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
        if (!strcmp(it, "log on")) rnglog_enabled = 1;
        else if (!strcmp(it, "log off")) rnglog_enabled = 0;
        else if (!strncmp(it, "yn-default ", 11)) yn_default = it[11];
        else if (strncmp(it, "mark ", 5)) return it;
        note("===", it);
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

/* the last inventory letter in a getobj prompt such as "[a-cf or ?*]" */
static char last_offered(const char *q) {
    const char *b = q ? strrchr(q, '[') : NULL;
    char c = 0;
    for (; b && *b && *b != ']' && *b != ' '; b++)
        if ((*b >= 'a' && *b <= 'z') || (*b >= 'A' && *b <= 'Z')) c = *b;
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

static void cb(const char *name, void *ret, const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    (void) fmt;
    if (!strcmp(name, "shim_create_nhwindow")) {
        int t = va_arg(ap, int);
        if (nwin < 63) wintype[++nwin] = t;
        *(int *) ret = nwin;
    } else if (!strcmp(name, "shim_putstr")) {
        int w = va_arg(ap, int); (void) va_arg(ap, int);
        const char *s = va_arg(ap, const char *);
        note(w > 0 && w < 64 && wintype[w] == NHW_MESSAGE ? "msg" : "win", s);
    } else if (!strcmp(name, "shim_add_menu")) {
        (void) va_arg(ap, int); (void) va_arg(ap, void *); (void) va_arg(ap, void *);
        for (int i = 0; i < 4; i++) (void) va_arg(ap, int);
        note("menu", va_arg(ap, const char *));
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
    atexit(on_exit_note);
    shim_graphics_set_callback(cb);
    argv[1] = argv[0];
    return nhmain(argc - 1, argv + 1);
}

/* libnhmain.c lags unixmain.c in 5.0: stubs for what it no longer defines */
int whoami(void) { return 0; }
void get_nhuuid(void) { }
void free_nhuuid(void) { }
