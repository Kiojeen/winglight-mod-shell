// A small mod to start from: an orb that opens a window, and an effect of the game.
#include <optional>

#include "skymod/skymod.hpp"

namespace {

class my_mod {
public:
    // Find and hook what you need here. Throw to refuse to run: the user sees the message.
    explicit my_mod(skymod::context loader) : loader_(loader) {
        // The orb and `sky`, the library of effects, came together.
        if (!SKYMOD_HAS(loader.host(), orb)) throw skymod::error("needs a newer version of the app");
    }

    // Every frame, while the mod is on.
    void draw(const skymod::ui& ui) {
        if (question_) read_answer();
        ui.orb();
        ui.window("My mod", [&] {
            ui.disabled(question_.has_value(), [&] {
                if (ui.toggle("Moonlight", moonlight_, "A deep blue night over everything.")) switch_moonlight();
            });
            if (ui.button("Call")) loader_.run_lua(R"(sky.start("AvatarDoShout", { color = { 0.2, 0.6, 1 } }))");
        });
    }

    // The loader ends the effects of a mod that is turned off, so the switch starts over too.
    void enabled_changed(bool) {
        moonlight_ = false;
        question_.reset();
    }

private:
    void switch_moonlight() {
        const char* script = moonlight_ ? R"(sky.hold("CameraSurrealBlueEffect"))" : R"(sky.stop("CameraSurrealBlueEffect"))";
        question_ = loader_.ask_lua(script);
    }

    // The game answers when it has time for it, so this looks again in every frame.
    void read_answer() {
        const auto answer = question_->poll();
        if (!answer) return;
        question_.reset();
        if (answer->ok) return;
        if (!answer->late) moonlight_ = false;  // otherwise the game may still do it
        loader_.warning("no moonlight: {}", answer->problem().message);
    }

    skymod::context loader_;
    bool moonlight_{false};
    std::optional<skymod::lua_question> question_;
};

}  // namespace

SKYMOD_EXPORT_MOD(my_mod)
