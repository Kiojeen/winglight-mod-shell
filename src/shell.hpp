// The shell's character: its colour, its temper, and what it says.
#ifndef SEASHELL_SHELL_HPP
#define SEASHELL_SHELL_HPP

#include <array>
#include <cmath>
#include <cstdint>
#include <format>
#include <optional>
#include <string>
#include <string_view>
#include <variant>

namespace sea_shell {

// Red, green and blue from 0 to 1.
using color = std::array<float, 3>;

inline constexpr color pale_pearl{1.0F, 0.9F, 0.82F};
inline constexpr color deep_coral{0.86F, 0.24F, 0.34F};

// The colour of a shell, from pale pearl (0) to deep coral (1).
[[nodiscard]] inline color shell_color(float coral) {
    color mixed{};
    for (std::size_t i = 0; i < mixed.size(); ++i) mixed[i] = pale_pearl[i] + (deep_coral[i] - pale_pearl[i]) * coral;
    return mixed;
}

// The colour as 0xRRGGBB.
[[nodiscard]] inline std::uint32_t as_number(const color& value) {
    std::uint32_t number = 0;
    for (const float part : value) {
        // Not a number counts as nothing.
        const float kept = part >= 0.0F ? std::fmin(part, 1.0F) : 0.0F;
        number = number << 8U | static_cast<std::uint32_t>(std::lround(kept * 255.0F));
    }
    return number;
}

enum class temper : std::uint8_t { calm, shy, dramatic };

inline constexpr std::array all_tempers{temper::calm, temper::shy, temper::dramatic};

[[nodiscard]] constexpr const char* name_of(temper value) {
    switch (value) {
        case temper::calm: return "Calm";
        case temper::shy: return "Shy";
        case temper::dramatic: return "Dramatic";
    }
    return "Calm";
}

[[nodiscard]] inline std::optional<temper> temper_named(std::string_view name) {
    for (const temper each : all_tempers) {
        if (name == name_of(each)) return each;
    }
    return std::nullopt;
}

// Something the shell has an opinion on.
namespace moment {
struct greeting {
    bool operator==(const greeting&) const = default;
};
struct sang {
    bool operator==(const sang&) const = default;
};
struct arrived {
    std::string place;
    bool operator==(const arrived&) const = default;
};
// The game does not have what was asked for.
struct unavailable {
    bool operator==(const unavailable&) const = default;
};
struct failed {
    std::string problem;
    bool operator==(const failed&) const = default;
};
}  // namespace moment

using moment_t = std::variant<moment::greeting, moment::sang, moment::arrived, moment::unavailable, moment::failed>;

[[nodiscard]] inline std::string line_for(const moment_t& now, temper mood) {
    struct speaker {
        temper mood;
        std::string operator()(const moment::greeting&) const {
            switch (mood) {
                case temper::calm: return "Hello. Can you hear the sea?";
                case temper::shy: return "Oh! I... hello. Don't look too closely.";
                case temper::dramatic: return "You found me! Of all the shells on all the shores!";
            }
            return {};
        }
        std::string operator()(const moment::sang&) const {
            switch (mood) {
                case temper::calm: return "Hear that? The whole sea, right there.";
                case temper::shy: return "Was that... too loud?";
                case temper::dramatic: return "THE OCEAN SINGS THROUGH ME!";
            }
            return {};
        }
        std::string operator()(const moment::arrived& here) const {
            switch (mood) {
                case temper::calm: return std::format("We are in {}. Lovely and quiet.", here.place);
                case temper::shy: return std::format("{}... so many people.", here.place);
                case temper::dramatic: return std::format("{}! The tides whispered of it!", here.place);
            }
            return {};
        }
        std::string operator()(const moment::unavailable&) const { return "This version of the game won't let me do that."; }
        std::string operator()(const moment::failed& what) const { return std::format("That cracked me a little: {}", what.problem); }
    };
    return std::visit(speaker{mood}, now);
}

}  // namespace sea_shell

#endif  // SEASHELL_SHELL_HPP
