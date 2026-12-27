// A sea shell that lives in the game: settings that are kept, and scripts in the game's Lua whose answers take a while.
#include <chrono>
#include <exception>
#include <filesystem>
#include <format>
#include <limits>
#include <optional>
#include <string>
#include <utility>
#include <variant>

#include "game.hpp"
#include "settings.hpp"
#include "shell.hpp"
#include "skymod/skymod.hpp"

namespace {

using namespace sea_shell;
using namespace std::chrono_literals;
using clock_type = std::chrono::steady_clock;

// A slider changes in every frame while it is dragged. Saving waits until it was left alone for this long.
constexpr auto settled = 800ms;

// How long the shell listens for an answer. The game is busy while it loads a level.
constexpr auto patience = 20s;

// The longest name, in bytes.
constexpr std::size_t name_length = 24;

class sea_shell_mod {
public:
    explicit sea_shell_mod(skymod::context loader)
        : loader_(loader),
          picture_(loader.package_folder() / "assets/icon.png"),
          file_(loader.data_folder() / "settings.txt"),
          settings_(settings::read(file_)) {
        loader_.info("{} washed up in Sky {}", settings_.name, loader_.game_version());
    }

    void draw(const skymod::ui& ui) {
        listen();
        ui.window("Sea Shell", [&] {
            draw_shell(ui);
            ui.separator();
            draw_settings(ui);
        });
        if (changed_ && clock_type::now() - *changed_ >= settled) save();
    }

    void enabled_changed(bool enabled) {
        if (!enabled && changed_) save();
    }

private:
    struct question {
        request_t asked;
        skymod::lua_question answer;
    };

    void ask(const request_t& wanted) { question_.emplace(question{wanted, loader_.ask_lua(script_for(wanted), patience)}); }

    void listen() {
        if (!question_) return;
        const auto answer = question_->answer.poll();
        if (!answer) return;
        moment_ = outcome_of(question_->asked, *answer);
        question_.reset();
        if (std::holds_alternative<moment::sang>(moment_)) {
            if (settings_.songs < std::numeric_limits<std::uint32_t>::max()) ++settings_.songs;
            changed_ = clock_type::now();
        }
    }

    void save() {
        changed_.reset();
        settings_.write(file_);
        try {
            file_.save();
        } catch (const std::exception& problem) {
            loader_.warning("the shell will forget this: {}", problem.what());
        }
    }

    void draw_shell(const skymod::ui& ui) {
        if (settings_.show_picture) {
            const auto size = static_cast<float>(settings_.size);
            if (!ui.image(picture_, size, size)) ui.text("(it is buried in the sand)");
        }
        const bool waiting = question_.has_value();
        const std::string line = waiting ? "..." : line_for(moment_, settings_.mood);
        const color tint = shell_color(settings_.coral);
        ui.text_colored(as_number(tint), std::format("{}: {}", settings_.name, line));

        // One question at a time.
        ui.disabled(waiting, [&] {
            if (ui.button("Sing!")) ask(request::song{tint});
            ui.same_line();
            if (ui.button("Where are we?")) ask(request::place{});
        });
        ui.text("Songs so far: {}", settings_.songs);
    }

    void draw_settings(const skymod::ui& ui) {
        settings& kept = settings_;
        // One `|=` after another and not `||`: every control has to be drawn, also after one that changed.
        bool changed = ui.text_field("Name", kept.name, name_length);
        changed |= ui.choose("Temper", kept.mood,
                             {{temper::calm, name_of(temper::calm)},
                              {temper::shy, name_of(temper::shy)},
                              {temper::dramatic, name_of(temper::dramatic)}});
        changed |= ui.slider("Coral", kept.coral, 0.0F, 1.0F);
        changed |= ui.checkbox("Show the shell", kept.show_picture);
        if (kept.show_picture) changed |= ui.slider("Size", kept.size, smallest, largest);
        if (changed) changed_ = clock_type::now();
    }

    skymod::context loader_;
    std::filesystem::path picture_;
    skymod::settings file_;
    settings settings_;
    std::optional<clock_type::time_point> changed_;
    // What it last had something to say about.
    moment_t moment_{moment::greeting{}};
    // What it asked the game and has no answer to yet.
    std::optional<question> question_;
};

}  // namespace

SKYMOD_EXPORT_MOD(sea_shell_mod)
