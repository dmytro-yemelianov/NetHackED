# Agent, LLM & Model Context Protocol (MCP) Integration Guide

NetHackED provides first-class support for autonomous agents, Reinforcement Learning (RL) environments, and Large Language Models (LLMs) through multiple programmatic interfaces without requiring a graphical or terminal display.

---

## 1. Architectural Overview

NetHackED decouples the game engine into pure state transitions and presentation adapters:

```
                          ┌───────────────────────────┐
                          │    SimulationWorld        │
                          │ (Deterministic, Seeded)   │
                          └─────────────┬─────────────┘
                                        │
                         ActionAst In   │   GameEvent Out
                                        │
           ┌────────────────────────────┼───────────────────────────┐
           │                            │                           │
           ▼                            ▼                           ▼
  [crates/nethacked-agent]       [crates/nethacked-agent]     [crates/nethacked-tui]
     (MCP Server)                (JSON line stream)        (Terminal UI)
   stdio JSON-RPC 2.0             stdin/stdout lines        crossterm/curses
   LLMs, Subagents, IDEs        RL agents, bash pipes       Human players
```

---

## 2. Model Context Protocol (MCP) Server (`nethacked-mcp`)

The `nethacked-mcp` binary implements the open [Model Context Protocol (MCP)](https://modelcontextprotocol.io/): JSON-RPC 2.0 over standard input/output (the default) or, with `--http`, over MCP's Streamable HTTP transport.

### Launching the MCP Server
```bash
cargo run --bin nethacked-mcp
```
`--seed <n>` or `NETHACKED_SEED` sets the first game's seed (default 42).

### Over HTTP
```bash
cargo run --bin nethacked-mcp -- --http
```
The server answers at `http://127.0.0.1:4001/mcp`. Add it to Claude Code while it runs:
```bash
claude mcp add --transport http nethacked http://127.0.0.1:4001/mcp
# if the server was started with NETHACKED_TOKEN set (Claude Code stores the header in its configuration):
claude mcp add --transport http nethacked http://127.0.0.1:4001/mcp --header "Authorization: Bearer $NETHACKED_TOKEN"
```
* One process holds one game: every client plays it, and `initialize` does not reset it. No session id is given out.
* A POST takes one JSON-RPC message of at most 64 KiB. A request is answered with JSON (no SSE), a notification or a response with 202; GET and DELETE are 405.
* Protocol versions `2025-11-25`, `2025-06-18` and `2025-03-26` (stdio also `2024-11-05`).
* `--bind <addr>` or `NETHACKED_BIND` changes the address (the flag wins). With `NETHACKED_TOKEN` set, every request needs `Authorization: Bearer <token>`; without it, the server refuses to start on an address that is not loopback.
* A request whose `Origin` header names neither a loopback host nor the host of the bind address is refused (403), against DNS rebinding. The server speaks plain HTTP: beyond localhost, put it behind a TLS proxy or a tunnel. None of the servers limits the time of a request or the number of connections: beyond loopback put a reverse proxy with time limits in front.

### Supported MCP Tools

| Tool Name | Arguments | Description |
| :--- | :--- | :--- |
| `nethacked_get_observation` | `{}` | Returns structured JSON observation: player stats, visible monsters, turn, and ASCII viewport with FOV fog-of-war. When the engine waits for an answer, the observation also has a `question` (see *Questions* below). |
| `nethacked_step` | `{"action": "move_east"}` | Steps the simulation with an action and returns the new observation. The actions are listed under *Step actions*. Optional arguments: `index` (the item, the spell or the discovery), `direction`, `text`, `x` and `y` (a map square), `expected_item` (an item token). |
| `nethacked_inspect_tile` | `{"x": 10, "y": 14}` | Inspects tile sum-type and any occupant actor at coordinate $(x, y)$. |
| `nethacked_render_map` | `{}` | Returns the complete 80×21 ASCII dungeon level with FOV visibility shading. |
| `nethacked_reset_game` | `{"seed": 42}` | Resets the dungeon level with a deterministic PRNG seed. |
| `nethacked_get_roles` | `{}` | Returns the thirteen roles (Valkyrie, Wizard, Barbarian, etc.), races, starting stats, and inventories. |
| `nethacked_reset_with_character` | `{"seed": 42, "role": "valkyrie", "race": "human"}` | Resets the game session with customizable role, race, gender, and alignment. Each may be `random`; a combination that does not fit is refused. |
| `nethacked_get_inventory` | `{}` | The pack by class, each object named as the hero sees it (C `display_inventory`). A row has `heading` (true for a class heading), `index`, `letter`, `text`, `class`, `glyph`, `color`, `buc` and `enchantment` (all `null` on a heading). |
| `nethacked_get_discoveries` | `{}` or `{"class": "!"}` | The discoveries list (C `\`), or with `class` the list of one item class (C `` ` ``): a class symbol, or `u` for the unique items. A row has `kind` (`title`, `blank`, `heading` or `row`), `text` and, on a `row`, `number`: the number `rename_discovery` takes. The number tells the class and the order of discovery, not the type. |

### Step actions

`nethacked_step` takes one of these names in `action` (the schema lists them all in its `enum`):

* **Moves and simple commands** (`STEP_ACTIONS` in `crates/nethacked-agent/src/mcp.rs`): `move_<dir>` (8 directions: `north`, `northeast`, `east`, `southeast`, `south`, `southwest`, `west`, `northwest`), `wait`, `pickup`, `pay`, `pray`, `sacrifice`, `eat`, `cast`, `ascend`, `descend`, and `kick_<north|east|south|west>`. `index` is the item or the spell slot for `sacrifice`, `eat` and `cast` (default 0); `direction` is for `cast` (default east).
* **Artifacts, food and the map:** `invoke` (`index` is the item), `eat_here` and `tin_here` (what lies underfoot), `terrain` and `genocided`. A look about the map (after `terrain` or a detection) is a question; `answer` takes a map square `x,y`, and the hero's own square ends it.
* **Equipment and throwing** (`M3_STEP_ACTIONS`): `wield`, `wear`, `remove`, `takeoff`, `puton`, `takeoffall`, `wieldhands`, `wieldcount`, `quiver`, `quiverempty`, `quivercount`, `swap`, `twoweapon`, `throw`, `fire`, `enhance`. The item is `index`. `text` carries the rest: the hand of `puton` (`left` or `right`), the item indices of `takeoffall`, the count of `wieldcount` and `quivercount`, the shot limit of `throw`, and the skill of `enhance` (C's name, for example `long sword`). `throw` and `fire` take a `direction`. `quiver` and `quivercount` take `index` or the `expected_item` token.
* **Dropping, picking, naming** (`M4_STEP_ACTIONS`): `drop_count` (`index`; `text` is the count), `pickup_some` (`text` is `index:count ...`), `call_type` and `name_item` (`index`; `text` is the name, empty takes it away), `call_floor` (`text` is the name; `x` and `y` together name the map square, else it is the hero's own), `rename_discovery` (`text` is `number name`, the number from `nethacked_get_discoveries`), `adjust` (`text` is `from to [count]`, the inventory letters).
* **Talking and running** (`M5C_STEP_ACTIONS`): `chat`, `run` and `rush` take a `direction`; `travel` takes `x` and `y`; `retravel`, `inventorybill` (the used-up goods you owe for) and `run<dir>` (`runnorth`, `runsouthwest`, ...) take nothing.
* **Terrain** (`M6A_STEP_ACTIONS`): `sit`, `force` and `teleport` take nothing; `quaff` takes an optional `index`, and without it drinks from the fountain or sink underfoot; `dip` takes `index`, or `text` as `object:here` (the `:here` may be left out) to dip that item into the feature underfoot, or `object:potion` to dip it into a carried potion; `-` as the object is the hero's hands. `overview` tells what the hero remembers of each level, and `annotate` asks for the level's name; neither takes anything or spends time.
* **Magic** (`M7_STEP_ACTIONS`): `cast_at` takes the spell's `index` and a `target`; `turn`, `jump`, `spells` and `offer` take nothing; `engrave_with` takes the object's `index` and the `text`; `break_wand` takes `index`. `turn` turns the undead, `jump` asks for a square, `spells` opens the list of known spells, `offer` sacrifices what lies on the altar. Some of these, and dipping, praying or engraving, leave a question (see *Questions*).
* **Forms and riding** (also in `M7_STEP_ACTIONS`): `monster` runs the power of the hero's form and takes nothing; `ride` takes a `direction`, or nothing to get off. A leash, a whistle, a stethoscope and the other tools are applied with `apply`. What C asks after them, a direction, a square or one key, is a question; `answer` takes it.
* **The host's clock.** A session takes the host's local time at its start, for C's night, moon and Friday the 13th. The environment variable `NETHACKED_TIME` (local seconds since 1970) fixes it, so a run can be repeated.
* **Answers** (`QUESTION_STEP_ACTIONS`): `answer` and `answer_quit`, see below.

With `NETHACKED_DEV=1` the server also accepts `stage`, which sets up a game state from a JSON object in `stage` (see `docs/workflow.md`). It is not in the schema. Its `goto` field takes the hero to a level by C's name: a special level's (`oracle`, `castle`, `minetn`, `astral`; also what the level teleport takes, such as `delphi` or `gehennom`) or a dungeon's, for its first level (`Gnomish Mines`, `The Quest`). She need not have been there. It takes no `monsters`, `room` or `terrain` in the same stage, and the endgame needs the Amulet (carried, or staged in `items`).

### Levels

* **Depth.** The `depth` of an observation is the number C shows for the level: `dunlev`, the number within the branch, in the Quest; else `depth`, the distance below the surface, so Mines 1 reads as 3 or more and the planes of the endgame are negative. The arena scores a run by the deepest level reached.
* **Status line.** The level reads `Dlvl:n`, `Home n` (the Quest), the element or `Astral Plane`, or `Fort Ludios`, in the session's language.
* **Overview.** `overview` (`^O`) puts its lines into `last_events` (`LogMessage`).
* **Tools and doors** (`TOOL_STEP_ACTIONS`): `apply`, `read`, `rub` and `drop` take `index`; `zap_selected` takes `index` (the wand) and a `direction`; `engrave` takes `text` and writes it in the dust; `search` takes nothing; `open_door`, `close_door` and `untrap` take a `direction`.
* **A level's name.** `annotate` (M-A) leaves a `Text` question ("What do you want to call this dungeon level?"); answer with `answer`. An empty line changes nothing, spaces alone take the name away. Over GraphQL the question is `questionJson` and the overview's lines are in `events`.

### Handbook resources

The server also offers the handbook's data (spoilers) as MCP resources, read-only and apart from the tools that play: `resources/list` and `resources/read` with the URIs `nethacked://handbook/items.json`, `monsters.json`, `artifacts.json`, `words.json` (the English and Ukrainian words for the codes), `ways.json` (branches and special levels) and `counts.json` (how often monsters and items turned up, by depth).

### Questions

Some commands ask the hero something (C's `yn_function`, `getlin`, a menu). The engine then waits: the observation from `nethacked_step` carries a `question` with `text`, `kind` and `rows`, and nothing else is done until it is answered.

| `kind` | `answer` takes in `text` |
| :--- | :--- |
| `YesNo` | `y` or `n` |
| `YesNoQuit` | `y`, `n` or `q` |
| `Text` | the line to send (an empty line is allowed) |
| `Position` | a map square, `x,y` (a controlled teleport) |
| `Menu` | the numbers of the rows to pick, counting from 0, each `row` or `row:count`; empty for none |

`answer_quit` leaves the question (Escape). A step with any other action while a question waits asks it again as a log message and spends no time; an answer that does not fit the question is a tool error (`answer y or n, not 'maybe'`).

A question and its answer, run against `nethacked-mcp` (the observation is cut to the fields that matter; the hero stands on the up stairs of level 1):

```jsonc
// request
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"nethacked_step","arguments":{"action":"ascend"}}}
// the text of the result: nothing happened yet, the engine asks
{"turn": 1, "depth": 1, "last_events": [], "is_game_over": false,
 "question": {"text": "Beware, there will be no return!  Still climb?", "kind": "YesNo", "rows": []}}

// request: no
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"nethacked_step","arguments":{"action":"answer","text":"n"}}}
// the text of the result: no `question` any more, the hero is still on level 1, turn 1
{"turn": 1, "depth": 1, "last_events": [], "is_game_over": false}
```

Answering `y` instead leaves the dungeon and ends the game.

### Protocol Behavior

* Requests are JSON-RPC 2.0. Errors use the standard codes: `-32700` (parse error), `-32600` (invalid request), `-32601` (method not found), `-32602` (invalid params).
* Notifications (requests without an `id`) get no reply.
* The server supports the MCP `ping` method (returns an empty result).
* Unknown actions or bad arguments to a tool are reported as tool errors rather than crashing the server.

### Configuration for Claude Desktop / Cursor / Antigravity

Add the server to your MCP configuration file:

```json
{
  "mcpServers": {
    "nethacked": {
      "command": "cargo",
      "args": ["run", "--manifest-path", "/absolute/path/to/NetHackED/Cargo.toml", "--bin", "nethacked-mcp"]
    }
  }
}
```

---

## 3. Streaming JSON Line-Protocol (`nethacked-jsonrpc`)

For high-throughput RL environments, automated benchmarks (e.g. NetHack Learning Environment / NLE), or lightweight agent subprocesses:

### Launching the Stream
```bash
cargo run --bin nethacked-jsonrpc
```

### Protocol Format
This binary speaks a simple line-delimited JSON protocol (it is not JSON-RPC 2.0); invalid input yields a line of the form `{"error": "..."}`. Supported actions: `move_<dir>` (8 directions), `wait`, `pickup`, `pay`, `pray`, `sacrifice` (optional `index`), and `get_state`.

Upon launch, `nethacked-jsonrpc` immediately writes the initial `GameObservation` JSON object to `stdout`. It then processes JSON lines from `stdin`:

#### Input Action Examples:
```json
{"action": "move_east"}
{"action": "move_north"}
{"action": "wait"}
{"action": "get_state"}
```

#### Output Structured Observation:
```json
{
  "turn": 2,
  "player_coord": {"x": 70, "y": 14},
  "player_hp": 20,
  "player_max_hp": 20,
  "player_ac": 8,
  "visible_actors": [
    {
      "name": "Hero",
      "coord": {"x": 70, "y": 14},
      "hp": 20,
      "max_hp": 20,
      "is_player": true
    }
  ],
  "ascii_map": "...",
  "last_events": [
    {"TurnAdvanced": {"turn": 2}}
  ],
  "is_game_over": false
}
```

---

## 4. Programmatic Rust API ([crates/nethacked-agent](../crates/nethacked-agent))

You can also embed the agent session directly in Rust binaries:

```rust
use nethacked_agent::AgentSession;
use nethacked_sim::ActionAst;

let mut session = AgentSession::new(12345);
let obs = session.get_observation();
println!("Turn: {}, Player HP: {}", obs.turn, obs.player_hp);

// Execute an action
let next_obs = session.step(ActionAst::Wait);
println!("New Turn: {}", next_obs.turn);
```

---

## 5. Networked GraphQL API & GraphiQL Explorer (`nethacked-graphql`)

For web dashboards, remote agent swarms, and visual browser inspection, `nethacked-graphql` provides an HTTP server with interactive GraphiQL playground on port `4000` (override with the `PORT` environment variable).

### Launching the Server
```bash
cargo run --bin nethacked-graphql
```
* **Server URL**: `http://localhost:4000/graphql`
* **GraphiQL Explorer**: Open `http://localhost:4000/graphql` in any web browser.

### Network binding & authentication

By default the GraphQL server binds to `127.0.0.1` only. To listen elsewhere, pass `--bind <addr>` or set `NETHACKED_BIND` (the command-line flag wins):
```bash
cargo run --bin nethacked-graphql -- --bind 0.0.0.0:4000
NETHACKED_BIND=0.0.0.0:4000 cargo run --bin nethacked-graphql
```
If `NETHACKED_TOKEN` is set (non-empty), every GraphQL **mutation** requires the header `Authorization: Bearer <token>`; queries remain open. Set a token before binding to a non-loopback address.
```bash
NETHACKED_TOKEN=s3cret cargo run --bin nethacked-graphql
curl -H 'Authorization: Bearer s3cret' -H 'Content-Type: application/json' \
  -d '{"query":"mutation { resetGame(seed: 1) }"}' http://127.0.0.1:4000/graphql
```

### Example GraphQL Queries

#### Query Player State & Bestiary
```graphql
query GetGameInfo {
  playerState {
    x
    y
    hp
    maxHp
    ac
  }
  bestiary {
    name
    glyph
    baseHp
    ac
    speed
    level
  }
}
```

#### Mutation: Step Player Action
```graphql
mutation TakeTurn {
  stepAction(action: "move", direction: "east") {
    success
    hp
    turn
    events
    asciiMap
  }
}
```

---

## 6. Networked Bones Server (`nethacked-bones-server`)

A standalone HTTP daemon that stores and serves bones files and gravestone records (`/api/v1/bones`, `/api/v1/graves`, `/api/v1/stats`, `/api/v1/reset`).
```bash
cargo run --bin nethacked-bones-server
```
It binds to `127.0.0.1:7777` by default (`NETHACKED_BONES_HOST` / `NETHACKED_BONES_PORT` adjust the default). Override the full address with `--bind <addr>` or `NETHACKED_BIND`. If `NETHACKED_TOKEN` is set, `POST /api/v1/bones` and `POST /api/v1/reset` require `Authorization: Bearer <token>`; read-only `GET` endpoints stay open.

---

## 7. Runnable Agent Examples

NetHackED provides turnkey example clients demonstrating how AI agents connect and explore:

### Python MCP Client (`examples/mcp_agent_client.py`)
Spawns `nethacked-mcp` as a subprocess, initializes the protocol, discovers tools, generates a custom Wizard character, and executes movement/wait actions:
```bash
python3 examples/mcp_agent_client.py
```

### Rust Autonomous Agent (`crates/nethacked-agent/examples/autonomous_bot.rs`)
An autonomous bot loop inspecting tiles, detecting monsters in FOV, and executing actions:
```bash
cargo run --example autonomous_bot -p nethacked-agent
```


