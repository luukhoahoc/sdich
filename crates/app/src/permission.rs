//! The first screen on macOS: sdich asks for the Accessibility permission and notices when it has
//! it.

use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::*;
use sdich_platform::macos::{ask_permission, is_allowed};

use crate::text::tr;

const SETTINGS: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";

/// Draws the window again as soon as the user gives the permission.
pub fn watch<V: 'static>(cx: &mut Context<V>) {
    if is_allowed() {
        return;
    }
    cx.spawn(async move |view, cx| {
        while !is_allowed() {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            // The window is closed.
            if view.update(cx, |_, _| ()).is_err() {
                return;
            }
        }
        let _ = view.update(cx, |_, cx| cx.notify());
    })
    .detach();
}

pub fn screen(cx: &App) -> Div {
    let steps = [
        tr("1. Press the button below.", "1. Bấm nút bên dưới."),
        tr(
            "2. Turn on sdich in the list.",
            "2. Bật công tắc của sdich trong danh sách.",
        ),
        tr(
            "3. Come back here. sdich notices it, without a restart.",
            "3. Quay lại đây. sdich tự nhận ra, không cần mở lại.",
        ),
    ];
    let muted = cx.theme().muted_foreground;
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap_3()
        .p_8()
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::SEMIBOLD)
                .child(tr("sdich needs one permission", "sdich cần một quyền")),
        )
        .child(div().max_w(px(440.0)).text_center().text_color(muted).child(tr(
            "To read the text you select and to paste the translation over it, macOS asks you to \
             allow sdich under Accessibility.",
            "Để đọc chữ bạn bôi đen và dán bản dịch đè lên, macOS cần bạn cho phép sdich trong mục \
             Trợ năng (Accessibility).",
        )))
        .child(v_flex().gap_1().py_2().children(steps))
        .child(
            Button::new("open-accessibility")
                .primary()
                .label(tr("Open Accessibility settings", "Mở cài đặt Trợ năng"))
                .on_click(|_, _, cx| {
                    // Also puts sdich in the list.
                    ask_permission();
                    cx.open_url(SETTINGS);
                }),
        )
        .child(div().max_w(px(440.0)).text_center().text_sm().text_color(muted).child(tr(
            "On already, and still not working? Take sdich out of the list and add it again.",
            "Đã bật rồi mà vẫn không chạy? Xoá sdich khỏi danh sách rồi thêm lại.",
        )))
}
