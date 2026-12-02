use gpui::{
    App, Application, Bounds, Context, FocusHandle, FontWeight, KeyDownEvent, Modifiers,
    TitlebarOptions, Window, WindowAppearance, WindowBounds, WindowOptions, div, prelude::*, px,
    rgb, size,
};
use std::{cell::RefCell, error::Error, rc::Rc};
use touhou_wasd::remapping::RemappingService;
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

const WINDOW_TITLE: &str = "Touhou WASD";
const WINDOW_WIDTH: f32 = 260.0;
const WINDOW_HEIGHT: f32 = 112.0;
const INITIAL_REMAPPING_ENABLED: bool = true;

struct ControlPanel {
    remapping_enabled: bool,
    remapping_service: Rc<RefCell<Option<RemappingService>>>,
    focus_handle: FocusHandle,
}

impl ControlPanel {
    fn toggle(&mut self, cx: &mut Context<Self>) {
        self.remapping_enabled = !self.remapping_enabled;
        if let Some(service) = self.remapping_service.borrow().as_ref() {
            service.set_enabled(self.remapping_enabled);
        }
        cx.notify();
    }
}

impl Render for ControlPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let window_bg = if is_dark {
            rgb(0x202020)
        } else {
            rgb(0xf3f3f3)
        };
        let (button_bg, hover_bg, active_bg, border_color, text_color) = if self.remapping_enabled {
            if is_dark {
                (
                    rgb(0xc42b1c),
                    rgb(0xd63b2c),
                    rgb(0xa82316),
                    rgb(0xe0584b),
                    rgb(0xffffff),
                )
            } else {
                (
                    rgb(0xc42b1c),
                    rgb(0xb02619),
                    rgb(0x9a2115),
                    rgb(0x9a2115),
                    rgb(0xffffff),
                )
            }
        } else if is_dark {
            (
                rgb(0x2d2d2d),
                rgb(0x383838),
                rgb(0x272727),
                rgb(0x454545),
                rgb(0xf3f3f3),
            )
        } else {
            (
                rgb(0xffffff),
                rgb(0xf9f9f9),
                rgb(0xefefef),
                rgb(0xd1d1d1),
                rgb(0x1b1b1b),
            )
        };

        div()
            .size_full()
            .p(px(24.0))
            .bg(window_bg)
            .flex()
            .items_center()
            .justify_center()
            .font_family("Segoe UI")
            .child(
                div()
                    .id("remapping-toggle")
                    .track_focus(&self.focus_handle)
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(border_color)
                    .bg(button_bg)
                    .text_color(text_color)
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover_bg))
                    .active(move |style| style.bg(active_bg))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.focus_handle.focus(window);
                        this.toggle(cx);
                    }))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                        if !event.is_held
                            && event.keystroke.modifiers == Modifiers::none()
                            && matches!(event.keystroke.key.as_str(), "space" | "enter")
                        {
                            this.toggle(cx);
                        }
                    }))
                    .child(if self.remapping_enabled {
                        "Remap: ON"
                    } else {
                        "Remap: OFF"
                    }),
            )
    }
}

/// GUI のトグルをサービスへ接続し、ウィンドウを閉じるまでイベントループを実行する。
pub fn run() -> Result<(), Box<dyn Error>> {
    // リマップサービスを先に起動し、失敗時はウィンドウを開かずにエラーを返す。
    let remapping_service = Rc::new(RefCell::new(Some(RemappingService::start()?)));
    let startup_error = Rc::new(RefCell::new(None::<String>));

    Application::new().run({
        let remapping_service = Rc::clone(&remapping_service);
        let startup_error = Rc::clone(&startup_error);
        move |cx: &mut App| {
            cx.on_window_closed({
                let remapping_service = Rc::clone(&remapping_service);
                move |cx| {
                    if cx.windows().is_empty() {
                        if let Some(service) = remapping_service.borrow().as_ref() {
                            service.set_enabled(false);
                        }
                        cx.quit();
                    }
                }
            })
            .detach();

            let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
            let window_options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(WINDOW_TITLE.into()),
                    appears_transparent: false,
                    ..Default::default()
                }),
                is_resizable: false,
                is_minimizable: true,
                ..Default::default()
            };

            match cx.open_window(window_options, |window, cx| {
                cx.new(|cx| {
                    let focus_handle = cx.focus_handle();
                    focus_handle.focus(window);
                    ControlPanel {
                        remapping_enabled: INITIAL_REMAPPING_ENABLED,
                        remapping_service: Rc::clone(&remapping_service),
                        focus_handle,
                    }
                })
            }) {
                Ok(_) => {
                    if let Some(service) = remapping_service.borrow().as_ref() {
                        service.set_enabled(INITIAL_REMAPPING_ENABLED);
                    }
                    cx.activate(true);
                }
                Err(error) => {
                    *startup_error.borrow_mut() = Some(error.to_string());
                    cx.quit();
                }
            }
        }
    });

    // イベントループ終了後にサービスを破棄し、押下中のキー解放とフック解除を完了させる。
    if let Some(service) = remapping_service.borrow_mut().take() {
        service.set_enabled(false);
        drop(service);
    }

    if let Some(error) = startup_error.borrow_mut().take() {
        return Err(error.into());
    }

    Ok(())
}

/// GUI の初期化に失敗した場合も通知できるよう、GPUI を使わず Win32 ダイアログでエラーを表示する。
pub fn show_error(message: &str) {
    let message: Vec<u16> = format!("Touhou WASD を起動できませんでした。\n\n{message}")
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let title: Vec<u16> = WINDOW_TITLE.encode_utf16().chain(Some(0)).collect();
    // 安全性: 両方の文字列は NUL 終端されており、ダイアログ表示中も有効である。
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}
