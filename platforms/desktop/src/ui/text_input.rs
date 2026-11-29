use gpui::{
    div, prelude::*, px, ClipboardItem, Context, EventEmitter, FocusHandle, Focusable, KeyDownEvent,
    MouseButton, MouseDownEvent, SharedString, Window,
};

use crate::theme::Theme;

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum TextInputEvent {
    Changed(String),
    Submit(String),
    Escape,
}

pub struct TextInput {
    focus_handle: FocusHandle,
    value: String,
    placeholder: SharedString,
    masked: bool,
    disabled: bool,
    theme: Theme,
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TextInput {
    pub fn new(
        placeholder: impl Into<SharedString>,
        masked: bool,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            value: String::new(),
            placeholder: placeholder.into(),
            masked,
            disabled: false,
            theme,
        }
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn set_value(&mut self, value: impl Into<String>, cx: &mut Context<Self>) {
        self.value = value.into();
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.value.clear();
        cx.notify();
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        cx.notify();
    }

    pub fn set_placeholder(&mut self, placeholder: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    fn on_mouse_down(
        &mut self,
        _event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.disabled {
            window.focus(&self.focus_handle, cx);
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let ks = &event.keystroke;
        let ctrl_or_cmd = ks.modifiers.control || ks.modifiers.platform;

        if ctrl_or_cmd {
            match ks.key.as_str() {
                "v" => {
                    if let Some(item) = cx.read_from_clipboard() {
                        if let Some(text) = item.text() {
                            let clean = text.replace(['\r', '\n'], " ");
                            self.value.push_str(&clean);
                            cx.emit(TextInputEvent::Changed(self.value.clone()));
                            cx.notify();
                        }
                    }
                    return;
                }
                "c" => {
                    if !self.masked && !self.value.is_empty() {
                        cx.write_to_clipboard(ClipboardItem::new_string(self.value.clone()));
                    }
                    return;
                }
                "u" => {
                    self.value.clear();
                    cx.emit(TextInputEvent::Changed(self.value.clone()));
                    cx.notify();
                    return;
                }
                _ => return,
            }
        }

        match ks.key.as_str() {
            "backspace" => {
                self.value.pop();
                cx.emit(TextInputEvent::Changed(self.value.clone()));
                cx.notify();
            }
            "enter" => {
                cx.emit(TextInputEvent::Submit(self.value.clone()));
            }
            "escape" => {
                cx.emit(TextInputEvent::Escape);
            }
            "space" => {
                self.value.push(' ');
                cx.emit(TextInputEvent::Changed(self.value.clone()));
                cx.notify();
            }
            _ => {
                if let Some(ch) = ks.key_char.as_deref() {
                    if !ch.is_empty() && !ch.chars().any(|c| c.is_control()) {
                        self.value.push_str(ch);
                        cx.emit(TextInputEvent::Changed(self.value.clone()));
                        cx.notify();
                    }
                } else if ks.key.len() == 1 && !ks.modifiers.alt {
                    self.value.push_str(&ks.key);
                    cx.emit(TextInputEvent::Changed(self.value.clone()));
                    cx.notify();
                }
            }
        }
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_focused = self.focus_handle.is_focused(window);
        let t = self.theme;
        let display = if self.value.is_empty() {
            None
        } else if self.masked {
            Some("•".repeat(self.value.chars().count()))
        } else {
            Some(self.value.clone())
        };

        let border_color = if is_focused {
            t.primary
        } else {
            t.border
        };

        div()
            .track_focus(&self.focus_handle)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_key_down(cx.listener(Self::on_key_down))
            .w_full()
            .min_h(px(38.0))
            .px(px(12.0))
            .py(px(8.0))
            .border_1()
            .border_color(border_color)
            .bg(if self.disabled { t.surface_2 } else { t.surface_1 })
            .text_sm()
            .flex()
            .items_center()
            .cursor_text()
            .child(match display {
                Some(text) => div()
                    .flex()
                    .items_center()
                    .text_color(t.ink)
                    .child(text)
                    .when(is_focused && !self.disabled, |el| {
                        el.child(
                            div()
                                .ml(px(1.0))
                                .w(px(1.5))
                                .h(px(16.0))
                                .bg(t.primary),
                        )
                    }),
                None => div()
                    .flex()
                    .items_center()
                    .text_color(t.ink_muted)
                    .when(is_focused && !self.disabled, |el| {
                        el.child(
                            div()
                                .mr(px(2.0))
                                .w(px(1.5))
                                .h(px(16.0))
                                .bg(t.primary),
                        )
                    })
                    .child(self.placeholder.clone()),
            })
    }
}