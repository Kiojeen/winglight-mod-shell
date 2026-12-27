// What the shell remembers, as lines of `name = value` in the data folder.
#ifndef SEASHELL_SETTINGS_HPP
#define SEASHELL_SETTINGS_HPP

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <string>

#include "shell.hpp"
#include "skymod/skymod.hpp"

namespace sea_shell {

// How large the picture can be.
inline constexpr std::int32_t smallest = 48;
inline constexpr std::int32_t largest = 192;

struct settings {
    std::string name{"Pearl"};
    temper mood{temper::calm};
    float coral{0.5F};  // from 0 to 1
    bool show_picture{true};
    std::int32_t size{112};
    std::uint32_t songs{0};

    bool operator==(const settings&) const = default;

    // What is missing or makes no sense is the default: an older or newer version may have written the file.
    [[nodiscard]] static settings read(const skymod::settings& file) {
        const settings usual;
        const float coral = file.get("coral", usual.coral);
        return {
            .name = file.get("name", usual.name),
            .mood = temper_named(file.get("temper", std::string{})).value_or(usual.mood),
            .coral = std::isfinite(coral) ? std::clamp(coral, 0.0F, 1.0F) : usual.coral,
            .show_picture = file.get("show_picture", usual.show_picture),
            .size = std::clamp(file.get("size", usual.size), smallest, largest),
            .songs = file.get("songs", usual.songs),
        };
    }

    void write(skymod::settings& file) const {
        file.set("name", name);
        file.set("temper", std::string{name_of(mood)});
        file.set("coral", coral);
        file.set("show_picture", show_picture);
        file.set("size", size);
        file.set("songs", songs);
    }
};

}  // namespace sea_shell

#endif  // SEASHELL_SETTINGS_HPP
