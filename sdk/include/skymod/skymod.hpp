// skymod for C++: a thin layer over skymod.h.
//
//   struct my_mod {
//       explicit my_mod(skymod::context context);   // find and hook here; throw to refuse to run
//       void draw(const skymod::ui& ui);            // every frame, while the mod is on
//       void enabled_changed(bool enabled);         // optional
//   };
//   SKYMOD_EXPORT_MOD(my_mod)
#ifndef SKYMOD_SKYMOD_HPP
#define SKYMOD_SKYMOD_HPP

#include <algorithm>
#include <charconv>
#include <chrono>
#include <cstdint>
#include <exception>
#include <filesystem>
#include <format>
#include <fstream>
#include <functional>
#include <initializer_list>
#include <locale>
#include <map>
#include <memory>
#include <mutex>
#include <optional>
#include <span>
#include <sstream>
#include <stdexcept>
#include <string>
#include <string_view>
#include <system_error>
#include <type_traits>
#include <utility>
#include <vector>

#include "skymod/skymod.h"

namespace skymod {

class error : public std::runtime_error {
    using std::runtime_error::runtime_error;
};

// Where a function is. Give a symbol, a pattern, or both.
struct target {
    const char* name;
    const char* symbol{nullptr};
    const char* pattern{nullptr};
    std::int32_t pattern_offset{0};
    const char* library{nullptr};
};

// What went wrong in a script, taken apart.
struct lua_problem {
    std::string message;      // without the place, such as "attempt to call a nil value"
    std::optional<int> line;  // of the script, if it happened there
    std::string printed;      // before it went wrong
    std::string trace;        // which function called which

    explicit lua_problem(std::string_view text) {
        constexpr std::string_view traceback{"\nstack traceback:\n"};
        if (const auto at = text.rfind(traceback); at != text.npos) {
            trace = text.substr(at + traceback.size());
            text = text.substr(0, at);
        }
        // Lua puts the place in front of the message, which can have several lines.
        std::size_t start = text.rfind('\n') + 1;
        for (std::size_t at = start;; at = text.rfind('\n', at - 2) + 1) {
            if (const auto place = place_in(text.substr(at))) {
                line = place->first;
                printed = text.substr(0, at);
                message = text.substr(at + place->second);
                break;
            }
            if (at < 2) {
                printed = text.substr(0, start);
                message = text.substr(start);
                break;
            }
        }
        if (printed.ends_with('\n')) printed.pop_back();
    }

private:
    // The line and the length of "script:12: ".
    [[nodiscard]] static std::optional<std::pair<int, std::size_t>> place_in(std::string_view text) {
        constexpr std::string_view name{"script:"};
        if (!text.starts_with(name)) return std::nullopt;
        int number = 0;
        const auto [end, problem] = std::from_chars(text.data() + name.size(), text.data() + text.size(), number);
        const auto length = static_cast<std::size_t>(end - text.data());
        if (problem != std::errc{} || !text.substr(length).starts_with(": ")) return std::nullopt;
        return std::pair{number, length + 2};
    }
};

struct lua_answer {
    bool ok;
    std::string text;  // what the script printed and returned, or what went wrong
    bool late{false};  // from lua_question: there was none in time, and the script may still run

    // Only if it is not `ok`.
    [[nodiscard]] lua_problem problem() const { return lua_problem{text}; }
};

// A script that was sent to the game, and the answer once there is one. Made by
// context::ask_lua. Look at it in every draw.
class lua_question {
public:
    // Once: the answer, or one that is `late` if there was none in time.
    [[nodiscard]] std::optional<lua_answer> poll() {
        if (!waiting_) return std::nullopt;
        std::optional<lua_answer> answer;
        {
            const std::scoped_lock lock(shared_->mutex);
            answer = std::exchange(shared_->answer, std::nullopt);
        }
        if (!answer && std::chrono::floor<std::chrono::milliseconds>(clock::now() - asked_) >= timeout_) {
            answer = {.ok = false, .text = "the game did not answer in time", .late = true};
        }
        waiting_ = !answer;
        return answer;
    }
    [[nodiscard]] bool waiting() const noexcept { return waiting_; }

private:
    friend class context;
    using clock = std::chrono::steady_clock;
    struct state {
        std::mutex mutex;
        std::optional<lua_answer> answer;
    };
    explicit lua_question(std::chrono::milliseconds timeout) : timeout_(timeout) {}

    std::shared_ptr<state> shared_ = std::make_shared<state>();
    clock::time_point asked_ = clock::now();
    std::chrono::milliseconds timeout_;
    bool waiting_{true};
};

// The loader, as seen by one mod. Cheap to copy. Call find, check and patch, and
// install hooks, only while loading or drawing; the rest works on any thread.
class context {
public:
    context(skymod_self* self, const skymod_host* host) noexcept : self_(self), host_(host) {}

    [[nodiscard]] std::filesystem::path data_folder() const { return host_->data_dir(self_); }
    [[nodiscard]] std::filesystem::path package_folder() const { return host_->package_dir(self_); }
    [[nodiscard]] std::string game_version() const { return host_->game_version(self_); }

    void info(const std::string& message) const { host_->log(self_, SKYMOD_LOG_INFO, message.c_str()); }
    void warning(const std::string& message) const { host_->log(self_, SKYMOD_LOG_WARNING, message.c_str()); }
    // The same with values in it: info("{} clicks", clicks).
    template <typename First, typename... Rest>
    void info(std::format_string<First, Rest...> format, First&& first, Rest&&... rest) const {
        info(std::format(format, std::forward<First>(first), std::forward<Rest>(rest)...));
    }
    template <typename First, typename... Rest>
    void warning(std::format_string<First, Rest...> format, First&& first, Rest&&... rest) const {
        warning(std::format(format, std::forward<First>(first), std::forward<Rest>(rest)...));
    }

    [[nodiscard]] void* find(const target& wanted) const {
        const skymod_target raw{.struct_size = sizeof(skymod_target),
                                .name = wanted.name,
                                .library = wanted.library,
                                .symbol = wanted.symbol,
                                .pattern = wanted.pattern,
                                .pattern_offset = wanted.pattern_offset};
        void* address = nullptr;
        check(host_->find(self_, &raw, &address));
        return address;
    }

    void patch(void* address, std::span<const std::byte> bytes) const {
        check(host_->patch(self_, address, bytes.data(), bytes.size()));
    }

    // Your windows have Dear ImGui's own dark look, for you to make anything of
    // (see ui::push_color and ui::push_style). This gives them the look of the
    // app's menu instead: dark glass, blue light and a night sky. Best called
    // from your constructor. An older loader has only the menu's look.
    void use_winglight_style(bool use = true) const {
        if (SKYMOD_HAS(host_, use_winglight_style)) host_->use_winglight_style(self_, use);
    }

    // How large your windows are and how much of the game shows through them,
    // next to what the user chose for the menu: 1, 1, 1 is as they are. For a
    // settings page of your own; call it when a slider is let go (ui::edited).
    // An older loader ignores it.
    //     if (ui.slider("Text size", text_, 0.7F, 1.8F); ui.edited()) loader.set_window_look({text_, 1, 1});
    void set_window_look(const skymod_window_look& look) const {
        if (SKYMOD_HAS(host_, set_window_look)) host_->set_window_look(self_, &look);
    }

    // Android key codes, such as 96 for gamepad A.
    void press_button(std::int32_t key_code) const { host_->press_button(key_code); }
    // Moves the camera closer, or further away when negative.
    void scroll_camera(float amount) const { host_->scroll_camera(amount); }
    void set_look(float speed, bool invert_vertical) const { host_->set_look(speed, invert_vertical); }

    // The loader's styles for the whole picture. Empty when the game draws in a way they cannot work with.
    [[nodiscard]] std::span<const skymod_screen_style> screen_styles() const {
        if (!SKYMOD_HAS(host_, screen_styles)) return {};
        const skymod_screen_style* styles = nullptr;
        const auto count = host_->screen_styles(&styles);
        if (styles == nullptr || count <= 0) return {};
        return {styles, static_cast<std::size_t>(count)};
    }
    // Shows one of them at `strength` from 0 to 1, or none when `index` is empty. Throws when it cannot.
    void set_screen_style(std::optional<std::size_t> index, float strength = 1.0F) const {
        if (!SKYMOD_HAS(host_, set_screen_style)) {
            if (!index) return;
            throw error("needs a newer version of the app");
        }
        const auto chosen = index ? static_cast<std::int32_t>(*index) : std::int32_t{-1};
        if (host_->set_screen_style(self_, chosen, strength) != SKYMOD_OK) throw error(host_->last_error(self_));
    }

    // Runs a script in the game's own Lua as soon as the game allows it, and does
    // not wait. `done` is called on a thread of the game, so guard what it shares
    // with draw() and be quick.
    void run_lua(const std::string& script, std::function<void(const lua_answer&)> done = {}) const {
        if (!SKYMOD_HAS(host_, run_lua)) throw error("needs a newer version of the loader");
        struct call {
            context loader;
            std::function<void(const lua_answer&)> done;
        };
        const auto finished = [](void* raw, bool ok, const char* text) noexcept {
            const std::unique_ptr<call> own{static_cast<call*>(raw)};
            try {
                if (own->done) own->done({ok, text});
            } catch (const std::exception& problem) {
                own->loader.warning(problem.what());
            } catch (...) {
                own->loader.warning("unknown exception");
            }
        };
        host_->run_lua(self_, script.c_str(), finished, new call{*this, std::move(done)});
    }

    // The same, for an answer you wait for in draw():
    //     if (ui.button("Where am I?")) question_ = loader_.ask_lua("sky.level()");
    //     if (question_) if (const auto answer = question_->poll()) place_ = answer->text;
    [[nodiscard]] lua_question ask_lua(const std::string& script, std::chrono::milliseconds timeout = std::chrono::seconds{10}) const {
        lua_question question{timeout};
        run_lua(script, [shared = question.shared_](const lua_answer& answer) {
            const std::scoped_lock lock(shared->mutex);
            shared->answer = answer;
        });
        return question;
    }

    void check(skymod_status status) const {
        if (status != SKYMOD_OK) throw error(host_->last_error(self_));
    }
    [[nodiscard]] skymod_self* self() const noexcept { return self_; }
    [[nodiscard]] const skymod_host* host() const noexcept { return host_; }

private:
    skymod_self* self_;
    const skymod_host* host_;
};

// A hook on a function of type R(Args...). Calling it calls the original. Make
// it a static or global, because the detour has to reach it.
template <typename Signature>
class hook;

template <typename R, typename... Args>
class hook<R(Args...)> {
public:
    using function = R (*)(Args...);

    void install(const context& loader, const target& where, function detour) {
        loader.check(loader.host()->hook(loader.self(), loader.find(where), reinterpret_cast<void*>(detour),
                                         reinterpret_cast<void**>(&original_)));
    }

    R operator()(Args... arguments) const { return original_(std::forward<Args>(arguments)...); }

private:
    function original_{nullptr};
};

// What a mod remembers, as lines of `name = value` in a file:
//     skymod::settings settings{loader.data_folder() / "settings.txt"};
//     bool rain = settings.get("rain", false);
//     settings.set("rain", rain);  settings.save();
class settings {
public:
    // Without a file there is nothing in it yet. Throws if there is one that cannot be read.
    explicit settings(std::filesystem::path file) : file_(std::move(file)) {
        std::error_code problem;
        if (!std::filesystem::exists(file_, problem) && !problem) return;
        std::ifstream input(file_);
        if (!input) throw error("the settings could not be read");
        for (std::string line; std::getline(input, line);) {
            const auto middle = line.find('=');
            if (middle == line.npos) continue;
            std::string_view value{line};
            value.remove_prefix(middle + 1);
            if (value.starts_with(' ')) value.remove_prefix(1);
            if (value.ends_with('\r')) value.remove_suffix(1);
            values_.insert_or_assign(std::string{trimmed(std::string_view{line}.substr(0, middle))}, readable(value));
        }
        if (input.bad()) throw error("the settings could not be read");
    }

    // The value kept under a name, or `otherwise` if there is none that fits its type.
    template <typename T>
    [[nodiscard]] T get(std::string_view name, T otherwise) const {
        const auto found = values_.find(name);
        if (found == values_.end()) return otherwise;
        const std::string& text = found->second;
        if constexpr (std::is_same_v<T, bool>) {
            return text == "true" ? true : text == "false" ? false : otherwise;
        } else if constexpr (std::is_enum_v<T>) {
            return static_cast<T>(get(name, static_cast<std::underlying_type_t<T>>(otherwise)));
        } else if constexpr (std::is_integral_v<T>) {
            T number{};
            const auto [end, problem] = std::from_chars(text.data(), text.data() + text.size(), number);
            return problem == std::errc{} && end == text.data() + text.size() ? number : otherwise;
        } else if constexpr (std::is_floating_point_v<T>) {
            std::istringstream input(text);
            input.imbue(std::locale::classic());
            T number{};
            return input >> number && input.peek() == std::char_traits<char>::eof() ? number : otherwise;
        } else {
            return T{text};
        }
    }
    [[nodiscard]] std::string get(std::string_view name, const char* otherwise) const { return get(name, std::string{otherwise}); }

    // A name has no `=` and no line break in it.
    template <typename T>
    void set(std::string_view name, const T& value) {
        std::string text;
        // The plus makes a number of what would be written as a letter.
        if constexpr (std::is_enum_v<T>) text = std::format("{}", +static_cast<std::underlying_type_t<T>>(value));
        else if constexpr (std::is_integral_v<T> && !std::is_same_v<T, bool>) text = std::format("{}", +value);
        else text = std::format("{}", value);
        const auto [kept, added] = values_.try_emplace(std::string{name});
        changed_ |= added || kept->second != text;
        kept->second = std::move(text);
    }

    // Writes them if something changed. A crash cannot leave half a file. Throws if it does not work.
    void save() {
        if (!changed_) return;
        std::filesystem::path fresh{file_};
        fresh += ".new";
        std::ofstream output(fresh);
        for (const auto& [name, value] : values_) output << name << " = " << writable(value) << '\n';
        output.close();
        std::error_code problem;
        if (output) std::filesystem::rename(fresh, file_, problem);
        if (!output || problem) throw error("the settings could not be saved");
        changed_ = false;
    }

private:
    [[nodiscard]] static std::string_view trimmed(std::string_view text) {
        const auto first = text.find_first_not_of(" \t");
        if (first == text.npos) return {};
        return text.substr(first, text.find_last_not_of(" \t") - first + 1);
    }
    // A line break in a value would end it.
    [[nodiscard]] static std::string writable(std::string_view value) {
        std::string text;
        for (const char each : value) {
            if (each == '\\') text += "\\\\";
            else if (each == '\n') text += "\\n";
            else if (each == '\r') text += "\\r";
            else text += each;
        }
        return text;
    }
    [[nodiscard]] static std::string readable(std::string_view text) {
        std::string value;
        for (std::size_t at = 0; at < text.size(); ++at) {
            const char next = text[at] == '\\' && at + 1 < text.size() ? text[at + 1] : '\0';
            if (next != '\\' && next != 'n' && next != 'r') {
                value += text[at];
                continue;
            }
            value += next == 'n' ? '\n' : next == 'r' ? '\r' : '\\';
            ++at;
        }
        return value;
    }

    std::filesystem::path file_;
    std::map<std::string, std::string, std::less<>> values_;
    bool changed_{false};
};

// Draws in the game. Only valid inside draw().
//
// Join controls with `|` and not `||`, which leaves out the rest of them in the
// frame in which the first one changes.
class ui {
public:
    explicit ui(const skymod_host* host) noexcept : host_(host) {}

    // Runs `content` if the window is open far enough to show anything.
    template <typename Content>
    void window(const char* title, Content&& content) const {
        const closer close{*this};
        const bool visible = host_->window_begin(title);
        stay_disabled();
        if (visible) std::forward<Content>(content)();
    }

    void text(const std::string& value) const { host_->text(value.c_str()); }
    template <typename First, typename... Rest>
    void text(std::format_string<First, Rest...> format, First&& first, Rest&&... rest) const {
        text(std::format(format, std::forward<First>(first), std::forward<Rest>(rest)...));
    }
    // 0xRRGGBB. An older loader shows it in the usual colour.
    void text_colored(std::uint32_t color, const std::string& value) const {
        if (SKYMOD_HAS(host_, text_colored)) host_->text_colored(value.c_str(), color);
        else text(value);
    }
    // Greys out what `content` draws, if `when`. An older loader lets it be used all the same.
    template <typename Content>
    void disabled(bool when, Content&& content) const {
        const switcher back{*this, disabled_};
        set_disabled(disabled_ || when);
        std::forward<Content>(content)();
    }
    void separator() const { host_->separator(); }
    void same_line() const { host_->same_line(); }
    [[nodiscard]] bool button(const char* label) const { return host_->button(label); }
    bool checkbox(const char* label, bool& value) const { return host_->checkbox(label, &value); }
    bool slider(const char* label, float& value, float minimum, float maximum) const {
        return host_->slider_float(label, &value, minimum, maximum);
    }
    bool slider(const char* label, std::int32_t& value, std::int32_t minimum, std::int32_t maximum) const {
        return host_->slider_int(label, &value, minimum, maximum);
    }
    bool choice(const char* label, std::int32_t& index, std::span<const char* const> options) const {
        return host_->choice(label, &index, options.data(), static_cast<std::int32_t>(options.size()));
    }
    // The same by value: ui.choose("Size", size_, {{size::small, "Small"}, {size::large, "Large"}})
    // Shows nothing while `value` is not one of them.
    template <typename T>
    bool choose(const char* label, T& value, std::span<const std::pair<std::type_identity_t<T>, const char*>> options) const {
        std::vector<const char*> names;
        for (const auto& option : options) names.push_back(option.second);
        const auto chosen = std::ranges::find(options, value, [](const auto& option) -> const T& { return option.first; });
        auto index = chosen == options.end() ? std::int32_t{-1} : static_cast<std::int32_t>(chosen - options.begin());
        if (!choice(label, index, names)) return false;
        value = options[static_cast<std::size_t>(index)].first;
        return true;
    }
    template <typename T>
    bool choose(const char* label, T& value, std::initializer_list<std::pair<std::type_identity_t<T>, const char*>> options) const {
        return choose(label, value, std::span{options.begin(), options.size()});
    }
    // For up to `capacity` bytes of text.
    bool text_field(const char* label, std::string& value, std::size_t capacity) const {
        std::vector<char> buffer(std::max(capacity, value.size()) + 1);
        std::ranges::copy(value, buffer.begin());
        if (!host_->text_field(label, buffer.data(), buffer.size())) return false;
        value = buffer.data();
        return true;
    }
    // The size is in pixels of the screen, of which a phone has about 1000 to 1400 from top to bottom.
    bool image(const std::filesystem::path& file, float width, float height) const {
        return host_->image(file.c_str(), width, height);
    }

    // A floating button that shows and hides your windows. Once in every draw,
    // outside of them. Without a picture it is the winged orb of the app. A
    // loader that does not have it yet leaves that to its menu.
    bool orb(const std::filesystem::path& picture = {}) const {
        const bool tapped = SKYMOD_HAS(host_, orb) && host_->orb(picture.empty() ? nullptr : picture.c_str());
        stay_disabled();
        return tapped;
    }
    // Pages of a window. Returns whether `index` changed.
    bool tabs(std::int32_t& index, std::span<const char* const> names) const {
        if (!SKYMOD_HAS(host_, tabs)) return choice("##tabs", index, names);
        return host_->tabs(&index, names.data(), static_cast<std::int32_t>(names.size()));
    }
    // A tile with a tick, two in a row, with an optional help text.
    bool toggle(const char* label, bool& value, const char* help = nullptr) const {
        return SKYMOD_HAS(host_, toggle) ? host_->toggle(label, help, &value) : checkbox(label, value);
    }
    // Whether the finger just left the last slider or text field after changing it.
    [[nodiscard]] bool edited() const { return SKYMOD_HAS(host_, edited) && host_->edited(); }

    // A heading for the controls that follow. An older loader shows it as text.
    void section(const char* title) const {
        if (SKYMOD_HAS(host_, section)) host_->section(title);
        else text(title);
    }
    // One of several, as pills that wrap. An older loader shows a list to choose from.
    bool pills(const char* label, std::int32_t& index, std::span<const char* const> options) const {
        if (!SKYMOD_HAS(host_, pills)) return choice(label != nullptr ? label : "##pills", index, options);
        return host_->pills(label, &index, options.data(), static_cast<std::int32_t>(options.size()));
    }
    // One of several, as tiles of colour (0xRRGGBB). `colors` is as long as `names`.
    bool swatches(const char* label, std::int32_t& index, std::span<const char* const> names, std::span<const std::uint32_t> colors) const {
        if (!SKYMOD_HAS(host_, swatches) || colors.size() < names.size()) return choice(label != nullptr ? label : "##swatches", index, names);
        return host_->swatches(label, &index, names.data(), colors.data(), static_cast<std::int32_t>(names.size()));
    }
    // A card of `cards`: its name over a picture (a full path, see image). `color`,
    // as 0xRRGGBB, is there until the picture is, or without one.
    struct card {
        std::string name;
        std::filesystem::path picture;
        std::uint32_t color = 0x3480F0;
    };
    // One of several, as pictures with the name over each. Each is read when it
    // first comes into sight. An older loader shows the names as pills. Returns
    // whether one was tapped, which may be the chosen one again.
    bool cards(const char* label, std::int32_t& index, std::span<const card> all) const {
        std::vector<const char*> names;
        std::vector<const char*> pictures;
        std::vector<std::uint32_t> colors;
        for (const card& each : all) {
            names.push_back(each.name.c_str());
            pictures.push_back(each.picture.empty() ? nullptr : each.picture.c_str());
            colors.push_back(each.color);
        }
        if (!SKYMOD_HAS(host_, cards)) return pills(label, index, names);
        return host_->cards(label, &index, names.data(), pictures.data(), colors.data(), static_cast<std::int32_t>(all.size()));
    }
    // A wide, lit button for the main thing a page does.
    [[nodiscard]] bool action(const char* label) const { return SKYMOD_HAS(host_, action) ? host_->action(label) : button(label); }
    // The night sky over everything, `amount` from 0 to 1. Call it in each draw while it should be there.
    void veil(float amount, const char* title = nullptr, const char* subtitle = nullptr) const {
        if (SKYMOD_HAS(host_, veil)) host_->veil(amount, title, subtitle);
    }

    // A page of a rail: its name and the icon above it (see skymod.h for the names the loader knows).
    struct page {
        const char* name;
        const char* icon = nullptr;
    };
    // Pages down the left of the window and the chosen one beside them, drawn by
    // `content`. Returns whether `index` changed. An older loader shows tabs above it.
    template <typename Content>
    bool rail(std::int32_t& index, std::span<const page> pages, Content&& content) const {
        std::vector<const char*> names;
        std::vector<const char*> icons;
        names.reserve(pages.size());
        icons.reserve(pages.size());
        for (const page& each : pages) {
            names.push_back(each.name);
            icons.push_back(each.icon);
        }
        if (!SKYMOD_HAS(host_, rail)) {
            const bool changed = tabs(index, names);
            std::forward<Content>(content)();
            return changed;
        }
        // The loader is C: an exception must not pass through it, so it waits on this side.
        struct call {
            Content* content;
            std::exception_ptr problem;
        } drawn{&content, nullptr};
        const bool changed = host_->rail(
            &index, names.data(), icons.data(), static_cast<std::int32_t>(names.size()),
            [](void* context) {
                auto& self = *static_cast<call*>(context);
                try {
                    (*self.content)();
                } catch (...) {
                    self.problem = std::current_exception();
                }
            },
            &drawn);
        if (drawn.problem) std::rethrow_exception(drawn.problem);
        return changed;
    }
    // A switch as a tile of light.
    struct tile {
        const char* name;
        const char* icon = nullptr;
        std::uint32_t color = 0x3480F0;  // 0xRRGGBB
        const char* help = nullptr;
    };
    // Tiles of light, three in a row; `on` is as long as `tiles`. Returns which one
    // the user switched. An older loader shows toggles.
    std::optional<std::size_t> tiles(const char* label, std::span<const tile> tiles, std::span<bool> on) const {
        const std::size_t count = std::min(tiles.size(), on.size());
        if (!SKYMOD_HAS(host_, tiles)) {
            std::optional<std::size_t> switched;
            for (std::size_t index = 0; index < count; ++index) {
                bool value = on[index];
                if (toggle(tiles[index].name, value, tiles[index].help)) switched = index;
                on[index] = value;
            }
            return switched;
        }
        std::vector<const char*> names;
        std::vector<const char*> icons;
        std::vector<std::uint32_t> colors;
        std::vector<const char*> helps;
        for (std::size_t index = 0; index < count; ++index) {
            names.push_back(tiles[index].name);
            icons.push_back(tiles[index].icon);
            colors.push_back(tiles[index].color);
            helps.push_back(tiles[index].help);
        }
        const std::int32_t switched = host_->tiles(label, on.data(), names.data(), icons.data(), colors.data(), helps.data(),
                                                   static_cast<std::int32_t>(count));
        if (switched < 0) return std::nullopt;
        return static_cast<std::size_t>(switched);
    }

    // How the user has turned a 3D view; keep one while the view is shown.
    using view = skymod_view;
    // A picture you draw yourself with OpenGL ES 3, for something to look at
    // from all sides: render into `texture` at view.width by view.height
    // pixels while draw runs, then show it here, full width and `height` dp
    // tall (0: square). Colours are taken as multiplied by alpha already, and
    // view.revision goes up by one with each new picture. Put back the
    // framebuffer and state you found. Dragging turns view.yaw and
    // view.pitch; + and - change view.zoom. Returns whether it is touched. An
    // older loader shows a line saying it needs a newer one.
    bool view3d(const char* label, std::uint32_t texture, view& turned, float height = 0) const {
        if (!SKYMOD_HAS(host_, view3d)) {
            text(std::string{"This view needs a newer Winglight."});
            return false;
        }
        return host_->view3d(label, texture, height, &turned);
    }

    // The same without a window: a figure that stands over the game, at the
    // side of the screen until it is dragged there by the ring at its feet.
    // Call it from draw before your windows, in every frame it is to be there.
    // Render a square with the feet a tenth above its lower edge. `where` holds
    // its place and size, to save when this stops returning true. An older
    // loader shows nothing.
    bool figure(const char* label, std::uint32_t texture, view& turned, skymod_place& where) const {
        return SKYMOD_HAS(host_, figure) && host_->figure(label, texture, &turned, &where);
    }

    // A colour of Dear ImGui's look (SKYMOD_COLOR_..., see skymod.h) for what you
    // draw next, as 0xRRGGBB and `alpha` from 0 to 1, until pop_color. Whatever is
    // left at the end of draw is taken back for you. The loader's own controls
    // (toggle, pills, tiles and the like) keep their light. An older loader
    // ignores it.
    //     ui.push_color(SKYMOD_COLOR_BUTTON, 0xC03030);
    //     if (ui.button("Stop")) stop();
    //     ui.pop_color();
    void push_color(skymod_style_color which, std::uint32_t color, float alpha = 1.0F) const {
        if (SKYMOD_HAS(host_, push_style_color)) host_->push_style_color(which, color, alpha);
    }
    void pop_color(std::int32_t count = 1) const {
        if (SKYMOD_HAS(host_, pop_style_color)) host_->pop_style_color(count);
    }
    // A size of ImGui's look (SKYMOD_STYLE_...), in dp, until pop_style. Give
    // both values to those that take two, such as SKYMOD_STYLE_FRAME_PADDING.
    void push_style(skymod_style_var which, float value, float second = 0) const {
        if (SKYMOD_HAS(host_, push_style_var)) host_->push_style_var(which, value, second);
    }
    void pop_style(std::int32_t count = 1) const {
        if (SKYMOD_HAS(host_, pop_style_var)) host_->pop_style_var(count);
    }
    // The same for only what `content` draws:
    //     ui.with_color(SKYMOD_COLOR_TEXT, 0xFFD060, [&] { ui.text("Gold"); });
    template <typename Content>
    void with_color(skymod_style_color which, std::uint32_t color, Content&& content) const {
        push_color(which, color);
        const taker back{*this, 1, 0};
        std::forward<Content>(content)();
    }
    template <typename Content>
    void with_style(skymod_style_var which, float value, float second, Content&& content) const {
        push_style(which, value, second);
        const taker back{*this, 0, 1};
        std::forward<Content>(content)();
    }

    // Which OpenGL context draw runs in. When it changes, names made before
    // are gone: forget them without deleting them. 0 from an older loader.
    [[nodiscard]] std::uint32_t graphics_generation() const {
        return SKYMOD_HAS(host_, graphics_generation) ? host_->graphics_generation() : 0;
    }

private:
    struct closer {
        const ui& drawn;
        ~closer() {
            drawn.host_->window_end();
            drawn.stay_disabled();
        }
    };
    struct switcher {
        const ui& drawn;
        bool before;
        ~switcher() { drawn.set_disabled(before); }
    };
    struct taker {
        const ui& drawn;
        std::int32_t colors;
        std::int32_t styles;
        ~taker() {
            if (colors > 0) drawn.pop_color(colors);
            if (styles > 0) drawn.pop_style(styles);
        }
    };
    void set_disabled(bool value) const {
        disabled_ = value;
        if (SKYMOD_HAS(host_, set_disabled)) host_->set_disabled(value);
    }
    // The loader starts and ends a window with everything usable.
    void stay_disabled() const {
        if (disabled_) set_disabled(true);
    }

    const skymod_host* host_;
    mutable bool disabled_{false};
};

namespace detail {

template <typename Mod>
struct instance {
    static inline std::optional<Mod> mod;
    static inline const skymod_host* host = nullptr;
    static inline bool broken = false;

    // Exceptions must not leave the mod: the loader is not built to catch them.
    template <typename Action>
    static skymod_status guarded(skymod_self* self, Action&& action) noexcept {
        try {
            std::forward<Action>(action)();
            return SKYMOD_OK;
        } catch (const std::exception& problem) {
            return host->fail(self, problem.what());
        } catch (...) {
            return host->fail(self, "unknown exception");
        }
    }

    // A mod that failed while running is not called again: its state cannot be trusted.
    template <typename Action>
    static void run(skymod_self* self, Action&& action) noexcept {
        if (!mod || broken || guarded(self, std::forward<Action>(action)) == SKYMOD_OK) return;
        broken = true;
        host->log(self, SKYMOD_LOG_ERROR, host->last_error(self));
    }

    static skymod_status load(skymod_self* self, const skymod_host* loader) {
        host = loader;
        return guarded(self, [&] { mod.emplace(context(self, loader)); });
    }

    static void draw(skymod_self* self) {
        run(self, [] { mod->draw(ui(host)); });
    }

    static void enabled_changed(skymod_self* self, bool enabled) {
        if constexpr (requires(Mod& value) { value.enabled_changed(enabled); }) {
            run(self, [&] { mod->enabled_changed(enabled); });
        }
    }

    static constexpr skymod_definition definition{.struct_size = sizeof(skymod_definition),
                                                  .abi_version = SKYMOD_ABI_VERSION,
                                                  .name = nullptr,
                                                  .version = nullptr,
                                                  .author = nullptr,
                                                  .description = nullptr,
                                                  .load = load,
                                                  .draw = draw,
                                                  .enabled_changed = enabled_changed};
};

}  // namespace detail
}  // namespace skymod

#define SKYMOD_EXPORT_MOD(type)                                                    \
    extern "C" SKYMOD_EXPORT const skymod_definition* skymod_entry(void) {         \
        return &::skymod::detail::instance<type>::definition;                      \
    }

#endif  // SKYMOD_SKYMOD_HPP
