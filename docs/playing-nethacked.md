# Playing NetHackED: Browser, Terminal and SSH

NetHackED can be played in four places. All of them run the same deterministic engine, so a given seed, ruleset and sequence of keys produces the same game everywhere.

| Where | What you get | How |
|---|---|---|
| [nethacked.yemelianov.dev](https://nethacked.yemelianov.dev/) | A clean 80×24 keyboard-only terminal in the browser | Open the link |
| [GitHub Pages](https://dmytro-yemelianov.github.io/NetHackED/) | The developer web client: tile canvas, AI arena, benchmark tables, rule pack manager | Open the link |
| Your terminal | The native TUI (`nethacked`) | `cargo install --path crates/nethacked-tui --locked` |
| Over SSH | The native TUI on a server | `ssh -t host nethacked`, or a dedicated `play` account |

---

## 1. In the browser: the clean terminal

![Role selection on the clean terminal](images/play-pick.png)

The page at **nethacked.yemelianov.dev** is only a terminal. It draws with [pixel-ssh](https://github.com/dmytro-yemelianov/pixel-ssh), the engine behind [yemelianov.dev](https://yemelianov.dev/), so the look is the same:
- an 8-bit indexed framebuffer;
- IBM VGA, EGA and BIOS bitmap fonts, including Cyrillic;
- retro palettes;
- WebGL2 CRT effects.

Without WebGL2 the page falls back to a plain text terminal.

![The game on the pixel renderer](images/play-pixel.png)

| Key | Display |
|---|---|
| `F2` | Display system: VGA 640×400, EGA 640×350, SGA 640×480 or SVGA 800×600 (the systems with at least 80 columns) |
| `F3` | Palette |
| `F4` | Visual effects: Default, Clean, CRT, Arcade, Bloom, Glitch |
| `F6` | First-person view, on and off (also the button at the top, or `?view=fp`). Up and down walk forward and back, left and right turn at no cost of time, the number pad walks eight ways by the facing; the letters stay NetHack's commands. Menus, text windows and the square picker open in the terminal. The game's own map is small in the corner, in the glyphs and palette of F2 and F3 |
| `F7` | The small window. On the map: the first-person picture in a corner, on and off; a click on it changes to the first-person view. In first person: the map near the hero, or whole |
| `F1` | All the keys in one window (also the `?` button at the top) |

The choice is remembered in the browser.

![CRT 'Arcade' effects](images/play-pixel-crt.png)

The rest of this page: It has no buttons and no panels. It looks like a NetHack screen:
- line 0 is the message line;
- lines 1–21 are the map;
- lines 22–23 are the two status lines.

The game itself is the Rust engine compiled to WebAssembly, so nothing runs on a server. Each browser tab is its own game.

![A Valkyrie on dungeon level 1](images/play-dungeon.png)

### Your character

Before a new game the page asks, as C does, for the role (all thirteen), race, gender and alignment. It offers only what fits together, and `*` or a random pick leaves a part to chance. The terminal asks the same.

### Keys

| Keys | Action |
|---|---|
| `h j k l y u b n`, arrow keys | Move (the diagonal letters are `y u b n`) |
| `.` | Wait a turn |
| `s` | Search |
| `,` | Pick up |
| `M-i` `M-g` `#terrain` | `#invoke` an artifact or another thing; the genocided and extinct kinds; a look at the map without monsters or objects |
| `<` `>` | Go up or down stairs |
| `i` | Inventory |
| `H J K L Y U B N` | Run that way |
| `G` `g`, then a direction | Run or rush that way |
| `_` | Travel to a square you choose |
| `e` `q` `r` `w` `d` `a` `P` `R` `M-r` `M-o` | Eat, quaff, read, wield, drop, apply, put on, remove (a ring or an amulet), rub, sacrifice. You are prompted for an item letter: `What do you want to eat? [a-c or ?*]` |
| `Z` `z` `f` `F` `Ctrl+D` | Cast, zap, fire, fight, kick. You are prompted for a direction |
| `M-c` | Chat: to a shopkeeper, a priest or anyone else. You are prompted for a direction |
| `x` | Swap the wielded and the second weapon |
| `E` | Engrave. Choose what to write with, then type the text and press Enter. A magic marker writes scrolls and spellbooks: apply it (`a`) |
| `+` | The spells you know, with their level, school, failure chance and memory; here you can also reorder them |
| `M-t` `M-j` | Turn the undead, jump (`#turn`, `#jump`) |
| `M-m` `M-R` | Use the power of the form you are in; mount or leave a saddled steed (`#monster`, `#ride`) |
| `o` `c` | Open or close a door |
| `M-d` `M-f` `M-u` `M-s` `Ctrl+T` | Dip, force a lock, untrap, sit, teleport |
| `M-l` or `#loot` | Loot a box or a bag, or take the saddle off an animal beside you |
| `p` `M-p` | Pay, pray |
| `S` | Save and quit |
| `#` | A command by its name |
| `?` | Help |
| `Esc` | Cancel a prompt |

`M-` is Alt: `M-p` is Alt and `p`.

The game can be won: the way down leads through Gehennom to the Amulet of Yendor, the way up through the Elemental Planes to your god's altar on the Astral Plane. Instruments, candles and the Bell are applied (`a`), books are read (`r`), and the Amulet is offered with `M-o`.

The [handbook](https://nethacked.yemelianov.dev/handbook/) (also [in Ukrainian](https://nethacked.yemelianov.dev/handbook/?lang=uk)) has the items, monsters and levels, and calculators for shop prices, spell failure and prayer. It is all spoilers; the game page links to it.

`e` asks first about food on the floor. A lamp or a candle is lit and put out by applying it (`a`). A wand is broken by applying it (`a`). A leash, a whistle, a stethoscope, a saddle, a towel, a horn, a whip, a pole-arm and a grappling hook are applied too; `M-T` (`#tip`) also tips your hat. The moon, Friday the 13th and the night come from your computer's clock.

When several messages arrive in one turn, they are shown one line at a time with `--More--`. Press any key to see the next one.

![The help overlay](images/play-help.png)

### URL options

| Option | Effect |
|---|---|
| `?pack=hard-mode` | Play on a bundled rule pack. Its id is shown in the status line |
| `?lang=uk` | Ukrainian: the page's own text (role menu, prompts, help, status labels) and the engine's messages and item names |
| `?seed=42` | A fixed seed, so the same keys replay the same game |

Options can be combined, for example `https://nethacked.yemelianov.dev/?pack=hard-mode&seed=7`.

![Ukrainian, on the Hard Mode pack](images/play-pixel-uk.png)

---

## 2. In the browser: the developer client

The GitHub Pages site is the full web client. It adds:
- a tile canvas renderer;
- an AI arena that runs scripted and neural policies;
- tournament benchmark tables;
- the **rule pack manager** (`packs.html`).

The pack manager lists vanilla, the bundled packs and packs you upload. For each pack it shows:
- monsters, items and roles;
- validation diagnostics;
- a field-by-field diff against vanilla.

It also edits pack patches, either in a form or as raw TOML, and downloads the built `.nhpack`. See [Rule Packs](rule-packs.md) for the format.

![The pack manager showing Hard Mode's diff against vanilla](images/pack-manager-diff.png)

Packs you upload stay in your browser, in IndexedDB. They are never sent anywhere.

---

## 3. In a terminal

![The native terminal UI: role selection](images/tui-title.png)

![The native terminal UI: in the dungeon](images/tui.png)

```bash
cargo install --path crates/nethacked-tui --locked   # installs `nethacked` into ~/.cargo/bin
nethacked                      # choose a character, then play
nethacked -u Ann-Wiz-Elf       # name her; the suffixes pick and are not asked
nethacked --seed 7             # fixed seed
nethacked --pack hard-mode     # an installed rule pack (see `nethacked-pack install`)
nethacked --pack path/to/pack  # or a pack directory / .nhpack file
nethacked --uk                 # Ukrainian
```

The TUI needs a terminal of at least 80×24, and it redraws when the terminal is resized. The bottom line lists the main keys. `?` shows the rest, and `Esc` asks before quitting.

---

## 4. Over SSH

The TUI is an ordinary terminal program, so it works over SSH as long as SSH allocates a terminal.

### Your own server

```bash
ssh -t you@host nethacked
```

`-t` is required. Without it there is no pseudo-terminal, so raw mode fails and nothing is drawn.

### A public `ssh play@host` account

This setup works like nethack.alt.org. Create a dedicated account whose only command is the game:

```bash
sudo useradd -m -s /bin/sh play
sudo passwd -d play                      # passwordless; or set a published password
sudo install -m755 ~/.cargo/bin/nethacked /usr/local/bin/nethacked
```

Then add this to `/etc/ssh/sshd_config` and reload sshd (`sudo systemctl reload sshd`):

```
Match User play
    ForceCommand /usr/local/bin/nethacked
    PermitEmptyPasswords yes      # only if you chose passwordless play
    PermitTTY yes
    AllowTcpForwarding no
    AllowAgentForwarding no
    X11Forwarding no
    PermitTunnel no
```

Anyone can now play with `ssh play@host`. Each connection is a separate process.

Things to know:
- **The terminal saves games, and a shared account shares them.** `S` saves and quits, and a closed terminal or a dropped connection saves the game the same way. The file is `<data dir>/save/<hero name>.ned`, where the data dir is `$XDG_DATA_HOME/nethacked` (else `~/.local/share/nethacked`) and the hero's name is the role's ("Valkyrie"). The next start that picks the same role continues that game and deletes the file. On the `play` account the data dir is the same for everybody, so the next visitor who picks Valkyrie continues the last one's game, and two games of one role overwrite each other's save. The same directory holds the high-score list (`record`) and the dumplogs.
- **Give each connection its own data directory.** Install this script as `/usr/local/bin/nethacked-play` (mode 755) and point `ForceCommand` at it:

  ```sh
  #!/bin/sh
  # One data directory per connection (saves, high scores, dumplogs), removed
  # when the game ends or the connection drops.
  d=$(mktemp -d "${TMPDIR:-/tmp}/nethacked.XXXXXX") || exit 1
  trap 'rm -rf "$d"' EXIT
  trap 'exit 1' HUP TERM
  XDG_DATA_HOME=$d /usr/local/bin/nethacked "$@"
  ```

  ```
  ForceCommand /usr/local/bin/nethacked-play
  ```

  The shell is not replaced by the game (no `exec`), so it waits for the game to finish, including the save that a hangup triggers, and only then removes the directory. Two connections never see each other's save. What a player loses: there is no game to come back to. `S` still works, but the save is deleted with the connection, and so are that player's high-score entries and dumplogs. A connection killed with SIGKILL leaves its directory behind; clear old `nethacked.*` directories in `/tmp` now and then (for example with `find /tmp -maxdepth 1 -name 'nethacked.*' -mtime +1 -exec rm -rf {} +`).
- **Reattaching needs `tmux` and an account per player.** `ForceCommand tmux new -A -s game /usr/local/bin/nethacked` keeps the game running when the connection drops (the game gets no hangup, so nothing is saved, and the next connection of the same account attaches to the running game). tmux keeps one server per user, so this works for one account per player. On a shared `play` account every visitor would attach to the same session, see the same screen and type into the same game. An abandoned session stays until its game ends, so clean those up too. The data dir of the account is its own, so `S` saves persist there as described above.
- **Rate-limit public access.** Use `MaxStartups` and `MaxSessions` in `sshd_config`, plus a tool such as `fail2ban`. Keep the `play` account free of a real shell and of anything secret.
- **Cloudflare cannot carry this SSH traffic by itself.** Workers and Containers accept only HTTP and WebSocket. Plain SSH through Cloudflare needs Spectrum, or Cloudflare Tunnel in front of a machine you run. That is why the Cloudflare site is the WebAssembly terminal described above.

---

## See also

- [Web and WebAssembly](web-and-wasm.md): how the browser builds work and how they are deployed.
- [Rule Packs](rule-packs.md): the pack format and the `nethacked-pack` CLI.
- [Architecture](architecture.md): how the engine is put together.
