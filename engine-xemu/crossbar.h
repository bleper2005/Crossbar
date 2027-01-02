// This file belongs to the Crossbar version of xemu.
//
// Crossbar starts the emulator with -crossbar_host <window>. The game then
// draws inside of that window, and Crossbar takes care of everything around it:
// there are no own windows, menus or questions.
//
// This program is free software; you can redistribute it and/or modify it under
// the terms of the GNU General Public License as published by the Free Software
// Foundation; either version 2 of the license, or (at your option) any later
// version.
#ifndef XEMU_CROSSBAR_H
#define XEMU_CROSSBAR_H

#include <stdbool.h>
#include <SDL3/SDL.h>

#include "xemu-input.h"

#ifdef __cplusplus
extern "C" {
#endif

// Reads the options that start with -crossbar_ and takes them out of the list.
void crossbar_start(int argc, char **argv);
// True when Crossbar started this program.
bool crossbar_hosted(void);
// Puts the window of the game into the window of Crossbar.
void crossbar_take_window(SDL_Window *window);
// A message for the person who plays. Crossbar shows it when the game ends.
void crossbar_say(const char *message);
// The same for something that went wrong. Before the game runs, it is the end.
void crossbar_error(const char *message);
// The finished picture is in the current framebuffer, not on the screen yet.
void crossbar_picture_done(SDL_Window *window);
// The controller setup of Crossbar.
void crossbar_change_input(ControllerState *state);
uint16_t crossbar_rumble(uint16_t strength);
// Writes the video settings of Crossbar into the settings of the console.
void crossbar_console_settings(const char *eeprom_path);

// In xemu.c: the console stands still (or goes on).
void crossbar_pause(bool pause);

#ifdef __cplusplus
}
#endif

#endif
