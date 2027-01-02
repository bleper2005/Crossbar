"""apply.py <source of xemu v0.8.141>: puts the Crossbar part into it. Stops if a place to change is not found exactly once."""
import pathlib, shutil, sys

here, source = pathlib.Path(__file__).resolve().parent, pathlib.Path(sys.argv[1])
edits = []
def change(file, old, new): edits.append((file, old, new))

# ---- the window and the main loop ----
X = "ui/xemu.c"
change(X, '#include "xemu-os-utils.h"\n', '#include "xemu-os-utils.h"\n#include "crossbar.h"\n')
change(X, "    // Create main window\n", "    if (crossbar_hosted()) {\n        window_flags |= SDL_WINDOW_HIDDEN | SDL_WINDOW_BORDERLESS;\n    }\n\n    // Create main window\n")
change(X, "    g_free(title);\n    SDL_SetWindowMinimumSize(m_window, min_window_width, min_window_height);\n",
       "    g_free(title);\n    if (crossbar_hosted()) {\n        crossbar_take_window(m_window);\n    } else {\n        SDL_SetWindowMinimumSize(m_window, min_window_width, min_window_height);\n    }\n")
change(X, "    if (disp_mode && (disp_mode->w", "    if (!crossbar_hosted() && disp_mode && (disp_mode->w")
change(X, "    xemu_hud_render();\n    glFinish();\n", "    xemu_hud_render();\n    if (crossbar_hosted()) {\n        crossbar_picture_done(scon->real_window);\n    }\n    glFinish();\n")
change(X, "    while (SDL_PollEvent(ev)) {\n", """    while (SDL_PollEvent(ev)) {
        // The keyboard, the mouse and the focus belong to Crossbar.
        if (crossbar_hosted() &&
            ((ev->type >= SDL_EVENT_KEY_DOWN &&
              ev->type <= SDL_EVENT_MOUSE_WHEEL) ||
             ev->type == SDL_EVENT_WINDOW_MOUSE_ENTER ||
             ev->type == SDL_EVENT_WINDOW_FOCUS_GAINED ||
             ev->type == SDL_EVENT_WINDOW_FOCUS_LOST)) {
            continue;
        }

""")
change(X, "static void poll_events(struct xemu_console *scon)\n{", """void crossbar_pause(bool pause)
{
    xemu_main_loop_lock();
    if (pause && runstate_is_running()) {
        vm_stop(RUN_STATE_PAUSED);
    } else if (!pause && !runstate_is_running()) {
        vm_start();
    }
    xemu_main_loop_unlock();
}

static void poll_events(struct xemu_console *scon)
{""")
change(X, "    gArgc = argc;\n    gArgv = argv;\n", "    crossbar_start(argc, argv);\n    gArgc = argc;\n    gArgv = argv;\n")
# Two windows that say something nobody could answer behind Crossbar
change(X, '        fprintf(stderr, "%s", err_msg);\n        SDL_ShowSimpleMessageBox(', '        fprintf(stderr, "%s", err_msg);\n        crossbar_say(err_msg);\n        if (!crossbar_hosted())\n        SDL_ShowSimpleMessageBox(')
change(X, "    if (m_context == NULL) {\n        SDL_ShowSimpleMessageBox(", '    if (m_context == NULL) {\n        crossbar_say("The graphics card does not support OpenGL 4.0, which original Xbox games need");\n        if (!crossbar_hosted())\n        SDL_ShowSimpleMessageBox(')

# ---- no own menus ----
M = "ui/xui/main.cc"
change(M, '#include "notifications.hh"\n', '#include "notifications.hh"\n#include "../crossbar.h"\n')
change(M, "void xemu_hud_process_sdl_events(SDL_Event *event)\n{\n", "void xemu_hud_process_sdl_events(SDL_Event *event)\n{\n    if (crossbar_hosted()) {\n        return;\n    }\n\n")
change(M, "void xemu_hud_update(void)\n{\n", """void xemu_hud_update(void)
{
    if (crossbar_hosted()) {
        int width, height;
        SDL_GetWindowSizeInPixels(xemu_get_window(), &width, &height);
        RenderFramebuffer(g_tex, width, height, g_flip_req);
        return;
    }

""")
change(M, "void xemu_hud_render()\n{\n", "void xemu_hud_render()\n{\n    if (crossbar_hosted()) {\n        return;\n    }\n\n")
N = "ui/xui/notifications.cc"
change(N, '#include "notifications.hh"\n', '#include "notifications.hh"\n#include "../crossbar.h"\n')
change(N, "void xemu_queue_error_message(const char *msg)\n{\n", "void xemu_queue_error_message(const char *msg)\n{\n    crossbar_say(msg);\n")

# ---- controllers ----
I = "ui/xemu-input.c"
change(I, '#include "xemu-input.h"\n', '#include "xemu-input.h"\n#include "crossbar.h"\n')
change(I, "    int port = xemu_input_get_controller_default_bind_port(new_con, 0);\n",
       "    int port = xemu_input_get_controller_default_bind_port(new_con, 0);\n    if (crossbar_hosted()) {\n        // Many games want a controller from the start\n        port = SDL_HasGamepad() ? -1 : 0;\n    }\n")
change(I, "        // Attempt to re-bind to port previously bound to\n", """        // The first controller takes the place that was kept for it
        if (crossbar_hosted() && xemu_input_get_bound(0) &&
            xemu_input_get_bound(0)->type == INPUT_DEVICE_SDL_KEYBOARD) {
            xemu_input_bind(0, NULL, 0);
        }

        // Attempt to re-bind to port previously bound to
""")
change(I, "        xemu_input_update_sdl_controller_state(state);\n    }\n", "        xemu_input_update_sdl_controller_state(state);\n    }\n    crossbar_change_input(state);\n")
change(I, "    SDL_RumbleGamepad(state->sdl_gamepad, state->rumble_l, state->rumble_r, 250);\n",
       "    SDL_RumbleGamepad(state->sdl_gamepad, crossbar_rumble(state->rumble_l),\n                      crossbar_rumble(state->rumble_r), 250);\n")

# ---- the settings of the console ----
V = "system/vl.c"
change(V, '#include "ui/xemu-input.h"\n', '#include "ui/xemu-input.h"\n#include "ui/crossbar.h"\n')
change(V, "    int size = get_image_size(path, NULL);\n\n    if (size < 0) {\n        char *msg = g_strdup_printf(\"Failed to open EEPROM", "    crossbar_console_settings(path);\n\n    int size = get_image_size(path, NULL);\n\n    if (size < 0) {\n        char *msg = g_strdup_printf(\"Failed to open EEPROM")

# ---- widescreen ----
A = "hw/xbox/acpi_xbox.c"
change(A, "    if (addr == XBOX_PM_GPIO_ASPECT_RATIO) {\n", "    fprintf(stderr, \"gpio 0x%x = 0x%x\\n\", (unsigned)addr, (unsigned)val);\n    if (addr == XBOX_PM_GPIO_ASPECT_RATIO) {\n")

# ---- the program ----
change("ui/xui/meson.build", "  'compat.cc',\n", "  'compat.cc',\n  'crossbar.cc',\n")
change("version.rc", 'IDI_ICON1 ICON', '1 24 "crossbar.manifest"\n\nIDI_ICON1 ICON')
change("version.rc", '"xemu: Original Xbox Emulator"', '"Crossbar engine for original Xbox games (changed xemu)"')

texts = {}
for file, old, new in edits:
    text = texts.setdefault(file, (source / file).read_text("utf-8"))
    if text.count(old) != 1: sys.exit(f"{file}: found {text.count(old)} times instead of once:\n{old}")
    texts[file] = text.replace(old, new)
for file, text in texts.items(): (source / file).write_text(text, "utf-8", newline="\n")
for name, place in (("crossbar.h", "ui"), ("crossbar.cc", "ui/xui"), ("crossbar.manifest", "")): shutil.copy(here / name, source / place / name)
print("changed", len(texts), "files")
