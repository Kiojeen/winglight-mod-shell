//! Colours and sizes of Dear ImGui's look, which a mod can change for what it draws.

use std::mem::offset_of;

use crate::raw;
use crate::ui::Ui;

/// A colour of Dear ImGui's look, for [`Ui::push_style_color`]. The same as `SKYMOD_COLOR_...` in `skymod.h`, which
/// are ImGui's `ImGuiCol_` colours under numbers that stay the same when ImGui's change.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
#[allow(missing_docs)]
pub enum StyleColor {
    Text = 0,
    TextDisabled = 1,
    WindowBg = 2,
    ChildBg = 3,
    PopupBg = 4,
    Border = 5,
    BorderShadow = 6,
    FrameBg = 7,
    FrameBgHovered = 8,
    FrameBgActive = 9,
    TitleBg = 10,
    TitleBgActive = 11,
    TitleBgCollapsed = 12,
    MenuBarBg = 13,
    ScrollbarBg = 14,
    ScrollbarGrab = 15,
    ScrollbarGrabHovered = 16,
    ScrollbarGrabActive = 17,
    CheckMark = 18,
    SliderGrab = 19,
    SliderGrabActive = 20,
    Button = 21,
    ButtonHovered = 22,
    ButtonActive = 23,
    Header = 24,
    HeaderHovered = 25,
    HeaderActive = 26,
    Separator = 27,
    SeparatorHovered = 28,
    SeparatorActive = 29,
    ResizeGrip = 30,
    ResizeGripHovered = 31,
    ResizeGripActive = 32,
    InputTextCursor = 33,
    TabHovered = 34,
    Tab = 35,
    TabSelected = 36,
    TabSelectedOverline = 37,
    TabDimmed = 38,
    TabDimmedSelected = 39,
    TabDimmedSelectedOverline = 40,
    PlotLines = 41,
    PlotLinesHovered = 42,
    PlotHistogram = 43,
    PlotHistogramHovered = 44,
    TableHeaderBg = 45,
    TableBorderStrong = 46,
    TableBorderLight = 47,
    TableRowBg = 48,
    TableRowBgAlt = 49,
    TextLink = 50,
    TextSelectedBg = 51,
    TreeLines = 52,
    DragDropTarget = 53,
    DragDropTargetBg = 54,
    UnsavedMarker = 55,
    NavCursor = 56,
    NavWindowingHighlight = 57,
    NavWindowingDimBg = 58,
    ModalWindowDimBg = 59,
}

/// A size of Dear ImGui's look, for [`Ui::push_style_var`]. The same as `SKYMOD_STYLE_...` in `skymod.h`. Lengths are
/// in dp; the loader makes them as large as the screen and the size the user chose need.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum StyleVar {
    /// From 0 to 1.
    Alpha = 0,
    /// From 0 to 1.
    DisabledAlpha = 1,
    /// A length across and one down.
    WindowPadding = 2,
    /// A length.
    WindowRounding = 3,
    /// A length.
    WindowBorderSize = 4,
    /// A length across and one down.
    WindowMinSize = 5,
    /// Fractions across and down, from 0 to 1.
    WindowTitleAlign = 6,
    /// A length.
    ChildRounding = 7,
    /// A length.
    ChildBorderSize = 8,
    /// A length.
    PopupRounding = 9,
    /// A length.
    PopupBorderSize = 10,
    /// A length across and one down.
    FramePadding = 11,
    /// A length.
    FrameRounding = 12,
    /// A length.
    FrameBorderSize = 13,
    /// A length across and one down.
    ItemSpacing = 14,
    /// A length across and one down.
    ItemInnerSpacing = 15,
    /// A length.
    IndentSpacing = 16,
    /// A length across and one down.
    CellPadding = 17,
    /// A length.
    ScrollbarSize = 18,
    /// A length.
    ScrollbarRounding = 19,
    /// A length.
    ScrollbarPadding = 20,
    /// A length.
    GrabMinSize = 21,
    /// A length.
    GrabRounding = 22,
    /// A length.
    ImageBorderSize = 23,
    /// A length.
    TabRounding = 24,
    /// A length.
    TabBorderSize = 25,
    /// A length.
    TabMinWidthBase = 26,
    /// A length.
    TabMinWidthShrink = 27,
    /// A length.
    TabBarBorderSize = 28,
    /// A length.
    TabBarOverlineSize = 29,
    /// An angle in radians.
    TableAngledHeadersAngle = 30,
    /// Fractions across and down, from 0 to 1.
    TableAngledHeadersTextAlign = 31,
    /// A length.
    TreeLinesSize = 32,
    /// A length.
    TreeLinesRounding = 33,
    /// Fractions across and down, from 0 to 1.
    ButtonTextAlign = 34,
    /// Fractions across and down, from 0 to 1.
    SelectableTextAlign = 35,
    /// A length.
    SeparatorTextBorderSize = 36,
    /// Fractions across and down, from 0 to 1.
    SeparatorTextAlign = 37,
    /// A length across and one down.
    SeparatorTextPadding = 38,
}

impl Ui {
    /// Whether the loader can change ImGui's look.
    fn has_style(&self) -> bool {
        self.has(offset_of!(raw::Host, pop_style_var))
    }

    /// Changes a colour of ImGui's look for what is drawn next, until [`Ui::pop_style_color`]: `color` is `0xRRGGBB`
    /// and `alpha` from 0 (clear) to 1. Whatever is left at the end of `draw` is taken back for you. The loader's own
    /// controls ([`Ui::toggle`], [`Ui::pills`], [`Ui::tiles`] and the like) keep their light. An older loader ignores it.
    ///
    /// ```no_run
    /// # fn draw(ui: &skymod::Ui) {
    /// use skymod::StyleColor;
    /// ui.push_style_color(StyleColor::Button, 0xC03030, 1.0);
    /// let stop = ui.button("Stop");
    /// ui.pop_style_color(1);
    /// # }
    /// ```
    pub fn push_style_color(&self, which: StyleColor, color: u32, alpha: f32) {
        if self.has_style() {
            // SAFETY: called while drawing; the loader takes any values.
            unsafe { (self.host.push_style_color)(which as i32, color, alpha) }
        }
    }

    /// Takes back the last `count` colours changed with [`Ui::push_style_color`].
    pub fn pop_style_color(&self, count: usize) {
        if self.has_style() {
            // SAFETY: as above. The loader never takes back more than was changed.
            unsafe { (self.host.pop_style_color)(i32::try_from(count).unwrap_or(i32::MAX)) }
        }
    }

    /// Changes a size of ImGui's look for what is drawn next, until [`Ui::pop_style_var`]. `y` is only for sizes that
    /// take two values, such as [`StyleVar::FramePadding`]. An older loader ignores it.
    pub fn push_style_var(&self, which: StyleVar, x: f32, y: f32) {
        if self.has_style() {
            // SAFETY: as above.
            unsafe { (self.host.push_style_var)(which as i32, x, y) }
        }
    }

    /// Takes back the last `count` sizes changed with [`Ui::push_style_var`].
    pub fn pop_style_var(&self, count: usize) {
        if self.has_style() {
            // SAFETY: as above.
            unsafe { (self.host.pop_style_var)(i32::try_from(count).unwrap_or(i32::MAX)) }
        }
    }

    /// A colour of ImGui's look for only what `content` draws.
    pub fn with_style_color<R>(&self, which: StyleColor, color: u32, alpha: f32, content: impl FnOnce() -> R) -> R {
        struct Back<'a>(&'a Ui);
        impl Drop for Back<'_> {
            fn drop(&mut self) {
                self.0.pop_style_color(1);
            }
        }
        self.push_style_color(which, color, alpha);
        let _back = Back(self);
        content()
    }

    /// A size of ImGui's look for only what `content` draws.
    pub fn with_style_var<R>(&self, which: StyleVar, x: f32, y: f32, content: impl FnOnce() -> R) -> R {
        struct Back<'a>(&'a Ui);
        impl Drop for Back<'_> {
            fn drop(&mut self) {
                self.0.pop_style_var(1);
            }
        }
        self.push_style_var(which, x, y);
        let _back = Back(self);
        content()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::entry::tests::host_with;

    thread_local! {
        static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn calls() -> Vec<String> {
        CALLS.take()
    }

    fn styled(host: &mut raw::Host) {
        unsafe extern "C" fn push_color(which: i32, color: u32, alpha: f32) {
            CALLS.with_borrow_mut(|calls| calls.push(format!("color {which} {color:06X} {alpha}")));
        }
        unsafe extern "C" fn pop_color(count: i32) {
            CALLS.with_borrow_mut(|calls| calls.push(format!("pop color {count}")));
        }
        unsafe extern "C" fn push_var(which: i32, x: f32, y: f32) {
            CALLS.with_borrow_mut(|calls| calls.push(format!("var {which} {x} {y}")));
        }
        unsafe extern "C" fn pop_var(count: i32) {
            CALLS.with_borrow_mut(|calls| calls.push(format!("pop var {count}")));
        }
        host.struct_size = size_of::<raw::Host>() as u32;
        host.push_style_color = push_color;
        host.pop_style_color = pop_color;
        host.push_style_var = push_var;
        host.pop_style_var = pop_var;
    }

    #[test]
    fn style_changes_reach_the_loader_and_are_taken_back() {
        // SAFETY: the test host stands in for the loader during a draw.
        let ui = unsafe { Ui::new(host_with(styled)) };
        let drawn = ui.with_style_color(StyleColor::Button, 0xC03030, 0.5, || {
            ui.with_style_var(StyleVar::FramePadding, 8.0, 4.0, || 7)
        });
        assert_eq!(drawn, 7);
        assert_eq!(calls(), ["color 21 C03030 0.5", "var 11 8 4", "pop var 1", "pop color 1"]);
    }

    #[test]
    fn an_older_loader_is_not_asked_to_change_the_look() {
        // SAFETY: as above. The style functions of this host stop the test if they are called.
        let ui = unsafe { Ui::new(host_with(|host| host.struct_size = offset_of!(raw::Host, use_winglight_style) as u32)) };
        ui.push_style_color(StyleColor::Text, 0xFFFFFF, 1.0);
        ui.pop_style_color(1);
        ui.with_style_var(StyleVar::Alpha, 0.5, 0.0, || {});
        assert!(calls().is_empty());
    }

    #[test]
    fn the_numbers_are_those_of_the_header() {
        assert_eq!(StyleColor::Text as i32, 0);
        assert_eq!(StyleColor::Button as i32, 21);
        assert_eq!(StyleColor::ModalWindowDimBg as i32, 59);
        assert_eq!(StyleVar::Alpha as i32, 0);
        assert_eq!(StyleVar::FrameRounding as i32, 12);
        assert_eq!(StyleVar::SeparatorTextPadding as i32, 38);
    }
}
