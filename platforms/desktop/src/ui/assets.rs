use std::borrow::Cow;
use gpui::prelude::*;
use gpui::{div, px, rgb, svg, AssetSource, IntoElement, ParentElement, Rgba, SharedString, Styled, Svg};
pub struct OrangAssets;
impl AssetSource for OrangAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let bytes: Option<Cow<'static, [u8]>> = match path {
            "icon.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icon.svg"))),
            "icons/arrow-left.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/arrow-left.svg"))),
            "icons/at-sign.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/at-sign.svg"))),
            "icons/badge-check.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/badge-check.svg"))),
            "icons/ban.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/ban.svg"))),
            "icons/bell-off.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/bell-off.svg"))),
            "icons/bell.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/bell.svg"))),
            "icons/calculator.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/calculator.svg"))),
            "icons/cat.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/cat.svg"))),
            "icons/check-check.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/check-check.svg"))),
            "icons/check.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/check.svg"))),
            "icons/chess.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/chess.svg"))),
            "icons/chevron-down.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/chevron-down.svg"))),
            "icons/chevron-left.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/chevron-left.svg"))),
            "icons/chevron-right.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/chevron-right.svg"))),
            "icons/circle-alert.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/circle-alert.svg"))),
            "icons/circle-check.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/circle-check.svg"))),
            "icons/clock.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/clock.svg"))),
            "icons/code-2.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/code-2.svg"))),
            "icons/compass.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/compass.svg"))),
            "icons/copy.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/copy.svg"))),
            "icons/cpu.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/cpu.svg"))),
            "icons/crown.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/crown.svg"))),
            "icons/download.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/download.svg"))),
            "icons/droplet.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/droplet.svg"))),
            "icons/external-link.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/external-link.svg"))),
            "icons/eye-off.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/eye-off.svg"))),
            "icons/eye.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/eye.svg"))),
            "icons/file-text.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/file-text.svg"))),
            "icons/file.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/file.svg"))),
            "icons/flame.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/flame.svg"))),
            "icons/folder.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/folder.svg"))),
            "icons/gamepad-2.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/gamepad-2.svg"))),
            "icons/gem.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/gem.svg"))),
            "icons/globe.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/globe.svg"))),
            "icons/hash.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/hash.svg"))),
            "icons/headphone-off.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/headphone-off.svg"))),
            "icons/headphones.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/headphones.svg"))),
            "icons/heart.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/heart.svg"))),
            "icons/image.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/image.svg"))),
            "icons/inbox.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/inbox.svg"))),
            "icons/info.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/info.svg"))),
            "icons/key-round.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/key-round.svg"))),
            "icons/layers.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/layers.svg"))),
            "icons/leaf.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/leaf.svg"))),
            "icons/link-2.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/link-2.svg"))),
            "icons/link.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/link.svg"))),
            "icons/list-todo.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/list-todo.svg"))),
            "icons/lock-open.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/lock-open.svg"))),
            "icons/lock.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/lock.svg"))),
            "icons/log-out.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/log-out.svg"))),
            "icons/mail.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/mail.svg"))),
            "icons/megaphone.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/megaphone.svg"))),
            "icons/menu.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/menu.svg"))),
            "icons/message-square.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/message-square.svg"))),
            "icons/mic-off.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/mic-off.svg"))),
            "icons/mic.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/mic.svg"))),
            "icons/monitor.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/monitor.svg"))),
            "icons/moon.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/moon.svg"))),
            "icons/more-horizontal.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/more-horizontal.svg"))),
            "icons/mushroom.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/mushroom.svg"))),
            "icons/music.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/music.svg"))),
            "icons/palette.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/palette.svg"))),
            "icons/paperclip.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/paperclip.svg"))),
            "icons/pencil.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/pencil.svg"))),
            "icons/phone-off.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/phone-off.svg"))),
            "icons/phone.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/phone.svg"))),
            "icons/pin.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/pin.svg"))),
            "icons/plug.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/plug.svg"))),
            "icons/plus.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/plus.svg"))),
            "icons/provider-apple.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/provider-apple.svg"))),
            "icons/provider-discord.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/provider-discord.svg"))),
            "icons/provider-facebook.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/provider-facebook.svg"))),
            "icons/provider-google.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/provider-google.svg"))),
            "icons/provider-microsoft.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/provider-microsoft.svg"))),
            "icons/provider-proton.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/provider-proton.svg"))),
            "icons/qr-code.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/qr-code.svg"))),
            "icons/refresh-cw.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/refresh-cw.svg"))),
            "icons/reply.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/reply.svg"))),
            "icons/rocket.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/rocket.svg"))),
            "icons/search.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/search.svg"))),
            "icons/send.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/send.svg"))),
            "icons/settings.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/settings.svg"))),
            "icons/shield-alert.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/shield-alert.svg"))),
            "icons/shield-check.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/shield-check.svg"))),
            "icons/shield.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/shield.svg"))),
            "icons/skull.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/skull.svg"))),
            "icons/sliders-horizontal.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/sliders-horizontal.svg"))),
            "icons/smartphone.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/smartphone.svg"))),
            "icons/smile.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/smile.svg"))),
            "icons/sparkles.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/sparkles.svg"))),
            "icons/star.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/star.svg"))),
            "icons/sun.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/sun.svg"))),
            "icons/sword.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/sword.svg"))),
            "icons/swords.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/swords.svg"))),
            "icons/terminal.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/terminal.svg"))),
            "icons/trash-2.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/trash-2.svg"))),
            "icons/trophy.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/trophy.svg"))),
            "icons/user-check.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/user-check.svg"))),
            "icons/user-minus.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/user-minus.svg"))),
            "icons/user-plus.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/user-plus.svg"))),
            "icons/users.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/users.svg"))),
            "icons/video.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/video.svg"))),
            "icons/volume-2.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/volume-2.svg"))),
            "icons/wifi-off.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/wifi-off.svg"))),
            "icons/wifi.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/wifi.svg"))),
            "icons/wrench.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/wrench.svg"))),
            "icons/x.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/x.svg"))),
            "icons/zap.svg" => Some(Cow::Borrowed(include_bytes!("../../assets/icons/zap.svg"))),
            "badges/beta.svg" => Some(Cow::Borrowed(include_bytes!("../../../web/public/badges/beta.svg"))),
            "badges/bonfire.svg" => Some(Cow::Borrowed(include_bytes!("../../../web/public/badges/bonfire.svg"))),
            "badges/bot.svg" => Some(Cow::Borrowed(include_bytes!("../../../web/public/badges/bot.svg"))),
            "badges/bughunter.svg" => Some(Cow::Borrowed(include_bytes!("../../../web/public/badges/bughunter.svg"))),
            "badges/contributor.svg" => Some(Cow::Borrowed(include_bytes!("../../../web/public/badges/contributor.svg"))),
            "badges/developer.svg" => Some(Cow::Borrowed(include_bytes!("../../../web/public/badges/developer.svg"))),
            "badges/founder.svg" => Some(Cow::Borrowed(include_bytes!("../../../web/public/badges/founder.svg"))),
            "orangchat.png" => Some(Cow::Borrowed(include_bytes!("../../assets/orangchat.png"))),
            _ => None,
        };
        Ok(bytes)
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let items = match path {
            "icons" => vec![SharedString::from("icons/arrow-left.svg"), SharedString::from("icons/at-sign.svg"), SharedString::from("icons/badge-check.svg"), SharedString::from("icons/ban.svg"), SharedString::from("icons/bell-off.svg"), SharedString::from("icons/bell.svg"), SharedString::from("icons/calculator.svg"), SharedString::from("icons/cat.svg"), SharedString::from("icons/check-check.svg"), SharedString::from("icons/check.svg"), SharedString::from("icons/chess.svg"), SharedString::from("icons/chevron-down.svg"), SharedString::from("icons/chevron-left.svg"), SharedString::from("icons/chevron-right.svg"), SharedString::from("icons/circle-alert.svg"), SharedString::from("icons/circle-check.svg"), SharedString::from("icons/clock.svg"), SharedString::from("icons/code-2.svg"), SharedString::from("icons/compass.svg"), SharedString::from("icons/copy.svg"), SharedString::from("icons/cpu.svg"), SharedString::from("icons/crown.svg"), SharedString::from("icons/download.svg"), SharedString::from("icons/droplet.svg"), SharedString::from("icons/external-link.svg"), SharedString::from("icons/eye-off.svg"), SharedString::from("icons/eye.svg"), SharedString::from("icons/file-text.svg"), SharedString::from("icons/file.svg"), SharedString::from("icons/flame.svg"), SharedString::from("icons/folder.svg"), SharedString::from("icons/gamepad-2.svg"), SharedString::from("icons/gem.svg"), SharedString::from("icons/globe.svg"), SharedString::from("icons/hash.svg"), SharedString::from("icons/headphone-off.svg"), SharedString::from("icons/headphones.svg"), SharedString::from("icons/heart.svg"), SharedString::from("icons/image.svg"), SharedString::from("icons/inbox.svg"), SharedString::from("icons/info.svg"), SharedString::from("icons/key-round.svg"), SharedString::from("icons/layers.svg"), SharedString::from("icons/leaf.svg"), SharedString::from("icons/link-2.svg"), SharedString::from("icons/link.svg"), SharedString::from("icons/list-todo.svg"), SharedString::from("icons/lock-open.svg"), SharedString::from("icons/lock.svg"), SharedString::from("icons/log-out.svg"), SharedString::from("icons/mail.svg"), SharedString::from("icons/megaphone.svg"), SharedString::from("icons/menu.svg"), SharedString::from("icons/message-square.svg"), SharedString::from("icons/mic-off.svg"), SharedString::from("icons/mic.svg"), SharedString::from("icons/monitor.svg"), SharedString::from("icons/moon.svg"), SharedString::from("icons/more-horizontal.svg"), SharedString::from("icons/mushroom.svg"), SharedString::from("icons/music.svg"), SharedString::from("icons/palette.svg"), SharedString::from("icons/paperclip.svg"), SharedString::from("icons/pencil.svg"), SharedString::from("icons/phone-off.svg"), SharedString::from("icons/phone.svg"), SharedString::from("icons/pin.svg"), SharedString::from("icons/plug.svg"), SharedString::from("icons/plus.svg"), SharedString::from("icons/provider-apple.svg"), SharedString::from("icons/provider-discord.svg"), SharedString::from("icons/provider-facebook.svg"), SharedString::from("icons/provider-google.svg"), SharedString::from("icons/provider-microsoft.svg"), SharedString::from("icons/provider-proton.svg"), SharedString::from("icons/qr-code.svg"), SharedString::from("icons/refresh-cw.svg"), SharedString::from("icons/reply.svg"), SharedString::from("icons/rocket.svg"), SharedString::from("icons/search.svg"), SharedString::from("icons/send.svg"), SharedString::from("icons/settings.svg"), SharedString::from("icons/shield-alert.svg"), SharedString::from("icons/shield-check.svg"), SharedString::from("icons/shield.svg"), SharedString::from("icons/skull.svg"), SharedString::from("icons/sliders-horizontal.svg"), SharedString::from("icons/smartphone.svg"), SharedString::from("icons/smile.svg"), SharedString::from("icons/sparkles.svg"), SharedString::from("icons/star.svg"), SharedString::from("icons/sun.svg"), SharedString::from("icons/sword.svg"), SharedString::from("icons/swords.svg"), SharedString::from("icons/terminal.svg"), SharedString::from("icons/trash-2.svg"), SharedString::from("icons/trophy.svg"), SharedString::from("icons/user-check.svg"), SharedString::from("icons/user-minus.svg"), SharedString::from("icons/user-plus.svg"), SharedString::from("icons/users.svg"), SharedString::from("icons/video.svg"), SharedString::from("icons/volume-2.svg"), SharedString::from("icons/wifi-off.svg"), SharedString::from("icons/wifi.svg"), SharedString::from("icons/wrench.svg"), SharedString::from("icons/x.svg"), SharedString::from("icons/zap.svg")],
            "badges" => vec![SharedString::from("badges/beta.svg"), SharedString::from("badges/bonfire.svg"), SharedString::from("badges/bot.svg"), SharedString::from("badges/bughunter.svg"), SharedString::from("badges/contributor.svg"), SharedString::from("badges/developer.svg"), SharedString::from("badges/founder.svg")],
            _ => vec![SharedString::from("icon.svg")],
        };
        Ok(items)
    }
}

pub fn icon(name: &str, size_px: f32, color: Rgba) -> Svg {
    svg()
        .path(SharedString::from(format!("icons/{name}.svg")))
        .size(px(size_px))
        .text_color(color)
}

pub fn app_logo(size: f32) -> impl IntoElement {
    gpui::img("orangchat.png").size(px(size))
}

const BADGE_ORDER: [&str; 7] = ["beta", "founder", "developer", "bughunter", "contributor", "bonfire", "bot"];

pub fn badge_row(badges: &[String], bg: gpui::Hsla, border: gpui::Hsla) -> impl IntoElement {
    let icons: Vec<_> = BADGE_ORDER
        .iter()
        .filter(|slug| badges.iter().any(|b| b == **slug))
        .map(|slug| {
            gpui::img(SharedString::from(format!("badges/{slug}.svg")))
                .size(px(20.))
                .flex_shrink_0()
        })
        .collect();
    div().when(!icons.is_empty(), |row| {
        row.px(px(6.))
            .py(px(4.))
            .bg(bg)
            .border_1()
            .border_color(border)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .children(icons)
    })
}

pub fn role_icon_name(id: &str) -> &'static str {
    match id {
        "crown" => "crown",
        "shield" => "shield",
        "sword" => "sword",
        "star" => "star",
        "flame" => "flame",
        "bolt" => "zap",
        "gem" => "gem",
        "heart" => "heart",
        "code" => "code-2",
        "wrench" => "wrench",
        "megaphone" => "megaphone",
        "music" => "music",
        "gamepad" => "gamepad-2",
        "skull" => "skull",
        "rocket" => "rocket",
        "leaf" => "leaf",
        "eye" => "eye",
        "lock" => "lock",
        "sparkles" => "sparkles",
        "trophy" => "trophy",
        _ => "shield",
    }
}

pub fn community_tag_icon_name(id: &str) -> &'static str {
    match id {
        "leaf" => "leaf",
        "sword" => "sword",
        "heart" => "heart",
        "flame" => "flame",
        "drop" => "droplet",
        "skull" => "skull",
        "moon" => "moon",
        "bolt" => "zap",
        "star" => "star",
        "mushroom" => "mushroom",
        "crown" => "crown",
        "shield" => "shield",
        "gem" => "gem",
        "cat" => "cat",
        "gamepad" => "gamepad-2",
        "rocket" => "rocket",
        _ => "star",
    }
}

pub fn provider_icon_name(id: &str) -> &'static str {
    match id {
        "google" => "provider-google",
        "discord" => "provider-discord",
        "microsoft" => "provider-microsoft",
        "apple" => "provider-apple",
        "facebook" => "provider-facebook",
        "proton" => "provider-proton",
        _ => "globe",
    }
}

pub fn render_profile_effect_overlay(effect: &str) -> Option<gpui::Div> {
    use gpui::{relative, Animation, AnimationExt};
    use std::{f32::consts::TAU, time::Duration};

    let (kind, count, seconds) = match effect {
        "embers" => ("embers", 16, 4.6),
        "sakura" => ("sakura", 10, 6.2),
        "neon-rain" => ("neon-rain", 12, 1.8),
        "aurora" => ("aurora", 3, 8.0),
        "matrix" => ("matrix", 14, 4.0),
        "starfield" => ("starfield", 16, 3.0),
        "glitch" => ("glitch", 5, 3.8),
        _ => return None,
    };
    let layer = div().absolute().inset_0().overflow_hidden();
    Some(layer.children((0..count).map(|i: usize| {
        let x = (i as f32 + 0.35) / count as f32;
        let offset = (i as f32 * 0.618 + 0.28).fract();
        let particle = div().absolute().left(relative(x));
        let particle = match kind {
            "matrix" => particle.text_size(px(10.)).line_height(px(11.)).font_family("monospace")
                .text_color(rgb(0x4ade80)).child(if i % 2 == 0 { "0\n7\n1\n9\n4\nｱ" } else { "9\n2\n0\n5\nﾐ\nA" }),
            "aurora" => particle.w(relative(0.62)).h(px(38.)).rounded_full()
                .bg(if i == 1 { rgb(0x38bdf8) } else { rgb(0x34d399) }),
            "glitch" => particle.w(relative(0.65)).h(px(2.))
                .bg(if i % 2 == 0 { rgb(0xe879f9) } else { rgb(0x22d3ee) }),
            "starfield" => particle.top(relative((offset * 1.7).fract())).text_size(px(7. + (i % 4) as f32))
                .text_color(rgb(if i % 3 == 0 { 0xfef08a } else { 0xbfdbfe })).child("✦"),
            "neon-rain" => particle.w(px(2.)).h(px(24. + (i % 5) as f32 * 4.)).rounded_full()
                .bg(if i % 3 == 1 { rgb(0xe879f9) } else { rgb(0x22d3ee) }),
            "sakura" => particle.text_size(px(13.)).text_color(rgb(if i % 2 == 0 { 0xfbcfe8 } else { 0xf9a8d4 })).child("❀"),
            _ => particle.size(px(3. + (i % 3) as f32)).rounded_full().bg(rgb(0xff9e2c)),
        };
        let cycle = Duration::from_secs_f32(seconds + (i % 3) as f32 * 0.23);
        particle.with_animation(("profile-effect", i), Animation::new(cycle).repeat().with_max_fps(24.), move |el, tick| {
            let phase = (tick + offset).fract();
            let wave = (phase * TAU).sin();
            let fade = (phase * std::f32::consts::PI).sin();
            match kind {
                "starfield" => el.opacity(0.18 + fade * 0.72),
                "glitch" => el.left(relative(x - 0.25 + wave * 0.1)).top(relative(offset * 0.35))
                    .opacity(if phase > 0.9 { 0.55 } else { 0.04 }),
                "aurora" => el.left(relative(x - 0.22 + wave * 0.22)).top(relative(0.05 + phase.sin() * 0.16)).opacity(0.04 + fade * 0.12),
                "embers" => el.left(relative(x + wave * 0.025)).bottom(relative(phase * 0.85)).opacity(fade * 0.85),
                _ => {
                    let drift = match kind { "neon-rain" => -phase * 0.12, "sakura" => wave * 0.05, _ => 0. };
                    el.left(relative(x + drift)).top(relative(phase * 1.25 - 0.2)).opacity(fade * 0.68)
                }
            }
        })
    })))
}