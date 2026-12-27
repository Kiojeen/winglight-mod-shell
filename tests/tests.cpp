// The shell's tests, on the computer that builds it: cmake -S . -B build/tests && cmake --build build/tests && ctest --test-dir build/tests
#include <atomic>
#include <cmath>
#include <cstdio>
#include <filesystem>
#include <format>
#include <fstream>
#include <functional>
#include <limits>
#include <source_location>
#include <string>
#include <string_view>
#include <unistd.h>
#include <utility>
#include <vector>

#include "game.hpp"
#include "settings.hpp"
#include "shell.hpp"

namespace {

using namespace sea_shell;

int failures = 0;

void expect(bool holds, std::string_view what = {}, std::source_location where = std::source_location::current()) {
    if (holds) return;
    ++failures;
    std::fprintf(stderr, "%s:%u: failed %.*s\n", where.file_name(), static_cast<unsigned>(where.line()), static_cast<int>(what.size()),
                 what.data());
}

// What is read from a file with this text.
settings read(const std::string& text) {
    static std::atomic<unsigned> count{0};
    const auto file = std::filesystem::temp_directory_path() / std::format("seashell-{}-{}", getpid(), count++);
    std::ofstream(file, std::ios::binary) << text;
    const settings kept = settings::read(skymod::settings{file});
    std::filesystem::remove(file);
    return kept;
}

// shell.hpp

void the_shell_goes_from_pearl_to_coral() {
    expect(shell_color(0.0F) == pale_pearl);
    const color deep = shell_color(1.0F);
    for (std::size_t i = 0; i < deep.size(); ++i) expect(std::fabs(deep[i] - deep_coral[i]) < 1e-6F);
}

void colors_become_numbers() {
    expect(as_number({1.0F, 0.5F, 0.0F}) == 0xFF8000);
    expect(as_number({9.0F, -1.0F, std::numeric_limits<float>::quiet_NaN()}) == 0xFF0000);
}

void tempers_are_found_by_name() {
    for (const temper each : all_tempers) expect(temper_named(name_of(each)) == each, name_of(each));
    expect(!temper_named("Sleepy"));
}

void the_place_is_part_of_the_line() {
    for (const temper each : all_tempers) {
        const auto line = line_for(moment::arrived{"Dawn"}, each);
        expect(line.contains("Dawn"), line);
    }
}

// game.hpp

const request_t song{request::song{{1.0F, 0.45F, 0.2F}}};

void the_call_is_checked_before_it_is_made() {
    const auto script = script_for(song);
    expect(script.find("sky.can") < script.find("sky.start"), script);
    expect(script.contains("sky.can") && script_for(request::place{}).starts_with("if not sky"));
}

void the_color_becomes_a_lua_table() {
    const auto script = script_for(song);
    expect(script.contains("color = {1, 0.45, 0.2}"), script);
}

void answers_become_moments() {
    expect(outcome_of(request::place{}, {.ok = true, .text = "Dawn"}) == moment_t{moment::arrived{"Dawn"}});
    expect(outcome_of(song, {.ok = true, .text = ""}) == moment_t{moment::sang{}});
    expect(outcome_of(song, {.ok = true, .text = "unavailable"}) == moment_t{moment::unavailable{}});
    const skymod::lua_answer broken{.ok = false, .text = "script:1: no\nstack traceback:\n\tin main chunk"};
    expect(outcome_of(song, broken) == moment_t{moment::failed{"no"}});
}

// settings.hpp

void what_version_0_1_0_wrote_can_be_read() {
    const auto text = "name = Lady = Whorl \xF0\x9F\x90\x9A\ntemper = Dramatic\ncoral = 0.123\nshow_picture = false\nsize = 64\nsongs = 42\n";
    const settings expected{.name = "Lady = Whorl \xF0\x9F\x90\x9A",
                            .mood = temper::dramatic,
                            .coral = 0.123F,
                            .show_picture = false,
                            .size = 64,
                            .songs = 42};
    expect(read(text) == expected);
}

void nonsense_is_skipped() {
    expect(read("?\ntemper = Sleepy\ncoral = NaN\nsongs = -1\nsize = big\nspirals = 10\nname = Bo") == settings{.name = "Bo"});
}

void numbers_stay_in_range() {
    const auto kept = read("coral = 7\nsize = 100000");
    expect(kept.coral == 1.0F && kept.size == largest);
}

void what_is_written_is_read_back() {
    const auto file = std::filesystem::temp_directory_path() / std::format("seashell-{}-written", getpid());
    const settings written{.name = "Nautilus", .mood = temper::shy, .coral = 0.75F, .show_picture = false, .size = 96, .songs = 7};
    skymod::settings out{file};
    written.write(out);
    out.save();
    expect(settings::read(skymod::settings{file}) == written);
    std::filesystem::remove(file);
}

}  // namespace

int main() {
    const std::vector<std::pair<const char*, std::function<void()>>> tests{
        {"the_shell_goes_from_pearl_to_coral", the_shell_goes_from_pearl_to_coral},
        {"colors_become_numbers", colors_become_numbers},
        {"tempers_are_found_by_name", tempers_are_found_by_name},
        {"the_place_is_part_of_the_line", the_place_is_part_of_the_line},
        {"the_call_is_checked_before_it_is_made", the_call_is_checked_before_it_is_made},
        {"the_color_becomes_a_lua_table", the_color_becomes_a_lua_table},
        {"answers_become_moments", answers_become_moments},
        {"what_version_0_1_0_wrote_can_be_read", what_version_0_1_0_wrote_can_be_read},
        {"nonsense_is_skipped", nonsense_is_skipped},
        {"numbers_stay_in_range", numbers_stay_in_range},
        {"what_is_written_is_read_back", what_is_written_is_read_back},
    };
    for (const auto& [name, test] : tests) {
        const int before = failures;
        try {
            test();
        } catch (const std::exception& problem) {
            ++failures;
            std::fprintf(stderr, "%s threw: %s\n", name, problem.what());
        }
        std::printf("%s %s\n", failures == before ? "ok  " : "FAIL", name);
    }
    std::printf("%zu tests, %d failed\n", tests.size(), failures);
    return failures == 0 ? 0 : 1;
}
