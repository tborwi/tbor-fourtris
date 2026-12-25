//! Minimal hand-written SDL3 bindings: only what Fourtris uses. Layouts and values checked against the SDL 3.4
//! headers (/usr/include/SDL3) on 2026-12-22. No crates, so the game builds offline with plain cargo.
#![allow(non_snake_case, dead_code)]
use std::ffi::{c_char, c_int, c_void};

#[repr(C)]
pub struct Window {
    _p: [u8; 0],
}
#[repr(C)]
pub struct Renderer {
    _p: [u8; 0],
}
#[repr(C)]
pub struct Gamepad {
    _p: [u8; 0],
}
#[repr(C)]
pub struct AudioStream {
    _p: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[repr(C)]
pub struct AudioSpec {
    pub format: u32,
    pub channels: c_int,
    pub freq: c_int,
}

#[repr(C)]
pub struct DisplayMode {
    pub display_id: u32,
    pub format: u32,
    pub w: c_int,
    pub h: c_int,
    pub pixel_density: f32,
    pub refresh_rate: f32,
    pub refresh_num: c_int,
    pub refresh_den: c_int,
    pub internal: *mut c_void,
}

/// SDL_Event is a 128-byte union; we read the few fields we need by offset (see accessors).
#[repr(C, align(8))]
pub struct Event {
    pub data: [u8; 128],
}

impl Event {
    pub fn new() -> Self {
        Event { data: [0; 128] }
    }
    fn u32_at(&self, o: usize) -> u32 {
        u32::from_ne_bytes([self.data[o], self.data[o + 1], self.data[o + 2], self.data[o + 3]])
    }
    pub fn kind(&self) -> u32 {
        self.u32_at(0)
    }
    /// SDL_KeyboardEvent: scancode @24 (i32), down @36, repeat @37
    pub fn key_scancode(&self) -> u32 {
        self.u32_at(24)
    }
    pub fn key_down(&self) -> bool {
        self.data[36] != 0
    }
    pub fn key_repeat(&self) -> bool {
        self.data[37] != 0
    }
    /// Gamepad device/button/axis events: which @16 (SDL_JoystickID)
    pub fn pad_which(&self) -> u32 {
        self.u32_at(16)
    }
    /// SDL_GamepadButtonEvent: button @20, down @21
    pub fn pad_button(&self) -> u8 {
        self.data[20]
    }
    pub fn pad_down(&self) -> bool {
        self.data[21] != 0
    }
    /// SDL_GamepadAxisEvent: axis @20, value @24 (i16)
    pub fn pad_axis(&self) -> u8 {
        self.data[20]
    }
    pub fn pad_axis_value(&self) -> i16 {
        i16::from_ne_bytes([self.data[24], self.data[25]])
    }
    /// SDL_KeyboardEvent: mod @32 (u16, SDL_KMOD_*)
    pub fn key_mod(&self) -> u16 {
        u16::from_ne_bytes([self.data[32], self.data[33]])
    }
    /// SDL_JoyHatEvent: hat @20, value @21 (SDL_HAT_* bits). Joystick button/axis events share the gamepad layout.
    pub fn hat_value(&self) -> u8 {
        self.data[21]
    }
}

pub const INIT_AUDIO: u32 = 0x10;
pub const INIT_VIDEO: u32 = 0x20;
pub const INIT_GAMEPAD: u32 = 0x2000;

pub const WINDOW_FULLSCREEN: u64 = 0x1;
pub const WINDOW_RESIZABLE: u64 = 0x20;

pub const LOGICAL_PRESENTATION_INTEGER_SCALE: c_int = 4;

pub const AUDIO_F32: u32 = 0x8120;
pub const AUDIO_S16: u32 = 0x8010; // S16LE
pub const AUDIO_DEVICE_DEFAULT_PLAYBACK: u32 = 0xFFFF_FFFF;

pub const EVENT_QUIT: u32 = 0x100;
pub const EVENT_KEY_DOWN: u32 = 0x300;
pub const EVENT_KEY_UP: u32 = 0x301;
pub const EVENT_GAMEPAD_AXIS_MOTION: u32 = 0x650;
pub const EVENT_GAMEPAD_BUTTON_DOWN: u32 = 0x651;
pub const EVENT_GAMEPAD_BUTTON_UP: u32 = 0x652;
pub const EVENT_GAMEPAD_ADDED: u32 = 0x653;
pub const EVENT_GAMEPAD_REMOVED: u32 = 0x654;
// raw joysticks (only used for devices SDL has no gamepad mapping for)
pub const EVENT_JOYSTICK_AXIS_MOTION: u32 = 0x600;
pub const EVENT_JOYSTICK_HAT_MOTION: u32 = 0x602;
pub const EVENT_JOYSTICK_BUTTON_DOWN: u32 = 0x603;
pub const EVENT_JOYSTICK_BUTTON_UP: u32 = 0x604;
pub const EVENT_JOYSTICK_ADDED: u32 = 0x605;
pub const EVENT_JOYSTICK_REMOVED: u32 = 0x606;
pub const HAT_UP: u8 = 1;
pub const HAT_RIGHT: u8 = 2;
pub const HAT_DOWN: u8 = 4;
pub const HAT_LEFT: u8 = 8;
pub const KMOD_ALT: u16 = 0x0300;

// SDL_GamepadType
pub const PAD_XBOX360: c_int = 2;
pub const PAD_XBOXONE: c_int = 3;
pub const PAD_PS3: c_int = 4;
pub const PAD_PS4: c_int = 5;
pub const PAD_PS5: c_int = 6;
pub const PAD_SWITCH_PRO: c_int = 7;
pub const PAD_JOYCON_LEFT: c_int = 8;
pub const PAD_JOYCON_PAIR: c_int = 10;
pub const PAD_GAMECUBE: c_int = 11;
pub const PAD_STEAM: c_int = 12;

// SDL_GamepadButton (positional)
pub const BTN_SOUTH: u8 = 0;
pub const BTN_EAST: u8 = 1;
pub const BTN_WEST: u8 = 2;
pub const BTN_NORTH: u8 = 3;
// SDL_GamepadButtonLabel: what is printed on a face button
pub const LABEL_A: c_int = 1;
pub const LABEL_B: c_int = 2;
pub const LABEL_X: c_int = 3;
pub const LABEL_Y: c_int = 4;
pub const LABEL_CROSS: c_int = 5;
pub const LABEL_CIRCLE: c_int = 6;
pub const LABEL_SQUARE: c_int = 7;
pub const LABEL_TRIANGLE: c_int = 8;
pub const BTN_BACK: u8 = 4;
pub const BTN_GUIDE: u8 = 5;
pub const BTN_START: u8 = 6;
pub const BTN_LSHOULDER: u8 = 9;
pub const BTN_RSHOULDER: u8 = 10;
pub const BTN_DPAD_UP: u8 = 11;
pub const BTN_DPAD_DOWN: u8 = 12;
pub const BTN_DPAD_LEFT: u8 = 13;
pub const BTN_DPAD_RIGHT: u8 = 14;

pub const AXIS_LEFTX: u8 = 0;
pub const AXIS_LEFTY: u8 = 1;
pub const AXIS_LEFT_TRIGGER: u8 = 4;
pub const AXIS_RIGHT_TRIGGER: u8 = 5;

// SDL_Scancode
pub const SC_A: u32 = 4;
pub const SC_D: u32 = 7;
pub const SC_E: u32 = 8;
pub const SC_Q: u32 = 20;
pub const SC_S: u32 = 22;
pub const SC_W: u32 = 26;
pub const SC_X: u32 = 27;
pub const SC_Z: u32 = 29;
pub const SC_C: u32 = 6;
pub const SC_V: u32 = 25;
pub const SC_F: u32 = 9;
pub const SC_R: u32 = 21;
pub const SC_RETURN: u32 = 40;
pub const SC_ESCAPE: u32 = 41;
pub const SC_BACKSPACE: u32 = 42;
pub const SC_TAB: u32 = 43;
pub const SC_SPACE: u32 = 44;
pub const SC_COMMA: u32 = 54;
pub const SC_PERIOD: u32 = 55;
pub const SC_1: u32 = 30;
pub const SC_2: u32 = 31;
pub const SC_F11: u32 = 68;
pub const SC_RIGHT: u32 = 79;
pub const SC_LEFT: u32 = 80;
pub const SC_DOWN: u32 = 81;
pub const SC_UP: u32 = 82;
pub const SC_LSHIFT: u32 = 225;
pub const SC_RSHIFT: u32 = 229;
pub const SC_G: u32 = 10;
pub const SC_P: u32 = 19;
pub const SC_T: u32 = 23;
pub const SC_F1: u32 = 58;
pub const SC_PAGEUP: u32 = 75;
pub const SC_PAGEDOWN: u32 = 78;
pub const SC_KP_ENTER: u32 = 88;
pub const SC_LCTRL: u32 = 224;
pub const SC_RCTRL: u32 = 228;

#[link(name = "SDL3")]
extern "C" {
    pub fn SDL_Init(flags: u32) -> bool;
    pub fn SDL_Quit();
    pub fn SDL_SetHint(name: *const c_char, value: *const c_char) -> bool;
    pub fn SDL_GetError() -> *const c_char;
    pub fn SDL_CreateWindow(title: *const c_char, w: c_int, h: c_int, flags: u64) -> *mut Window;
    pub fn SDL_DestroyWindow(w: *mut Window);
    pub fn SDL_SetWindowFullscreen(w: *mut Window, fullscreen: bool) -> bool;
    pub fn SDL_RaiseWindow(w: *mut Window) -> bool;
    pub fn SDL_GetDisplayForWindow(w: *mut Window) -> u32;
    pub fn SDL_GetCurrentDisplayMode(id: u32) -> *const DisplayMode;
    pub fn SDL_HideCursor() -> bool;
    pub fn SDL_CreateRenderer(w: *mut Window, name: *const c_char) -> *mut Renderer;
    pub fn SDL_DestroyRenderer(r: *mut Renderer);
    pub fn SDL_SetRenderVSync(r: *mut Renderer, vsync: c_int) -> bool;
    pub fn SDL_SetRenderLogicalPresentation(r: *mut Renderer, w: c_int, h: c_int, mode: c_int) -> bool;
    pub fn SDL_SetRenderDrawColor(r: *mut Renderer, red: u8, g: u8, b: u8, a: u8) -> bool;
    pub fn SDL_RenderClear(r: *mut Renderer) -> bool;
    pub fn SDL_RenderFillRect(r: *mut Renderer, rect: *const FRect) -> bool;
    pub fn SDL_RenderPresent(r: *mut Renderer) -> bool;
    pub fn SDL_RenderReadPixels(r: *mut Renderer, rect: *const c_void) -> *mut c_void;
    pub fn SDL_SaveBMP(surface: *mut c_void, file: *const c_char) -> bool;
    pub fn SDL_DestroySurface(surface: *mut c_void);
    pub fn SDL_PollEvent(e: *mut Event) -> bool;
    pub fn SDL_OpenGamepad(id: u32) -> *mut Gamepad;
    pub fn SDL_CloseGamepad(g: *mut Gamepad);
    pub fn SDL_IsGamepad(id: u32) -> bool;
    pub fn SDL_GetGamepadType(g: *mut Gamepad) -> c_int;
    pub fn SDL_OpenJoystick(id: u32) -> *mut c_void;
    pub fn SDL_CloseJoystick(j: *mut c_void);
    pub fn SDL_RumbleJoystick(j: *mut c_void, low: u16, high: u16, ms: u32) -> bool;
    pub fn SDL_GetWindowFlags(w: *mut Window) -> u64;
    pub fn SDL_ShowCursor() -> bool;
    pub fn SDL_GetGamepadButtonLabel(g: *mut Gamepad, button: c_int) -> c_int;
    pub fn SDL_RumbleGamepad(g: *mut Gamepad, low: u16, high: u16, ms: u32) -> bool;
    pub fn SDL_GetTicksNS() -> u64;
    pub fn SDL_DelayNS(ns: u64);
    pub fn SDL_OpenAudioDeviceStream(
        devid: u32,
        spec: *const AudioSpec,
        callback: *const c_void,
        userdata: *mut c_void,
    ) -> *mut AudioStream;
    pub fn SDL_ResumeAudioStreamDevice(s: *mut AudioStream) -> bool;
    pub fn SDL_PutAudioStreamData(s: *mut AudioStream, buf: *const c_void, len: c_int) -> bool;
    pub fn SDL_GetAudioStreamQueued(s: *mut AudioStream) -> c_int;
    pub fn SDL_PauseAudioStreamDevice(s: *mut AudioStream) -> bool;
    pub fn SDL_ClearAudioStream(s: *mut AudioStream) -> bool;
    pub fn SDL_SetAudioStreamFormat(s: *mut AudioStream, src: *const AudioSpec, dst: *const AudioSpec) -> bool;
}

pub fn error() -> String {
    unsafe {
        let p = SDL_GetError();
        if p.is_null() {
            return String::new();
        }
        std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}
