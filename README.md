# Crossbar

Play your own Xbox 360 and original Xbox games on a Windows PC. Crossbar has engines with fixes for the games and a console style menu around it. You control everything with a controller, and games run inside the menu instead of in a window of their own.

> **Crossbar is not for piracy.** Only use copies of discs you own. There are no games here, and no help with finding any.

**[Download the newest version](https://github.com/bleper2005/Crossbar/releases/latest)**

![The games in the default style](docs/games.jpg)

## What it does

- Shows your games with their official artwork, saves, achievements and play time
- Ten menu styles: your games as boxes on shelves, a crossbar like on the PS3, the Xbox 360 dashboards from 2005 to 2012, Freestyle, Aurora and XeXMenu
- **Crossbar Live**, if you want it: friends, who plays what, messages and achievements, in the menu and in the Guide over a game
- A Guide on the Xbox button, in every game and in every style
- **Your own games:** put `.iso` files into the `Games` folder, pick files and folders from any drive in the menu, or drop them onto the window
- **USB drives:** loads games that a 360 installed on a USB drive, and copies, moves, backs up and deletes saves in both directions
- **Original Xbox games:** plays `.iso` files of the first Xbox as well, as sharp as your screen and in widescreen if the game can do it. Right away in the built-in engine, which was tested with Grand Theft Auto III. With the system files of your own Xbox, games run in xemu instead, which plays many more of them. Tested with Halo 2 and Grand Theft Auto III.
- **Runs the games better:** the engine for Xbox 360 games is a changed version of Xenia Canary. Graphics effects are prepared before you need them, so levels do not start black and the picture stays smooth.
- **A page for every game** (Y, then **Game Page**): achievements, saves, pictures, controller, cheats, patches and settings in one place
- **Controller Setup:** choose what every button does, dead zones for the sticks, camera direction and vibration, for all games or only one
- **Patches:** gets the patches of the Xenia community for a game and only shows the ones that fit your disc. All of them are off until you turn them on.
- **Cheat menu** in the campaigns of Black Ops and Modern Warfare 2
- **Settings for each game:** resolution, smooth edges, sharpening, distant ground, picture shape, and two that can fix wrong light or missing things. They are used from the next start of that game.
- **Desktop shortcuts** for single games, with their cover as the icon
- **Favorites and order:** put the games you like first, and sort the rest by last played, name or time played
- **Pictures:** take one in the Guide, look at them in the menu, and use them as covers or backgrounds. Your own covers go into the `Covers` folder.
- **Automatic updates:** new versions, and better settings for single games as they are found. You can turn this off.

![The page of a game](docs/page.jpg)

![Saves on a USB drive](docs/usb.jpg)

![Four of the ten styles](docs/styles.jpg)

**Questions, problems and ideas:** [join the Discord server](https://discord.gg/CGwVmkdeP6). It is only for games you dumped yourself, so no piracy talk there.

## Start

1. Download `Crossbar-….zip` and unpack the folder where you want it, for example `D:\Crossbar`. Not into `Program Files`.
2. Start `Crossbar.exe`. Windows may say that it does not know this program, because it is not signed: **More info**, then **Run anyway**.
3. A short setup helps you with the menu style, your games and the controller. Put your `.iso` files into `Games`, or choose **Add Your Own Games**.

Your first game creates a profile called "Player". You can change its name and picture in the menu.

You need 64-bit Windows 10 or 11, a graphics card with DirectX 12, and best an Xbox controller. The menu also works with a keyboard: arrow keys, Enter, Esc, and Tab for options. F11 switches between the full screen and a window.

## Saves and USB drives

| | |
|---|---|
| From a 360 to this PC | Copy the save to a USB drive on the 360, then **USB Drive**, **Saves on USB**, **Copy to This PC** |
| From one PC to another | **Copy Saves to USB**, then the same as above on the other PC |
| Back to a 360 | Only the original file the 360 made: **Back Up for the 360**, later **Put Back on USB**. A 360 does not accept saves that were played on a PC, because it signs its own. |

Before Crossbar replaces or deletes a save, it puts a copy into `Save backups`. Every copy is read back and compared.

To make room on the USB drive for the next discs, choose **Load Games from USB**, **Delete Loaded Games**. It only deletes games whose `.iso` file is on this PC, and never saves.

After each game, Crossbar also keeps a copy of every save that changed, and the newest 8 of them stay. To get one back, press **Y** on the save, then **Restore a Backup**. You can turn this off in the settings.

Saves of original Xbox games in xemu are on its virtual hard disk, `Xbox data/xemu/disk.qcow2`. Crossbar reads them from there after every game, so they are in **Saved Games**, in the automatic backups and can be copied to and from USB like all others. The two engines have separate saves.

## Box art

The boxes are scans from [XboxUnity](https://xboxunity.net) and from Microsoft's own picture server. Crossbar asks for the title number of a game once and keeps the picture in the folder `Box art`. Nothing else is sent. **Settings**, **Box Art** turns it off. The pictures belong to their publishers and are not part of Crossbar.

## Crossbar Live

Crossbar Live is the online part of Crossbar. It runs on our own small server and has nothing to do with Xbox Live or Microsoft. There is no multiplayer. It is off until you join, and nothing is sent before that.

You join with a gamertag, in the menu under **Users** or in the Guide. There is no email and no password: your PC gets a key, and a second PC gets in with a code from the first. If you lose the only PC that is signed in, the account can't be opened again.

- Friends, who is online and what they play
- Messages to friends, also from the Guide during a game
- Your achievements next to those of your friends
- New: friends and leaderboards inside Xbox 360 games. It is off. Turn it on for a game under **Game Settings**, **Crossbar Live in the Game**. Only Modern Warfare 2 is tested so far: it reads your friends and shows your ranks and theirs. Other games may have problems with it, then turn it off again. You can’t play online matches.

![Friends in Crossbar Live](docs/live.jpg)

What is stored and who sees it is written in the menu and on [live.bleepis.com](https://live.bleepis.com). **Delete Account** removes everything at once. The source of the server is in `live`.

## Compatibility

[The list of tested games](https://crossbar.bleepis.com/compatibility/) says how each one runs. It is made from `compatibility.json`.

## Original Xbox system files

The built-in engine needs nothing. xemu imitates the whole console and needs two files from it: the boot ROM (512 bytes) and a BIOS that starts unsigned programs (256 KB to 1 MB). If you copied them from your own Xbox, choose **Original Xbox System Files** in the settings and put them into the folder that opens. The names don't matter. From then on games start in xemu. A game with saves in the built-in engine stays there, and you can choose the engine for each game in its settings.

These files belong to Microsoft. They are not in Crossbar, there is no link to them here, and please don't ask for them on Discord.

## Updates

Crossbar looks for a new release on this page when it starts. It checks the SHA-256 of every file and puts it in at the next start. The old version stays next to it as `.old`. Nothing about you or your games is sent.

If you press **Look for Patches Online**, Crossbar gets the patches for that game from [xenia-canary/game-patches](https://github.com/xenia-canary/game-patches). They are made by other people and are not part of Crossbar.

`games.json` has the settings for single games. If a game has problems, press Y on it and choose **Problem Report**. Crossbar saves a text file with your version, graphics card and the log of the engine, without names, folders or your profile. Post it on [Discord](https://discord.gg/CGwVmkdeP6) and say what you see.

## The engines

Xbox 360 games run in a changed version of [Xenia Canary](https://github.com/xenia-canary/xenia-canary) (BSD license). Thank you to everyone who works on it. What was changed and how to build it: [engine/README.md](engine/README.md). Please don't report problems with Crossbar to these projects.

Original Xbox games run in a changed version of [Cxbx-Reloaded](https://github.com/Cxbx-Reloaded/Cxbx-Reloaded), a program of its own under the GNU General Public License, version 2. Thank you to everyone who works on this one as well. Changes and source: [engine-xbox/README.md](engine-xbox/README.md).

With your system files they run in [xemu](https://xemu.app), also under the GNU General Public License, version 2, with a small addition. Many thanks to its authors too: [engine-xemu/README.md](engine-xemu/README.md).

## Build it yourself

`cargo build --release` in this folder and in `loader`. `cargo test --release` runs the tests. `tools/release.py` makes the whole download. All sounds and the music are made by `tools/make_sounds.py` and `tools/make_sounds_360.py`.

| Folder | What it is |
|---|---|
| `src` | The menu (Rust, wgpu) |
| `loader` | Reads 360 installs from USB drives and turns them into checked `.iso` files |
| `engine` | The changes to Xenia Canary |
| `engine-xbox` | The changes to Cxbx-Reloaded |
| `engine-xemu` | The addition to xemu |

## License

MIT, see [LICENSE](LICENSE). Font: M PLUS 1p (OFL). The engines and the libraries have their own licenses, which are in the download.

Crossbar is not made, supported or approved by Microsoft, Sony, the Xenia project, the Cxbx-Reloaded project, the xemu project or the makers of the other menus. Xbox, Xbox 360 and PS3 are trademarks of their owners. The menus are drawn from scratch to look like the originals and contain none of their files.
