// What the shell asks of the game, as scripts for its Lua.
#ifndef SEASHELL_GAME_HPP
#define SEASHELL_GAME_HPP

#include <format>
#include <string>
#include <string_view>
#include <variant>

#include "shell.hpp"
#include "skymod/skymod.hpp"

namespace sea_shell {

// What a script returns when the game does not have what it needs.
inline constexpr std::string_view unavailable_answer{"unavailable"};

namespace request {
// The name of the level.
struct place {
    bool operator==(const place&) const = default;
};
// A loud call in this colour, by the player.
struct song {
    color tint;
    bool operator==(const song&) const = default;
};
}  // namespace request

using request_t = std::variant<request::place, request::song>;

[[nodiscard]] inline std::string script_for(const request_t& wanted) {
    if (std::holds_alternative<request::place>(wanted)) {
        return std::format(R"(if not sky then return "{}" end return sky.level() or "nowhere yet")", unavailable_answer);
    }
    // `sky` comes from the loader. It fills in what the game expects and nobody has set.
    const auto& [red, green, blue] = std::get<request::song>(wanted).tint;
    return std::format(R"(local how = {{ intensity = "kShoutIntensity_Large", color = {{{}, {}, {}}} }}
if not sky or not sky.can("AvatarDoShout", how) then return "{}" end
sky.start("AvatarDoShout", how))",
                       red, green, blue, unavailable_answer);
}

// Makes sense of what the script answered.
[[nodiscard]] inline moment_t outcome_of(const request_t& wanted, const skymod::lua_answer& answer) {
    if (!answer.ok) return moment::failed{answer.problem().message};
    if (answer.text == unavailable_answer) return moment::unavailable{};
    if (std::holds_alternative<request::place>(wanted)) return moment::arrived{answer.text};
    return moment::sang{};
}

}  // namespace sea_shell

#endif  // SEASHELL_GAME_HPP
