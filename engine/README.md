# The engine

`Crossbar Engine.exe` is [Xenia Canary](https://github.com/xenia-canary/xenia-canary) at commit `22f90086f83326cefe4ea13153f96dc4d7df038e` with `crossbar-engine.patch`.

What the patch changes:

- Draws inside Crossbar's window (`--host_window`) and can hold the game while the Guide is open
- Smoother pictures with the Direct3D 12 backend: graphics effects are prepared with several threads and saved ones before the game starts, and a level does not start black while its effects are missing
- Creates a profile at the first start (`--first_profile_name`)
- Changes what the buttons of the controller do, with working dead zones and weaker vibration (`--pad_setup`), and can use patches from any folder (`--patch_folder`)
- A cheat menu for the campaigns of Black Ops and Modern Warfare 2 (Back + D-pad up)
- Crossbar Live for games (`--local_live`, `--live_folder`): the friends list, leaderboards and a few words over the game. The engine itself never goes online, it only shares a folder with Crossbar

## Build

Visual Studio 2022 or newer with C++, Python 3 and CMake.

    git clone https://github.com/xenia-canary/xenia-canary
    cd xenia-canary
    git checkout 22f90086f83326cefe4ea13153f96dc4d7df038e
    git submodule update --init --depth=1
    git apply --ignore-whitespace path/to/crossbar-engine.patch
    python xenia-build.py build --config=Release --target=xenia-app

The result is `build/bin/Windows/Release/xenia_canary.exe`. Put it into Crossbar's `engine` folder as `Crossbar Engine.exe`.
