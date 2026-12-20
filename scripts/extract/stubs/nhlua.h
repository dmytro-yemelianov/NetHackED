/* stub for static parsing only */
typedef struct lua_State lua_State;
typedef long long lua_Integer;
typedef double lua_Number;
typedef int (*lua_CFunction)(lua_State *);
typedef struct luaL_Reg { const char *name; lua_CFunction func; } luaL_Reg;
#include <stddef.h>
enum { LUA_TNONE = -1, LUA_TNIL, LUA_TBOOLEAN, LUA_TLIGHTUSERDATA, LUA_TNUMBER,
       LUA_TSTRING, LUA_TTABLE, LUA_TFUNCTION, LUA_TUSERDATA, LUA_TTHREAD };
enum { LUA_OK = 0, LUA_MULTRET = -1, LUA_REGISTRYINDEX = -1001000 };
enum { LUA_GCSTOP, LUA_GCRESTART, LUA_GCCOLLECT, LUA_GCCOUNT, LUA_GCCOUNTB };
typedef struct lua_Debug { int event; const char *name; const char *what;
       const char *source; int currentline; char short_src[60]; } lua_Debug;
