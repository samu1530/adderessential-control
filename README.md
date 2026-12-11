# Adder Control

A small, unofficial settings app for the wired **Razer DeathAdder Essential**,
written in Rust, to use in place of Razer Synapse. Not made or endorsed by Razer.

## What it does

- **Performance:** five DPI stages (200 to 6400) with an on/off switch, polling
  rate (125, 500, 1000 Hz), and a link to Windows Mouse Properties.
- **Lighting:** brightness and on/off, Static or Breathing, and switching the
  lights off when the display turns off or after 1 to 15 idle minutes.
- **Auto-Dim Schedule:** on the Lighting tab. Pick when day and night start and
  a brightness for each (0 is off). While on, it replaces the brightness slider.
  Turning lighting off, the idle timer and the display-off switch still apply.
  Each profile has its own schedule.
- **Profiles:** add, rename, duplicate and delete.
- **Tray:** minimizing or closing the window leaves an icon by the clock. Click
  it to open the window. Right-click it to swap profiles, pick a DPI stage, turn
  the stages on or off, turn off lighting, or quit.

Button remapping is not included.

## Build it on your Windows PC

1. Install Rust from <https://rustup.rs>. When it offers to install the
   Visual Studio C++ build tools, accept. If you already have Rust, run
   `rustup update` first (version 1.95 or newer is needed).
2. Unzip this folder to the place where you want to keep the app, then
   double-click `build.bat`. The first build downloads libraries and takes
   several minutes.
3. Run `adder-control.exe`, which now sits in the folder.

If the build fails, copy the error text and send it back.

## First run

1. **Quit Razer Synapse first**, from its tray icon. Two programs setting the
   same mouse will undo each other.
2. Start `adder-control.exe`. It applies its own settings to the mouse. The
   starting values are the ones from your Synapse screens.
3. Change the polling rate, a DPI value and the brightness, and check that the
   mouse follows.
4. When it works, tick **Start with Windows**. The mouse does not keep these
   settings by itself, so the app has to set them after a restart.
5. Stop Synapse from starting with Windows (Task Manager, Startup apps), or
   uninstall it, to get the memory back.

The tray icon belongs to a small helper that keeps your settings applied and
runs the schedule. **Quit** in its menu stops it. Windows may tuck the icon
under the ^ arrow; drag it out to keep it in view.

If you move the folder later, untick **Start with Windows** and tick it again.

`adder-control.exe --demo` opens the window with a pretend mouse.

## What has and has not been tested

The commands sent to the mouse come from the
[OpenRazer](https://github.com/openrazer/openrazer) Linux driver. The screens
and the logic were tested on Linux with a pretend mouse. The Windows-only code
(tray icon and menu, minimizing to the tray, clock, idle and display detection,
startup) has been checked by the
compiler only.

**It has never talked to a real mouse, and it has not been built or run on
Windows.**

Supported USB IDs (all `1532:`): `006E`, `0071`, `0098`. On `0098` (2021) only
the logo lights up.

Settings are stored in `%APPDATA%\adder-control\`.

## Fonts

Roboto and Montserrat are included under their own licences, in `assets/`.
