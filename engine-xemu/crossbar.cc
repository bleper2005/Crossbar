// This file belongs to the Crossbar version of xemu. See crossbar.h.
//
// This program is free software; you can redistribute it and/or modify it under
// the terms of the GNU General Public License as published by the Free Software
// Foundation; either version 2 of the license, or (at your option) any later
// version.
#include "common.hh"

#include "../crossbar.h"

#include <windows.h>

#include <algorithm>
#include <array>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <string_view>
#include <vector>

namespace {

// The messages of Crossbar, the same as for its other engines.
constexpr UINT kHold = WM_APP + 0x50;     // wparam: 1 = stand still, 0 = go on
constexpr UINT kPicture = WM_APP + 0x55;  // wparam: number of the picture

HWND host = nullptr;
HWND game = nullptr;
WNDPROC xemu_window = nullptr;
std::string say_file;
std::string picture_folder;
std::string name = "Game";
uint32_t video = 0;
bool set_video = false;
int picture = -1;
// The Guide was opened, and the game goes on until its picture is saved.
bool wanted = false;
bool held = false;
bool running = false;  // the game has drawn something

// ---- controllers ----
constexpr size_t kCount = 16;
constexpr size_t kFirstTrigger = 14;
struct Button {
  std::string_view name;
  uint16_t bit;
};
constexpr std::array<Button, kCount> kButtons = {{
    {"up", CONTROLLER_BUTTON_DPAD_UP},
    {"down", CONTROLLER_BUTTON_DPAD_DOWN},
    {"left", CONTROLLER_BUTTON_DPAD_LEFT},
    {"right", CONTROLLER_BUTTON_DPAD_RIGHT},
    {"start", CONTROLLER_BUTTON_START},
    {"back", CONTROLLER_BUTTON_BACK},
    {"ls", CONTROLLER_BUTTON_LSTICK},
    {"rs", CONTROLLER_BUTTON_RSTICK},
    {"lb", CONTROLLER_BUTTON_WHITE},
    {"rb", CONTROLLER_BUTTON_BLACK},
    {"a", CONTROLLER_BUTTON_A},
    {"b", CONTROLLER_BUTTON_B},
    {"x", CONTROLLER_BUTTON_X},
    {"y", CONTROLLER_BUTTON_Y},
    {"lt", 0},
    {"rt", 0},
}};

int Find(std::string_view word) {
  for (size_t i = 0; i < kCount; ++i) {
    if (kButtons[i].name == word) {
      return int(i);
    }
  }
  return -1;
}

std::vector<std::string> Split(const std::string &words) {
  std::vector<std::string> all;
  for (size_t at = 0; at < words.size();) {
    const size_t end = std::min(words.find(',', at), words.size());
    all.push_back(words.substr(at, end - at));
    at = end + 1;
  }
  return all;
}

int16_t Axis(double value) {
  return int16_t(std::lround(std::clamp(value, -32768.0, 32767.0)));
}

// The controller setup of Crossbar, in the same words as for its other engines:
//   a=b            pressing A acts as B ("none" = does nothing)
//   dead_left=15   dead zone of the left stick in percent, same for dead_right
//   rumble=50      strength of the vibration in percent
//   swap_sticks, invert_look
class PadSetup {
 public:
  PadSetup() {
    for (size_t i = 0; i < kCount; ++i) {
      acts_as_[i] = int(i);
    }
  }

  void Read(const std::string &word) {
    swap_sticks_ |= word == "swap_sticks";
    invert_look_ |= word == "invert_look";
    const size_t middle = word.find('=');
    if (middle == std::string::npos) {
      return;
    }
    const std::string key = word.substr(0, middle);
    const std::string value = word.substr(middle + 1);
    const int number = std::clamp(std::atoi(value.c_str()), 0, 100);
    if (key == "dead_left") {
      dead_left_ = std::min(number, 90) / 100.0;
    } else if (key == "dead_right") {
      dead_right_ = std::min(number, 90) / 100.0;
    } else if (key == "rumble") {
      rumble_ = number;
    } else if (const int from = Find(key); from >= 0) {
      const int to = Find(value);
      if (to >= 0 || value == "none") {
        acts_as_[from] = to;
      }
    }
  }

  void Apply(ControllerState *pad) const {
    const uint16_t buttons = pad->buttons;
    const int lt = pad->axis[CONTROLLER_AXIS_LTRIG];
    const int rt = pad->axis[CONTROLLER_AXIS_RTRIG];
    int triggers[2] = {0, 0};
    pad->buttons = 0;
    for (size_t i = 0; i < kCount; ++i) {
      const int pressed = i == kFirstTrigger       ? lt
                          : i == kFirstTrigger + 1 ? rt
                          : buttons & kButtons[i].bit ? 32767
                                                      : 0;
      const int to = acts_as_[i];
      if (to < 0 || pressed <= 0) {
        continue;
      }
      if (size_t(to) >= kFirstTrigger) {
        int &trigger = triggers[to - kFirstTrigger];
        trigger = std::max(trigger, pressed);
      } else if (pressed > 32767 * 30 / 255) {
        pad->buttons |= kButtons[to].bit;
      }
    }
    pad->axis[CONTROLLER_AXIS_LTRIG] = int16_t(triggers[0]);
    pad->axis[CONTROLLER_AXIS_RTRIG] = int16_t(triggers[1]);
    int16_t *lx = &pad->axis[CONTROLLER_AXIS_LSTICK_X];
    int16_t *ly = &pad->axis[CONTROLLER_AXIS_LSTICK_Y];
    int16_t *rx = &pad->axis[CONTROLLER_AXIS_RSTICK_X];
    int16_t *ry = &pad->axis[CONTROLLER_AXIS_RSTICK_Y];
    DeadZone(dead_left_, lx, ly);
    DeadZone(dead_right_, rx, ry);
    if (swap_sticks_) {
      std::swap(*lx, *rx);
      std::swap(*ly, *ry);
    }
    if (invert_look_) {
      *ry = Axis(-double(*ry));
    }
  }

  uint16_t Rumble(uint16_t speed) const {
    return uint16_t(uint32_t(speed) * rumble_ / 100);
  }

 private:
  // Nothing happens inside the zone. Outside it starts at zero again, so slow
  // movements stay possible, and the full way still gives the full speed.
  static void DeadZone(double zone, int16_t *x, int16_t *y) {
    if (zone <= 0.0) {
      return;
    }
    const double reach =
        std::min(std::hypot(double(*x), double(*y)) / 32767.0, 1.4143);
    const double scale = reach <= zone ? 0.0
                         : reach >= 1.0
                             ? 1.0
                             : (reach - zone) / (1.0 - zone) / reach;
    *x = Axis(*x * scale);
    *y = Axis(*y * scale);
  }

  std::array<int, kCount> acts_as_;
  bool swap_sticks_ = false;
  bool invert_look_ = false;
  double dead_left_ = 0.0;
  double dead_right_ = 0.0;
  uint32_t rumble_ = 100;
};

PadSetup setup;

// Buttons that press themselves, for tests: "12:start" or "20:ly:5" with
// seconds since the start and how long.
struct Press {
  double from, to;
  std::string what;
};
std::vector<Press> presses;
std::chrono::steady_clock::time_point started;

double Seconds() {
  return std::chrono::duration<double>(std::chrono::steady_clock::now() -
                                       started)
      .count();
}

void ReadPress(const std::string &word) {
  char what[16] = {};
  double from = 0.0, length = 0.2;
  if (std::sscanf(word.c_str(), "%lf:%15[^:]:%lf", &from, what, &length) >= 2) {
    presses.push_back({from, from + length, what});
  }
}

void AddPresses(ControllerState *pad) {
  const double now = Seconds();
  for (const Press &p : presses) {
    if (now < p.from || now > p.to) {
      continue;
    }
    const bool minus = p.what[0] == '-';
    const std::string what = minus ? p.what.substr(1) : p.what;
    const int16_t full = minus ? -32767 : 32767;
    if (what == "lx") {
      pad->axis[CONTROLLER_AXIS_LSTICK_X] = full;
    } else if (what == "ly") {
      pad->axis[CONTROLLER_AXIS_LSTICK_Y] = full;
    } else if (what == "rx") {
      pad->axis[CONTROLLER_AXIS_RSTICK_X] = full;
    } else if (what == "ry") {
      pad->axis[CONTROLLER_AXIS_RSTICK_Y] = full;
    } else if (what == "lt") {
      pad->axis[CONTROLLER_AXIS_LTRIG] = 32767;
    } else if (what == "rt") {
      pad->axis[CONTROLLER_AXIS_RTRIG] = 32767;
    } else if (const int i = Find(what); i >= 0) {
      pad->buttons |= kButtons[i].bit;
    }
  }
}

// ---- the window ----
std::wstring Wide(const std::string &text) {
  std::wstring wide(text.size() + 1, L'\0');
  wide.resize(MultiByteToWideChar(CP_UTF8, 0, text.data(), int(text.size()),
                                  wide.data(), int(wide.size())));
  return wide;
}

void Hold(bool on) {
  wanted = false;
  if (on != held) {
    held = on;
    crossbar_pause(on);
  }
}

LRESULT CALLBACK Window(HWND window, UINT message, WPARAM wparam, LPARAM lparam) {
  switch (message) {
    case kHold:
      // First the picture for the Guide. The next pass of the main loop saves
      // it and then stops the console.
      if (wparam && !held && !wanted) {
        wanted = true;
        picture = 0;
      } else if (!wparam) {
        Hold(false);
      }
      return 0;
    case kPicture:
      picture = int(wparam);
      return 0;
    case WM_SETCURSOR:
      SetCursor(nullptr);
      return TRUE;
    // The keys and the mouse of the emulator stay unused.
    case WM_KEYDOWN:
    case WM_KEYUP:
    case WM_SYSKEYDOWN:
    case WM_SYSKEYUP:
    case WM_CHAR:
    case WM_INPUT:
    case WM_MOUSEMOVE:
    case WM_MOUSELEAVE:
    case WM_LBUTTONDOWN:
    case WM_LBUTTONUP:
    case WM_LBUTTONDBLCLK:
    case WM_RBUTTONDOWN:
    case WM_RBUTTONUP:
    case WM_MOUSEWHEEL:
      return DefWindowProcW(window, message, wparam, lparam);
  }
  return CallWindowProcW(xemu_window, window, message, wparam, lparam);
}

void SavePicture(const std::string &file, int width, int height) {
  std::vector<uint8_t> pixels(size_t(width) * height * 4);
  GLint pack = 4, row = 0;
  glGetIntegerv(GL_PACK_ALIGNMENT, &pack);
  glGetIntegerv(GL_PACK_ROW_LENGTH, &row);
  glPixelStorei(GL_PACK_ALIGNMENT, 4);
  glPixelStorei(GL_PACK_ROW_LENGTH, 0);
  glReadPixels(0, 0, width, height, GL_BGRA, GL_UNSIGNED_BYTE, pixels.data());
  glPixelStorei(GL_PACK_ALIGNMENT, pack);
  glPixelStorei(GL_PACK_ROW_LENGTH, row);

  BITMAPFILEHEADER head = {};
  BITMAPINFOHEADER info = {};
  info.biSize = sizeof(info);
  info.biWidth = width;
  info.biHeight = -height;
  info.biPlanes = 1;
  info.biBitCount = 32;
  head.bfType = 0x4D42;
  head.bfOffBits = sizeof(head) + sizeof(info);
  head.bfSize = DWORD(head.bfOffBits + pixels.size());
  std::vector<uint8_t> all(head.bfSize);
  std::memcpy(all.data(), &head, sizeof(head));
  std::memcpy(all.data() + sizeof(head), &info, sizeof(info));
  const size_t line = size_t(width) * 4;
  for (int y = 0; y < height; ++y) {  // OpenGL starts at the bottom
    std::memcpy(all.data() + head.bfOffBits + y * line,
                pixels.data() + (height - 1 - y) * line, line);
  }
  // Under another name first, so nobody reads half a picture.
  const std::wstring whole = Wide(file), part = whole + L".new";
  const HANDLE out = CreateFileW(part.c_str(), GENERIC_WRITE, 0, nullptr,
                                 CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
  if (out == INVALID_HANDLE_VALUE) {
    return;
  }
  DWORD written = 0;
  const bool good = WriteFile(out, all.data(), DWORD(all.size()), &written, nullptr) &&
                    written == all.size();
  CloseHandle(out);
  if (good) {
    MoveFileExW(part.c_str(), whole.c_str(), MOVEFILE_REPLACE_EXISTING);
  }
}

}  // namespace

void crossbar_start(int argc, char **argv) {
  started = std::chrono::steady_clock::now();
  constexpr std::string_view kPrefix = "-crossbar_";
  for (int i = 1; i + 1 < argc; ++i) {
    if (!argv[i] || std::string_view(argv[i]).substr(0, kPrefix.size()) != kPrefix) {
      continue;
    }
    const std::string key = argv[i] + kPrefix.size();
    const std::string value = argv[i + 1];
    argv[i] = argv[i + 1] = nullptr;
    ++i;
    if (key == "host") {
      const HWND window = HWND(uintptr_t(std::strtoull(value.c_str(), nullptr, 10)));
      host = IsWindow(window) ? window : nullptr;
    } else if (key == "say") {
      say_file = value;
    } else if (key == "name") {
      name = value;
    } else if (key == "pictures") {
      picture_folder = value;
    } else if (key == "video") {
      video = uint32_t(std::strtoul(value.c_str(), nullptr, 0));
      set_video = true;
    } else if (key == "pad") {
      for (const std::string &word : Split(value)) {
        setup.Read(word);
      }
    } else if (key == "keys") {
      for (const std::string &word : Split(value)) {
        ReadPress(word);
      }
    }
  }
}

bool crossbar_hosted(void) { return host != nullptr; }

void crossbar_take_window(SDL_Window *window) {
  if (!host) {
    return;
  }
  game = HWND(SDL_GetPointerProperty(SDL_GetWindowProperties(window),
                                     SDL_PROP_WINDOW_WIN32_HWND_POINTER, nullptr));
  SetWindowLongPtrW(game, GWL_STYLE, WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN);
  SetWindowLongPtrW(game, GWL_EXSTYLE, WS_EX_NOPARENTNOTIFY);
  SetParent(game, host);
  xemu_window = WNDPROC(
      SetWindowLongPtrW(game, GWLP_WNDPROC, LONG_PTR(&Window)));
  RECT area = {};
  GetClientRect(host, &area);
  SetWindowPos(game, HWND_TOP, 0, 0, area.right, area.bottom,
               SWP_NOACTIVATE | SWP_FRAMECHANGED);
  SetWindowTextW(game, Wide(name).c_str());
}

void crossbar_say(const char *message) {
  if (say_file.empty()) {
    return;
  }
  if (FILE *file = _wfopen(Wide(say_file).c_str(), L"ab")) {
    std::string line = message;
    std::replace(line.begin(), line.end(), '\n', ' ');
    std::fprintf(file, "%s\n", line.c_str());
    std::fclose(file);
  }
}

void crossbar_error(const char *message) {
  crossbar_say(message);
  if (host && !running) {
    // Nobody could see or answer anything now. Crossbar shows the message.
    std::fprintf(stderr, "%s\n", message);
    std::fflush(nullptr);
    TerminateProcess(GetCurrentProcess(), 1);
  }
}

void crossbar_picture_done(SDL_Window *window) {
  // The rate of the game, not of the window. Crossbar shows the game as soon as
  // there is one.
  static double next = 0.0;
  if (const double now = Seconds(); now >= next && g_nv2a_stats.increment_fps) {
    next = now + 0.5;
    running = true;
    SetWindowTextW(game, Wide(name + " " +
                              std::to_string(g_nv2a_stats.increment_fps) +
                              ".0 FPS").c_str());
  }
  if (picture < 0) {
    return;
  }
  int width = 0, height = 0;
  SDL_GetWindowSizeInPixels(window, &width, &height);
  if (!picture_folder.empty() && width > 0 && height > 0) {
    SavePicture(picture_folder + "/" + std::to_string(picture) + ".bmp", width, height);
  }
  picture = -1;
  if (wanted) {
    Hold(true);
  }
}

void crossbar_change_input(ControllerState *state) {
  if (!host) {
    return;
  }
  if (state->type == INPUT_DEVICE_SDL_KEYBOARD) {
    // Only holds the place of a controller that is not there yet.
    state->buttons = 0;
    std::memset(state->axis, 0, sizeof(state->axis));
  }
  setup.Apply(state);
  state->buttons &= ~CONTROLLER_BUTTON_GUIDE;  // opens the Guide of Crossbar
  if (state->bound == 0) {
    AddPresses(state);
  }
}

uint16_t crossbar_rumble(uint16_t strength) {
  return held ? 0 : host ? setup.Rumble(strength) : strength;
}

void crossbar_console_settings(const char *eeprom_path) {
  if (!host || !set_video) {
    return;
  }
  // The part for the player: a checksum at 0x60 of the 0x5C bytes behind it,
  // with the video settings at 0x94.
  const HANDLE file = CreateFileW(Wide(eeprom_path).c_str(), GENERIC_READ | GENERIC_WRITE,
                                  0, nullptr, OPEN_EXISTING, 0, nullptr);
  if (file == INVALID_HANDLE_VALUE) {
    return;
  }
  uint32_t all[64] = {};
  DWORD size = 0;
  if (ReadFile(file, all, sizeof(all), &size, nullptr) && size == sizeof(all) &&
      all[0x94 / 4] != video) {
    all[0x94 / 4] = video;
    uint32_t high = 0, low = 0;
    for (size_t i = 0x64 / 4; i < 0xC0 / 4; ++i) {
      const uint64_t sum = (uint64_t(high) << 32) | low;
      high = uint32_t((sum + all[i]) >> 32);
      low += all[i];
    }
    all[0x60 / 4] = ~(high + low);
    SetFilePointer(file, 0, nullptr, FILE_BEGIN);
    WriteFile(file, all, sizeof(all), &size, nullptr);
  }
  CloseHandle(file);
}
