# The engine for original Xbox games

`engine/Xbox Engine.zip` holds [Cxbx-Reloaded](https://github.com/Cxbx-Reloaded/Cxbx-Reloaded) at commit `585c49a50af1255ab155099e06f24505f9c5a800` with `crossbar-engine-xbox.patch`. It is a program of its own that Crossbar starts, and like Cxbx-Reloaded it is under the GNU General Public License, version 2. The text is in the zip and in the source of Cxbx-Reloaded (`COPYING`). Crossbar itself stays under the MIT License.

It needs no files from a console.

What the patch changes:

- Draws inside Crossbar's window (`/host`), without windows, menus or questions of its own. Messages go into a file (`/say`), which Crossbar shows.
- Plays directly from an `.iso` file (`/iso`, `/disc`). Only the small program files of the disc are copied.
- Holds the game, its clock and its sound while the Guide is open, and saves the last picture for it (`/pictures`)
- Uses controllers the way Crossbar sets them up (`/pad`), for up to four players
- Even steps between the pictures, so a game with 30 pictures per second really gets 30
- Uses the brightness a game asks for
- Games can use the picture on the TV as a texture (the motion trails and colors of Grand Theft Auto III)
- No line of old picture at the top and left edge in higher resolutions
- Widescreen for games that can do it (`/wide`), from the first start, also if they do not tell the graphics card about it
- The clock keeps its exact speed. Every look at it lost a part of a microsecond, which made it run at a sixth of its speed in the launcher of Half-Life 2.
- One thread works through the list of graphics commands, which is much faster, and a list that leads out of the memory does not crash the game
- A texture that stays in use is looked at once in every picture, so movies do not stand still
- Sound packets are checked every 2 ms instead of every 300 ms
- A game can start another program of its disc with all options
- The parts of a save of Half-Life 2 are counted when they are written, so the save can be loaded
- Folders can have letters of every language

## Build

Visual Studio 2022 or newer with C++ and CMake.

    git clone https://github.com/Cxbx-Reloaded/Cxbx-Reloaded
    cd Cxbx-Reloaded
    git checkout 585c49a50af1255ab155099e06f24505f9c5a800
    git submodule update --init --recursive
    git apply --ignore-whitespace path/to/crossbar-engine-xbox.patch
    cmake -B build -G "Visual Studio 17 2022" -A Win32
    cmake --build build --config Release --target cxbxr-ldr cxbxr-emu

The zip needs `cxbxr-ldr.exe`, `cxbxr-emu.dll`, `SDL2.dll`, `glew32.dll`, `subhook.dll` and the folder `hlsl` from `build/bin/Release`, and Microsoft's 32-bit C++ files. Crossbar unpacks it into the folder `Xbox data`, where the saves of these games are too.
