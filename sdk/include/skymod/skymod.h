/*
 * skymod: the interface between a mod and the loader.
 *
 * A mod is a shared library that exports skymod_entry(). It is plain C so that
 * mods can be written in C++, Rust, or anything else that can export a C
 * function.
 *
 * Compatibility: structs only ever grow at the end. Both sides state the size
 * they were built with, so old mods keep working in new loaders. Check
 * `struct_size` with SKYMOD_HAS before calling a function added after version 1.
 */
#ifndef SKYMOD_SKYMOD_H
#define SKYMOD_SKYMOD_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define SKYMOD_ABI_VERSION 1u
#define SKYMOD_EXPORT __attribute__((visibility("default")))
#define SKYMOD_HAS(host, field) \
    ((host)->struct_size >= offsetof(skymod_host, field) + sizeof((host)->field))

/* The loader's record of your mod. Pass it back unchanged. */
typedef struct skymod_self skymod_self;

typedef enum skymod_status {
    SKYMOD_OK = 0,
    SKYMOD_INVALID_ARGUMENT = 1,
    SKYMOD_NOT_FOUND = 2,
    SKYMOD_AMBIGUOUS = 3, /* more than one place matched, so none was chosen */
    SKYMOD_FAILED = 4
} skymod_status;

typedef enum skymod_log_level { SKYMOD_LOG_INFO = 0, SKYMOD_LOG_WARNING = 1, SKYMOD_LOG_ERROR = 2 } skymod_log_level;

/*
 * A function in the game, described so it can be found again after an update.
 *
 * Give a symbol, a pattern, or both. The symbol is tried first. Once a target
 * has been found, the loader remembers what the function looks like, and if an
 * update breaks the symbol or pattern it searches for that instead.
 */
typedef struct skymod_target {
    uint32_t struct_size;
    const char* name;       /* unique within your mod; shown to the user */
    const char* library;    /* NULL for the game's main library */
    const char* symbol;     /* or NULL */
    const char* pattern;    /* arm64 code such as "FD 7B ?? A9 ...", or NULL */
    int32_t pattern_offset; /* bytes from the start of the match to the function */
} skymod_target;

/*
 * How the user has turned a 3D view (see view3d). Keep one for as long as the
 * view is shown, starting from zeros.
 */
typedef struct skymod_view {
    float yaw;      /* radians around the up axis: dragging sideways */
    float pitch;    /* radians up (positive) or down: dragging up and down, within 1.4 */
    float zoom;     /* how close: 1 as you frame it, from 0.4 to 3; 0 counts as 1 */
    float spin;     /* radians a second left from a flick, slowing down; 0 stops it */
    int32_t width;  /* the size in pixels to render the next picture at */
    int32_t height;
    uint32_t revision; /* yours: add one each time you render a new picture, so it is shown */
} skymod_view;

/*
 * How your windows look, for a settings page of your own (see set_window_look).
 * Each is a multiple of what the user chose for the whole menu; 0 counts as 1.
 */
typedef struct skymod_window_look {
    float text;    /* text and controls, from 0.7 to 1.8 */
    float size;    /* how much a window shows at once, from 0.7 to 1.6 */
    float opacity; /* the glass behind it, from 0.1 (see-through) to 1 */
} skymod_window_look;

/*
 * Where a figure stands on the screen (see figure). Keep one for as long as it
 * is shown, and save it if it is to be there again: start from zeros.
 */
typedef struct skymod_place {
    float x;    /* the middle of its feet, in shares of the screen: 0 is the left edge, 1 the right */
    float y;    /* and 0 is the top, 1 the bottom; both 0 puts it at the left side */
    float size; /* its height as a share of the screen's, from 0.15 to 1.5; 0 counts as 0.6 */
    bool let_touches_through; /* it can be looked at, but not turned or moved */
} skymod_place;

/* `text` is what a script printed and returned, or what went wrong. It is gone
 * when this returns. */
typedef void (*skymod_lua_done)(void* context, bool ok, const char* text);

/* A style for the whole picture of the game, such as oil paint or an old TV. */
typedef struct skymod_screen_style {
    const char* name;
    const char* group;       /* such as "Painted" or "Retro", for keeping similar ones together */
    const char* description;
    uint32_t color;          /* 0xRRGGBB that stands for it, for a tile of colour */
} skymod_screen_style;

/*
 * The parts of Dear ImGui's look that push_style_color can change. They are ImGui's
 * ImGuiCol_ colours under names of their own, which keep their numbers when ImGui's change.
 */
typedef enum skymod_style_color {
    SKYMOD_COLOR_TEXT = 0,
    SKYMOD_COLOR_TEXT_DISABLED = 1,
    SKYMOD_COLOR_WINDOW_BG = 2,
    SKYMOD_COLOR_CHILD_BG = 3,
    SKYMOD_COLOR_POPUP_BG = 4,
    SKYMOD_COLOR_BORDER = 5,
    SKYMOD_COLOR_BORDER_SHADOW = 6,
    SKYMOD_COLOR_FRAME_BG = 7,
    SKYMOD_COLOR_FRAME_BG_HOVERED = 8,
    SKYMOD_COLOR_FRAME_BG_ACTIVE = 9,
    SKYMOD_COLOR_TITLE_BG = 10,
    SKYMOD_COLOR_TITLE_BG_ACTIVE = 11,
    SKYMOD_COLOR_TITLE_BG_COLLAPSED = 12,
    SKYMOD_COLOR_MENU_BAR_BG = 13,
    SKYMOD_COLOR_SCROLLBAR_BG = 14,
    SKYMOD_COLOR_SCROLLBAR_GRAB = 15,
    SKYMOD_COLOR_SCROLLBAR_GRAB_HOVERED = 16,
    SKYMOD_COLOR_SCROLLBAR_GRAB_ACTIVE = 17,
    SKYMOD_COLOR_CHECK_MARK = 18,
    SKYMOD_COLOR_SLIDER_GRAB = 19,
    SKYMOD_COLOR_SLIDER_GRAB_ACTIVE = 20,
    SKYMOD_COLOR_BUTTON = 21,
    SKYMOD_COLOR_BUTTON_HOVERED = 22,
    SKYMOD_COLOR_BUTTON_ACTIVE = 23,
    SKYMOD_COLOR_HEADER = 24,
    SKYMOD_COLOR_HEADER_HOVERED = 25,
    SKYMOD_COLOR_HEADER_ACTIVE = 26,
    SKYMOD_COLOR_SEPARATOR = 27,
    SKYMOD_COLOR_SEPARATOR_HOVERED = 28,
    SKYMOD_COLOR_SEPARATOR_ACTIVE = 29,
    SKYMOD_COLOR_RESIZE_GRIP = 30,
    SKYMOD_COLOR_RESIZE_GRIP_HOVERED = 31,
    SKYMOD_COLOR_RESIZE_GRIP_ACTIVE = 32,
    SKYMOD_COLOR_INPUT_TEXT_CURSOR = 33,
    SKYMOD_COLOR_TAB_HOVERED = 34,
    SKYMOD_COLOR_TAB = 35,
    SKYMOD_COLOR_TAB_SELECTED = 36,
    SKYMOD_COLOR_TAB_SELECTED_OVERLINE = 37,
    SKYMOD_COLOR_TAB_DIMMED = 38,
    SKYMOD_COLOR_TAB_DIMMED_SELECTED = 39,
    SKYMOD_COLOR_TAB_DIMMED_SELECTED_OVERLINE = 40,
    SKYMOD_COLOR_PLOT_LINES = 41,
    SKYMOD_COLOR_PLOT_LINES_HOVERED = 42,
    SKYMOD_COLOR_PLOT_HISTOGRAM = 43,
    SKYMOD_COLOR_PLOT_HISTOGRAM_HOVERED = 44,
    SKYMOD_COLOR_TABLE_HEADER_BG = 45,
    SKYMOD_COLOR_TABLE_BORDER_STRONG = 46,
    SKYMOD_COLOR_TABLE_BORDER_LIGHT = 47,
    SKYMOD_COLOR_TABLE_ROW_BG = 48,
    SKYMOD_COLOR_TABLE_ROW_BG_ALT = 49,
    SKYMOD_COLOR_TEXT_LINK = 50,
    SKYMOD_COLOR_TEXT_SELECTED_BG = 51,
    SKYMOD_COLOR_TREE_LINES = 52,
    SKYMOD_COLOR_DRAG_DROP_TARGET = 53,
    SKYMOD_COLOR_DRAG_DROP_TARGET_BG = 54,
    SKYMOD_COLOR_UNSAVED_MARKER = 55,
    SKYMOD_COLOR_NAV_CURSOR = 56,
    SKYMOD_COLOR_NAV_WINDOWING_HIGHLIGHT = 57,
    SKYMOD_COLOR_NAV_WINDOWING_DIM_BG = 58,
    SKYMOD_COLOR_MODAL_WINDOW_DIM_BG = 59,
    SKYMOD_COLOR_COUNT = 60 /* not a colour: how many there are */
} skymod_style_color;

/*
 * The sizes that push_style_var can change, ImGui's ImGuiStyleVar_ under names of their
 * own. Lengths are in dp, as everything else here: the loader makes them as large as
 * the screen and the size the user chose need. Those marked x, y take both values; the
 * rest take only the first.
 */
typedef enum skymod_style_var {
    SKYMOD_STYLE_ALPHA = 0, /* fraction, 0 to 1 */
    SKYMOD_STYLE_DISABLED_ALPHA = 1, /* fraction, 0 to 1 */
    SKYMOD_STYLE_WINDOW_PADDING = 2, /* x, y */
    SKYMOD_STYLE_WINDOW_ROUNDING = 3,
    SKYMOD_STYLE_WINDOW_BORDER_SIZE = 4,
    SKYMOD_STYLE_WINDOW_MIN_SIZE = 5, /* x, y */
    SKYMOD_STYLE_WINDOW_TITLE_ALIGN = 6, /* x, y fractions */
    SKYMOD_STYLE_CHILD_ROUNDING = 7,
    SKYMOD_STYLE_CHILD_BORDER_SIZE = 8,
    SKYMOD_STYLE_POPUP_ROUNDING = 9,
    SKYMOD_STYLE_POPUP_BORDER_SIZE = 10,
    SKYMOD_STYLE_FRAME_PADDING = 11, /* x, y */
    SKYMOD_STYLE_FRAME_ROUNDING = 12,
    SKYMOD_STYLE_FRAME_BORDER_SIZE = 13,
    SKYMOD_STYLE_ITEM_SPACING = 14, /* x, y */
    SKYMOD_STYLE_ITEM_INNER_SPACING = 15, /* x, y */
    SKYMOD_STYLE_INDENT_SPACING = 16,
    SKYMOD_STYLE_CELL_PADDING = 17, /* x, y */
    SKYMOD_STYLE_SCROLLBAR_SIZE = 18,
    SKYMOD_STYLE_SCROLLBAR_ROUNDING = 19,
    SKYMOD_STYLE_SCROLLBAR_PADDING = 20,
    SKYMOD_STYLE_GRAB_MIN_SIZE = 21,
    SKYMOD_STYLE_GRAB_ROUNDING = 22,
    SKYMOD_STYLE_IMAGE_BORDER_SIZE = 23,
    SKYMOD_STYLE_TAB_ROUNDING = 24,
    SKYMOD_STYLE_TAB_BORDER_SIZE = 25,
    SKYMOD_STYLE_TAB_MIN_WIDTH_BASE = 26,
    SKYMOD_STYLE_TAB_MIN_WIDTH_SHRINK = 27,
    SKYMOD_STYLE_TAB_BAR_BORDER_SIZE = 28,
    SKYMOD_STYLE_TAB_BAR_OVERLINE_SIZE = 29,
    SKYMOD_STYLE_TABLE_ANGLED_HEADERS_ANGLE = 30, /* radians */
    SKYMOD_STYLE_TABLE_ANGLED_HEADERS_TEXT_ALIGN = 31, /* x, y fractions */
    SKYMOD_STYLE_TREE_LINES_SIZE = 32,
    SKYMOD_STYLE_TREE_LINES_ROUNDING = 33,
    SKYMOD_STYLE_BUTTON_TEXT_ALIGN = 34, /* x, y fractions */
    SKYMOD_STYLE_SELECTABLE_TEXT_ALIGN = 35, /* x, y fractions */
    SKYMOD_STYLE_SEPARATOR_TEXT_BORDER_SIZE = 36,
    SKYMOD_STYLE_SEPARATOR_TEXT_ALIGN = 37, /* x, y fractions */
    SKYMOD_STYLE_SEPARATOR_TEXT_PADDING = 38, /* x, y */
    SKYMOD_STYLE_COUNT = 39 /* not a size: how many there are */
} skymod_style_var;

typedef struct skymod_host {
    uint32_t struct_size;
    uint32_t abi_version;

    /* Folders. Files in data_dir are kept when your mod is updated. */
    const char* (*data_dir)(const skymod_self* self);
    const char* (*package_dir)(const skymod_self* self);
    const char* (*game_version)(const skymod_self* self);

    void (*log)(const skymod_self* self, skymod_log_level level, const char* message);
    /* Why the last call that returned a status failed. Never NULL. */
    const char* (*last_error)(const skymod_self* self);
    /* Gives up. Your mod is turned off when the current callback returns, and
     * the user sees the reason. Returns SKYMOD_FAILED, so that load can end
     * with `return host->fail(self, "why");`. Call it from load, draw or
     * enabled_changed only. */
    skymod_status (*fail)(skymod_self* self, const char* reason);

    /*
     * Changing the game. Call these from load or draw only. Several mods may hook the same function; `original`
     * calls the next one. Hooks and patches belong to your mod: the loader
     * removes them when the user turns it off and restores them when it is
     * turned back on, so `original` must always be called through the pointer
     * written here.
     *
     * Two mods cannot patch the same bytes, or patch what the other hooked: the
     * second one is refused. A patch of one aligned instruction is safe while
     * the game runs that code. Use longer patches only where it cannot be.
     */
    skymod_status (*find)(skymod_self* self, const skymod_target* target, void** address);
    skymod_status (*hook)(skymod_self* self, void* target, void* detour, void** original);
    skymod_status (*unhook)(skymod_self* self, void* target, void* detour);
    skymod_status (*patch)(skymod_self* self, void* address, const void* bytes, size_t size);

    /*
     * In-game window. Call these only from your draw callback. Always call
     * window_end, even when window_begin returns false.
     */
    bool (*window_begin)(const char* title);
    void (*window_end)(void);
    void (*text)(const char* text);
    void (*separator)(void);
    void (*same_line)(void);
    bool (*button)(const char* label);
    bool (*checkbox)(const char* label, bool* value);
    bool (*slider_float)(const char* label, float* value, float minimum, float maximum);
    bool (*slider_int)(const char* label, int32_t* value, int32_t minimum, int32_t maximum);
    bool (*choice)(const char* label, int32_t* index, const char* const* options, int32_t count);
    bool (*text_field)(const char* label, char* buffer, size_t capacity);
    /* PNG, JPEG or WebP, and its size in pixels of the screen. Loaded once, then
     * kept. Returns whether it could be shown. */
    bool (*image)(const char* path, float width, float height);

    /* Playing, from any thread. Button codes are Android key codes, such as 96 for gamepad A. */
    void (*press_button)(int32_t key_code);
    /* Moves the camera closer, or further away when negative. */
    void (*scroll_camera)(float amount);
    /* Back to normal when your mod is turned off. Set it again in enabled_changed. */
    void (*set_look)(float speed, bool invert_vertical);

    /* Added later than the rest of version 1: check with SKYMOD_HAS. */

    /*
     * Runs a script in the game's own Lua, as soon as the game has finished
     * something there. From any thread, and it does not wait. An expression
     * gives its value without `return`.
     *
     * `done` may be NULL. It is called once, on a thread of the game, so it has
     * to be quick. If the script cannot run at all it is called before this
     * returns, and if the game never uses Lua again, not at all.
     */
    void (*run_lua)(const skymod_self* self, const char* script, skymod_lua_done done, void* context);

    /*
     * A floating button that the user can drag anywhere, and that stays where
     * it was put. A tap shows or hides your windows, just like the tick in the
     * menu. Call it once in every draw, outside of your windows.
     *
     * `picture` is a PNG, JPEG or WebP file, shown as a circle. NULL is the
     * winged orb of the app. Returns whether it was tapped.
     */
    bool (*orb)(const char* picture);
    /* Pages of a window. Returns whether `index` changed. */
    bool (*tabs)(int32_t* index, const char* const* names, int32_t count);
    /* A tile with a tick, like those of the menu. Tiles that follow each other
     * are placed two in a row. `help` may be NULL, and is shown behind a (?).
     * Returns whether `value` changed. */
    bool (*toggle)(const char* label, const char* help, bool* value);
    /* Whether the finger just left the last slider or text field after changing
     * it. For work that is too slow for every step of a drag. */
    bool (*edited)(void);
    /* Greys out the controls that follow, until it is called with false. They
     * cannot be used. A window starts and ends with it off. */
    void (*set_disabled)(bool disabled);
    /* `text` in a colour of your own, 0xRRGGBB. */
    void (*text_colored)(const char* text, uint32_t color);

    /* Added in version 0.2 of the app: check with SKYMOD_HAS. Call the controls
     * from your draw callback only, inside a window. */

    /* A heading for the controls that follow, with room above it. */
    void (*section)(const char* title);
    /* One of several, as pills that wrap onto more rows. `label` may be NULL.
     * Returns whether `index` changed. */
    bool (*pills)(const char* label, int32_t* index, const char* const* options, int32_t count);
    /* One of several, as tiles of colour with the name in each. `colors` are
     * 0xRRGGBB. Returns whether `index` changed. */
    bool (*swatches)(const char* label, int32_t* index, const char* const* names, const uint32_t* colors, int32_t count);
    /* A wide, lit button for the main thing a page does. */
    bool (*action)(const char* label);
    /*
     * Covers the whole screen with the night sky and the winged orb, above the
     * game and every window, for as long as you call it in each draw. Touches
     * still go through. `amount` from 0 (not there) to 1 (nothing else to see)
     * is yours to move, so that it fades. `title` and `subtitle` may be NULL.
     */
    void (*veil)(float amount, const char* title, const char* subtitle);
    /*
     * The loader's styles for the whole picture. Sets `styles` and returns how
     * many there are. Zero when the game draws in a way they cannot work with,
     * or started before they could be set up.
     */
    int32_t (*screen_styles)(const skymod_screen_style** styles);
    /*
     * Shows style `index` at `strength` from 0 to 1, or none when `index` is
     * negative. One mod at a time: the last one to call it wins. It goes back to
     * none when your mod is turned off. From load, draw or enabled_changed.
     */
    skymod_status (*set_screen_style)(skymod_self* self, int32_t index, float strength);
    /*
     * Pages down the left of the window, each a name with an icon above it, and
     * the chosen page beside them: calls `page` with `context` to draw it.
     * `icons` may be NULL. The loader knows sparkle, cloud, person, wing, voice,
     * eye, compass, sun, moon, flame, music, heart, gear, wind, bolt, ghost,
     * camera, mountain and palette; others show their first letter.
     * Returns whether `index` changed.
     */
    bool (*rail)(int32_t* index, const char* const* names, const char* const* icons, int32_t count, void (*page)(void* context),
                 void* context);
    /*
     * Switches as tiles of light, three in a row; `on` has `count` entries.
     * `icons`, `colors` (0xRRGGBB) and `helps` may be NULL. The help of the tile
     * touched last is shown below them. Returns which tile the user switched, or -1.
     */
    int32_t (*tiles)(const char* label, bool* on, const char* const* names, const char* const* icons, const uint32_t* colors,
                     const char* const* helps, int32_t count);
    /*
     * A picture you draw yourself with OpenGL ES 3, for something to look at
     * from all sides. While draw runs the loader's context is current: render
     * into `texture` (a GL_TEXTURE_2D, rows from the bottom up as OpenGL does)
     * at view->width by view->height pixels, then call this to show it full
     * width and `height` dp tall (0: square). Its colours are taken as already
     * multiplied by alpha, which is what rendering onto a clear of 0, 0, 0, 0
     * gives, blending with glBlendFuncSeparate(GL_SRC_ALPHA,
     * GL_ONE_MINUS_SRC_ALPHA, GL_ONE, GL_ONE_MINUS_SRC_ALPHA). Alpha shows the
     * backdrop. Add one to view->revision with each new picture. Put back the
     * framebuffer, viewport and state you found. Dragging turns view->yaw and
     * view->pitch, a flick keeps it spinning, the wheel and the view's own +
     * and - change view->zoom, and a double tap puts all of it back. Returns
     * true while it is touched.
     */
    bool (*view3d)(const char* label, uint32_t texture, float height, skymod_view* view);
    /*
     * Which OpenGL context draw runs in: 1 for the first, one more each time
     * the menu's surface is made again (the screen turns or the game comes
     * back). Names you made in an earlier one are gone and may already belong
     * to someone else: forget them without deleting them, and make new ones.
     */
    uint32_t (*graphics_generation)(void);

    /*
     * Added after version 0.2.0 of the app: check with SKYMOD_HAS.
     *
     * Your windows have Dear ImGui's own dark look, so that they can look like
     * anything you make of it. Call this with true, best from load, to have the
     * look of the app's menu instead: its dark glass, blue light and night sky.
     * The loader's own controls (toggle, tabs, pills, swatches, action, rail,
     * tiles, view3d, cards, orb) keep their light in either look.
     */
    void (*use_winglight_style)(skymod_self* self, bool use);
    /*
     * Changes a colour of ImGui's look for what you draw next, until you take it
     * back with pop_style_color. `color` is 0xRRGGBB, `alpha` from 0 (clear) to 1.
     * For example, a red button:
     *
     *     host->push_style_color(SKYMOD_COLOR_BUTTON, 0xC03030, 1);
     *     host->button("Stop");
     *     host->pop_style_color(1);
     *
     * Take back what you change inside the same window. Whatever is left when
     * the window (or a rail's page) ends, or when draw returns, is taken back
     * for you, and you cannot take back more than you changed. Call these from
     * draw only.
     */
    void (*push_style_color)(int32_t which, uint32_t color, float alpha);
    /* Takes back the last `count` colours you changed. */
    void (*pop_style_color)(int32_t count);
    /* Changes a size, the same way: `y` is only for those that take two values. */
    void (*push_style_var)(int32_t which, float x, float y);
    /* Takes back the last `count` sizes you changed. */
    void (*pop_style_var)(int32_t count);

    /*
     * Added after version 0.3.0 of the app: check with SKYMOD_HAS.
     *
     * One of several, as small pictures of 16:9 with the name over each, as
     * many in a row as fit. `label` may be NULL. `pictures` are full paths of
     * PNG, JPEG or WebP files, about 480 by 270 pixels. `colors`
     * (0xRRGGBB) is what a card shows until its picture is there, and instead
     * of one that is NULL or cannot be read. Both may be NULL themselves.
     * A picture is read when its card first comes into sight, one in a frame,
     * so that many of them do not hold up the game. Returns whether one was
     * tapped, which may be the chosen one again (before version 0.5.0 of the
     * app: only whether `index` changed).
     */
    bool (*cards)(const char* label, int32_t* index, const char* const* names, const char* const* pictures, const uint32_t* colors,
                  int32_t count);

    /*
     * Added after version 0.4.2 of the app: check with SKYMOD_HAS.
     *
     * Makes your windows larger or smaller than the user's own choice for the
     * menu, or lets the game show through them. It stays until you change it;
     * NULL puts it back. Call it when a slider is let go (see edited), not
     * while it is dragged, for it moves the slider too.
     */
    void (*set_window_look)(skymod_self* self, const skymod_window_look* look);
    /*
     * A picture you draw yourself, as for view3d, that stands over the game
     * without a window: a figure at the side of the screen. Call it from draw,
     * outside of your windows and before them, in every frame it is to be
     * there; it is shown whether your window is open or not. Render at view->width by
     * view->height pixels, a square, with its feet a tenth above the lower
     * edge. Dragging it turns it, dragging the ring at its feet moves it, and a
     * double tap turns it back. Returns true while it is touched, or while it
     * is moved, so that you can save `place` when that ends.
     */
    bool (*figure)(const char* label, uint32_t texture, skymod_view* view, skymod_place* place);
} skymod_host;

typedef struct skymod_definition {
    uint32_t struct_size;
    uint32_t abi_version;
    /* Used only when the mod is installed as a bare .so without a manifest. */
    const char* name;
    const char* version;
    const char* author;
    const char* description;

    /*
     * Called once, before the game starts, for every mod switched on in the app.
     * Find and hook your functions here. The mod then starts off in the game:
     * enabled_changed(false) follows at once, and enabled_changed(true) when the
     * user ticks it. Keep what you hook quiet until then.
     * Return anything but SKYMOD_OK to refuse to run; your hooks are undone and
     * the user sees last_error().
     */
    skymod_status (*load)(skymod_self* self, const skymod_host* host);
    /* Called every frame while the mod is on. May be NULL. */
    void (*draw)(skymod_self* self);
    /* The mod was turned off in the game, or on again. Called with false right
     * after load, since every mod starts off. Not called when the game ends.
     * May be NULL. */
    void (*enabled_changed)(skymod_self* self, bool enabled);
} skymod_definition;

/* Return a definition that stays valid for as long as the game runs. */
SKYMOD_EXPORT const skymod_definition* skymod_entry(void);

#ifdef __cplusplus
}
#endif

#endif /* SKYMOD_SKYMOD_H */
