FOURTRIS for Linux (64-bit, x86_64)
===================================

Up to four players side by side on one screen. Unpack the folder anywhere (tar xzf fourtris-linux.tar.gz) and run ./fourtris from it (or double-click it).
Keep libSDL3.so.0 next to fourtris. Needs glibc 2.34 or newer: Ubuntu 22.04+, Debian 12+, Fedora, SteamOS, Arch, ...
On a Steam Deck: add fourtris to Steam as a non-Steam game to play it in Game Mode.

Controllers: Xbox, PlayStation (3/4/5), Switch Pro / Joy-Cons, Steam, 8BitDo and most other pads. Press A (PlayStation:
  the cross) to join. Each player's card shows their controller and its button names.
  A accept / rotate clockwise, B cancel / rotate the other way, Y change colour, X auto-drop on/off,
  D-pad or left stick move, Down soft drop, Up or the triggers drop (when auto-drop is on), Start pause / player
  options, Select rolls through the modes in the lobby (each win rule and timed length is its own step), Select+Start quits.
  A pad the game does not know: buttons 1-8 = A B X Y LB RB Select Start. Better: put its line from
  https://github.com/mdqinc/SDL_GameControllerDB (gamecontrollerdb.txt) next to fourtris (or ~/.config/fourtris).
Keyboard (standard keys):
  Left/Right move, Down soft drop, Up or X rotate clockwise, Z or Ctrl rotate the other way,
  Space drop (tap: to the floor, hold: fast), C or Shift change colour, V auto-drop on/off,
  Enter join / ready / accept, Esc back (pause in game, quit on the title screen), P or F1 pause / player options,
  Tab change mode (and win rule / timed length), F11 or Alt+Enter full screen / window.
  A second keyboard player: W A S D (W = drop), E / Q rotate, R colour, F auto-drop, G pause, T mode.

Options: ./fourtris --windowed   (play in a window instead of full screen)
Settings and scores are saved in ~/.config/fourtris.
Music: three Fourtris chiptunes come in the music folder. Add your own MP3s to ~/.config/fourtris/music, or from
a phone: the title screen QR opens a page (same Wi-Fi) to send songs and pictures. Options > MUSIC: OFF, RANDOM or
one song. Pictures become 16-bit player icons; Options > EMOJI and MY COLORS add icons and colours.
Google sign-in is not set up in this build; pick an icon in the lobby (Start -> ICON) to keep your scores.
