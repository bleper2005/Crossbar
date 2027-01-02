# The xemu engine

Crossbar has two engines for games of the original Xbox:

- **Built-in** (a changed Cxbx-Reloaded, see `engine-xbox`). Works right away.
- **xemu**. Runs more games, because it imitates the whole console. It needs two files of a real Xbox, which are **not** part of Crossbar and never will be: the boot ROM and a BIOS that starts unsigned programs. Copy them from your own console and put them into the folder `Xbox system files` next to Crossbar. Crossbar then uses xemu by itself.

Not for piracy. Only use copies of discs and consoles you own. Please don't ask for these files and don't share them.

## What is here

The engine is [xemu](https://xemu.app) v0.8.141 (GNU General Public License, version 2) with a small addition:

- `crossbar.cc`, `crossbar.h`: the game draws inside the window of Crossbar, stands still and gives its picture when the Guide opens, and uses the controller setup of Crossbar.
- `crossbar.manifest`: folder names may have letters of every language.
- `apply.py`: puts all of that into xemu's source. It changes the places where xemu would open its own window, menus and questions.

GitHub builds it: see `.github/workflows/xbox-engine.yml` and the runs under Actions. To build it yourself, get xemu's source at v0.8.141, run `python apply.py <folder>` and follow xemu's own guide.

The hard disk that Crossbar starts with is xemu's empty one without any files of Microsoft: https://github.com/xemu-project/xemu-hdd-image
