use super::*;

#[gpui::test]
fn larger_scale_is_saved_and_grows_the_minimum_window(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let (width, height) = h.min_size();
    h.act(|shelf, _, cx| {
        shelf.toggle_menu(Dropdown::Scale, cx);
        shelf.update_settings(|s| s.scale = 125, cx);
    });
    assert_eq!(h.saved().settings().scale, 125);
    assert_eq!(h.read(|shelf| shelf.menu.open()), None, "picking a scale closes the menu");
    let (wider, taller) = h.min_size();
    assert!((wider - width * 1.25).abs() < 0.01, "{wider} after {width}");
    assert!((taller - height * 1.25).abs() < 0.01, "{taller} after {height}");
}

#[gpui::test]
fn shortcut_recording_validates_and_assigns(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.act(|shelf, _, cx| {
        shelf.toggle_page(Page::Settings, cx);
        shelf.record(Command::Toggle, cx);
    });
    h.render();
    assert_eq!(h.fake.calls().last(), Some(&Call::Capture(true)));
    let held = shortcut(true, VK_CONTROL);
    h.send(Event::Recording(held));
    assert_eq!(h.read(|shelf| shelf.recorder.held()), held);
    h.send(Event::Recorded(Command::Actions.default_shortcut()));
    assert_eq!(h.alert(), Some(fill(tr().shortcut_taken, Command::Actions.label())));
    assert_eq!(h.read(|shelf| shelf.recorder.command()), Some(Command::Toggle));
    let chosen = Shortcut { alt: true, ..shortcut(true, VK_J) };
    h.send(Event::Recorded(chosen));
    assert_eq!(h.read(|shelf| shelf.recorder.command()), None);
    assert!(h.fake.calls().ends_with(&[Call::Capture(false), Call::Bind(Command::Toggle, chosen)]));
    assert_eq!(h.saved().settings().shortcuts.get(Command::Toggle), chosen);
    h.send(Event::Recording(held));
    h.send(Event::Recorded(Command::Toggle.default_shortcut()));
    assert_eq!(h.read(|shelf| shelf.recorder.held()), Shortcut::default());
    assert_eq!(h.saved().settings().shortcuts.get(Command::Toggle), chosen);
    h.act(|shelf, _, cx| {
        shelf.dismiss_notice(crate::shelf::Notice::Alert, cx);
        shelf.record(Command::Toggle, cx);
    });
    h.send(Event::Recorded(chosen));
    assert_eq!(h.alert(), None);
    assert_eq!(h.read(|shelf| shelf.recorder.command()), None);
}

#[gpui::test]
fn the_main_hotkey_is_on_at_first_and_can_be_turned_off(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let main = (Command::Toggle, Command::Toggle.default_shortcut());
    assert_eq!(h.read(|shelf| shelf.store.settings().hotkeys()), [main]);
    h.act(|shelf, _, cx| shelf.switch_hotkey(Command::Toggle, cx));
    assert_eq!(h.fake.calls().last(), Some(&Call::Bind(Command::Toggle, Shortcut::NONE)));
    assert!(h.saved().settings().hotkeys().is_empty(), "it stays off after a restart");
    h.act(|shelf, _, cx| shelf.switch_hotkey(Command::Toggle, cx));
    assert_eq!(h.fake.calls().last(), Some(&Call::Bind(main.0, main.1)));
    assert_eq!(h.saved().settings().hotkeys(), [main]);
}

#[gpui::test]
fn resetting_a_shortcut_that_is_off_turns_it_back_on(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let main = (Command::Toggle, Command::Toggle.default_shortcut());
    h.act(|shelf, _, cx| shelf.toggle_page(Page::Settings, cx));
    h.refresh();
    assert!(h.cx.debug_bounds("shortcut-reset:Toggle").is_none(), "nothing to reset");
    h.act(|shelf, _, cx| shelf.switch_hotkey(Command::Toggle, cx));
    h.refresh();
    assert!(h.cx.debug_bounds("shortcut-reset:Toggle").is_some());
    h.fake.state().busy.push(main.1);
    h.act(|shelf, _, cx| shelf.reset_shortcut(Command::Toggle, cx));
    assert!(h.saved().settings().hotkeys().is_empty(), "a shortcut taken by another app stays off");
    h.fake.state().busy.clear();
    h.act(|shelf, _, cx| shelf.reset_shortcut(Command::Toggle, cx));
    assert_eq!(h.saved().settings().hotkeys(), [main]);
}

#[gpui::test]
fn the_recording_field_keeps_its_width_and_grows_only_for_longer_shortcuts(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let width = |h: &mut Harness| {
        h.refresh();
        f32::from(h.cx.debug_bounds("shortcut:Toggle").expect("the shortcut field").size.width)
    };
    h.act(|shelf, _, cx| {
        shelf.store.settings_mut().shortcuts.set(Command::Toggle, Shortcut { alt: true, ..shortcut(true, VK_SPACE) });
        shelf.toggle_page(Page::Settings, cx);
    });
    let idle = width(&mut h);
    h.act(|shelf, _, cx| shelf.record(Command::Toggle, cx));
    let recording = width(&mut h);
    assert!(recording >= idle, "{recording} after {idle}");
    h.send(Event::Recording(shortcut(true, VK_CONTROL)));
    assert_eq!(width(&mut h), recording, "short keys leave the width alone");
    h.send(Event::Recording(Shortcut { alt: true, shift: true, win: true, ..shortcut(true, VK_SPACE) }));
    assert!(width(&mut h) > recording, "long keys fit in the field");
}

#[gpui::test]
fn the_tooltip_of_the_open_page_button_stays_where_it_appeared(cx: &mut TestAppContext) {
    for (page, button) in [(Page::Settings, "settings"), (Page::Actions, "actions")] {
        let mut h = open(cx, true);
        h.act(|shelf, _, cx| shelf.toggle_page(page, cx));
        let at = h.center(button);
        h.cx.simulate_mouse_move(at, None, Modifiers::default());
        h.elapse(Duration::from_millis(600));
        h.refresh();
        let first = h.cx.debug_bounds("hint").expect("the tooltip");
        h.cx.simulate_mouse_move(point(at.x - px(4.), at.y + px(4.)), None, Modifiers::default());
        h.elapse(Duration::from_millis(600));
        h.refresh();
        assert_eq!(h.cx.debug_bounds("hint"), Some(first), "{button}");
    }
}

#[gpui::test]
fn system_shortcuts_need_modifiers_and_a_free_hotkey(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.act(|shelf, _, cx| {
        shelf.toggle_page(Page::Settings, cx);
        shelf.record(Command::Toggle, cx);
    });
    h.render();
    h.send(Event::Recorded(shortcut(false, VK_Q)));
    assert_eq!(h.alert().as_deref(), Some(tr().shortcut_needs_modifier));
    let busy = shortcut(true, VK_Q);
    h.fake.state().busy.push(busy);
    h.send(Event::Recorded(busy));
    assert_eq!(h.alert(), Some(fill(tr().hotkey_busy, busy.text())));
    assert_eq!(h.saved().settings().shortcuts.get(Command::Toggle), Command::Toggle.default_shortcut());
    h.act(|shelf, _, cx| {
        shelf.toggle_page(Page::Settings, cx);
        shelf.record(Command::Toggle, cx);
    });
    h.render();
    let free = Shortcut { alt: true, ..shortcut(true, VK_T) };
    h.send(Event::Recorded(free));
    assert!(h.fake.calls().contains(&Call::Bind(Command::Toggle, free)));
    assert_eq!(h.saved().settings().shortcuts.get(Command::Toggle), free);
    h.act(|shelf, _, cx| shelf.reset_shortcut(Command::Toggle, cx));
    assert_eq!(h.saved().settings().shortcuts.get(Command::Toggle), Command::Toggle.default_shortcut());
}

#[gpui::test]
fn recording_stops_on_cancel_repeat_page_change_and_focus_loss(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.act(|shelf, _, cx| shelf.record(Command::Copy, cx));
    h.act(|shelf, _, cx| shelf.record(Command::Paste, cx));
    assert_eq!(h.count(&Call::Capture(true)), 1);
    h.send(Event::Recorded(Shortcut::plain(VK_ESCAPE)));
    assert_eq!(h.read(|shelf| shelf.recorder.command()), None);
    assert_eq!(h.count(&Call::Capture(false)), 1);
    h.act(|shelf, _, cx| {
        shelf.record(Command::Copy, cx);
        shelf.record(Command::Copy, cx);
    });
    assert_eq!(h.count(&Call::Capture(false)), 2);
    h.act(|shelf, _, cx| {
        shelf.record(Command::Copy, cx);
        shelf.toggle_page(Page::Actions, cx);
    });
    assert_eq!(h.count(&Call::Capture(false)), 3);
    h.act(|shelf, _, cx| shelf.toggle_pinned(cx));
    h.act(|shelf, _, cx| shelf.record(Command::Copy, cx));
    h.activate();
    h.deactivate();
    assert_eq!(h.read(|shelf| shelf.recorder.command()), None);
    assert_eq!(h.count(&Call::Capture(false)), 4);
    assert!(h.fake.state().visible);
    assert_eq!(h.saved().settings().shortcuts.get(Command::Copy), Command::Copy.default_shortcut());
}

#[gpui::test]
fn settings_toggles_persist_and_reach_the_system(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.fake.take_calls();
    h.act(|shelf, _, cx| {
        shelf.set_theme(ThemeChoice::Named("Dark".into()), cx);
        shelf.update_settings(
            |s| {
                s.set_shake(ShakeLevel::HIGH);
                s.automatic = false;
                s.corner = Some(Corner::BottomRight);
                s.autostart = false;
                s.context_menu = false;
                s.transparency = 40;
                s.toggle(Preference::Blur, |s| &mut s.blur);
                s.window_animations = true;
                s.tray_icon = false;
            },
            cx,
        );
    });
    let calls = h.fake.calls();
    for expected in [
        Call::Automatic(false),
        Call::Shake(ShakeLevel::HIGH),
        Call::Corner(Some(Corner::BottomRight)),
        Call::Autostart(false),
        Call::Tray(false),
    ] {
        assert!(calls.contains(&expected), "{expected:?}");
    }
    assert!(calls.iter().any(|call| matches!(call, Call::ContextMenu(false, _))));
    let saved = h.saved();
    assert!(
        !saved.settings().automatic
            && saved.settings().shake == ShakeLevel::HIGH
            && !saved.settings().autostart
            && !saved.settings().context_menu
    );
    assert_eq!(saved.settings().corner, Some(Corner::BottomRight));
    assert!(
        saved.settings().theme == ThemeChoice::Named("Dark".into())
            && saved.settings().transparency == 40
            && saved.settings().blur
            && saved.settings().window_animations
            && !saved.settings().tray_icon
    );
    h.render();
}

#[gpui::test]
fn failed_registry_changes_keep_previous_settings(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.fake.state().autostart_error = Some("denied".into());
    h.fake.state().menu_error = Some("blocked".into());
    h.configure(|s| s.autostart = false);
    assert_eq!(h.alert(), Some(fill(tr().autostart_change_failed, "denied")));
    h.configure(|s| s.context_menu = false);
    assert_eq!(h.alert(), Some(fill(tr().context_menu_failed, "blocked")));
    let saved = h.saved();
    assert!(saved.settings().autostart && saved.settings().context_menu);
    assert!(h.read(|shelf| shelf.store.settings().autostart && shelf.store.settings().context_menu));
}

#[gpui::test]
fn pages_toggle_with_shortcuts(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.keys("ctrl-k");
    assert!(h.read(|shelf| shelf.page() == Page::Actions));
    h.render();
    h.keys("ctrl-o");
    assert!(h.read(|shelf| shelf.page() == Page::Settings));
    h.render();
    h.keys("ctrl-o");
    assert!(h.read(|shelf| shelf.page() == Page::Shelf));
    h.fake.take_calls();
    h.keys("ctrl-e");
    let content = h.sandbox.storage().content().to_string_lossy().into_owned();
    assert_eq!(h.fake.take_calls(), [Call::ShellOpen(content)]);
    h.act(|shelf, _, _| shelf.open_logs());
    assert!(
        matches!(&h.fake.take_calls()[..], [Call::ShellOpen(path)] if PathBuf::from(path).starts_with(h.sandbox.path()))
    );
}

#[gpui::test]
fn enter_opens_and_ctrl_enter_reveals_targets(cx: &mut TestAppContext) {
    let mut h = open_with(cx, true, notes(&["a", "b", "c"]));
    let ids = h.ids();
    h.act(|shelf, _, cx| {
        shelf.toggle(&ids[0], cx);
        shelf.toggle(&ids[2], cx);
    });
    h.fake.take_calls();
    h.keys("enter");
    let mut opened = h.fake.take_calls();
    opened.sort_by_key(|call| format!("{call:?}"));
    let mut expected = vec![Call::Open(ids[0].clone()), Call::Open(ids[2].clone())];
    expected.sort_by_key(|call| format!("{call:?}"));
    assert_eq!(opened, expected);
    h.act(|shelf, _, _| shelf.hover(Hovered::Item(ids[1].clone()), true));
    h.keys("ctrl-enter");
    let mut revealed = h.fake.take_calls();
    revealed.sort_by_key(|call| format!("{call:?}"));
    let mut expected = vec![Call::Reveal(ids[0].clone()), Call::Reveal(ids[2].clone())];
    expected.sort_by_key(|call| format!("{call:?}"));
    assert_eq!(revealed, expected);
}

#[gpui::test]
fn reset_settings_restores_defaults_everywhere(cx: &mut TestAppContext) {
    let _language = language(Language::Russian);
    let mut h = open_with(cx, true, |_, store, _| {
        store.settings_mut().automatic = false;
        store.settings_mut().shake = ShakeLevel::HIGH;
        store.settings_mut().corner = Some(Corner::TopRight);
        store.settings_mut().pinned = true;
        store.settings_mut().layout = Layout::Grid;
        store.settings_mut().language = Some(Language::Russian);
        store.settings_mut().size = Some((900., 900.));
        store.settings_mut().tray_icon = false;
    });
    h.act(|shelf, _, cx| {
        shelf.add_action(Action::new(actions::Kind::CopyPath), cx);
        shelf.record(Command::Copy, cx);
        shelf.ask_clear(cx);
    });
    h.fake.take_calls();
    h.act(|shelf, _, cx| shelf.reset_settings(cx));
    let calls = h.fake.calls();
    let (width, height) = store::DEFAULT_SIZE;
    for expected in [
        Call::Capture(false),
        Call::Automatic(true),
        Call::Shake(ShakeLevel::OFF),
        Call::Corner(None),
        Call::CornerDrag(false),
        Call::Tray(true),
        Call::Autostart(true),
        Call::Bind(Command::Toggle, Command::Toggle.default_shortcut()),
        Call::Resize(width, height),
        Call::Place(None),
    ] {
        assert!(calls.contains(&expected), "{expected:?}");
    }
    assert!(calls.iter().any(|call| matches!(call, Call::ContextMenu(true, _))));
    assert!(crate::i18n::current() == Language::system());
    let saved = h.saved();
    assert!(
        saved.settings().automatic
            && saved.settings().shake == ShakeLevel::OFF
            && !saved.settings().pinned
            && saved.settings().corner.is_none()
            && saved.settings().tray_icon
    );
    assert!(
        saved.settings().layout == Layout::List
            && saved.settings().language.is_none()
            && saved.settings().size.is_none()
    );
    let tiles = saved_tiles(&h);
    assert!(!tiles.iter().any(|tile| matches!(tile.kind, actions::Kind::CopyPath)));
    assert!(h.read(|shelf| shelf.recorder.command().is_none() && shelf.confirming.is_none()));
}

#[gpui::test]
fn reset_settings_reports_busy_hotkey(cx: &mut TestAppContext) {
    let _language = language(Language::English);
    let mut h = open(cx, true);
    h.fake.state().busy.push(Command::Toggle.default_shortcut());
    h.act(|shelf, _, cx| {
        shelf.toggle_page(Page::Settings, cx);
        shelf.ask_reset(cx);
    });
    h.keys("enter");
    assert_eq!(h.alert(), Some(fill(tr().hotkey_busy, Command::Toggle.default_shortcut().text())));
}

#[gpui::test]
fn language_change_updates_shell_menu_label(cx: &mut TestAppContext) {
    let _language = language(Language::English);
    let mut h = open(cx, true);
    h.act(|shelf, _, cx| shelf.toggle_menu(Dropdown::Language, cx));
    assert!(h.read(|shelf| shelf.menu.open() == Some(Dropdown::Language)));
    h.configure(|s| s.language = Some(Language::Russian));
    let label = tr().context_menu_verb.to_string();
    assert_eq!(
        h.fake.calls().iter().rfind(|call| matches!(call, Call::ContextMenu(true, _))),
        Some(&Call::ContextMenu(true, label))
    );
    assert!(h.saved().settings().language == Some(Language::Russian));
    assert!(h.read(|shelf| shelf.menu.open() != Some(Dropdown::Language)));
    h.render();
    h.act(|shelf, _, cx| {
        shelf.toggle_menu(Dropdown::Language, cx);
        shelf.dismiss_menu(cx);
        shelf.toggle_menu(Dropdown::Language, cx);
    });
    assert!(h.read(|shelf| shelf.menu.open() != Some(Dropdown::Language)));
    h.act(|shelf, _, cx| shelf.toggle_menu(Dropdown::Language, cx));
    assert!(h.read(|shelf| shelf.menu.open() == Some(Dropdown::Language)));
}

#[gpui::test]
fn title_shows_the_chosen_brand_and_separates_the_page_only_after_it(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.act(|shelf, _, cx| shelf.toggle_page(Page::Settings, cx));
    let shown =
        |h: &mut Harness| ["logo", "app-name", "crumb-dot", "crumb"].map(|mark| h.cx.debug_bounds(mark).is_some());
    assert_eq!(shown(&mut h), [true, true, true, true], "logo and name by default");
    for (brand, expected) in [
        (Brand::Logo, [true, false, true, true]),
        (Brand::Name, [false, true, true, true]),
        (Brand::Hidden, [false, false, false, true]),
    ] {
        h.act(|shelf, _, cx| {
            shelf.toggle_menu(Dropdown::Brand, cx);
            shelf.update_settings(|s| s.brand = brand, cx);
        });
        assert_eq!(h.saved().settings().brand, brand);
        assert_eq!(h.read(|shelf| shelf.menu.open()), None, "picking closes the menu");
        assert_eq!(shown(&mut h), expected, "{brand:?}");
    }
}

#[gpui::test]
fn chosen_colors_stay_with_their_theme_and_a_new_background_resets_the_text(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let hex = |text: &str| crate::theme::Hex::parse(text).expect("a color");
    h.act(|shelf, _, cx| {
        shelf.set_theme(ThemeChoice::Named("dracula".into()), cx);
        shelf.set_paint(Paint::Accent, Some(hex("#22c55e")), cx);
        shelf.toggle_picker(Paint::Text, cx);
        shelf.pick_shade(crate::theme::Hsv { hue: 0., saturation: 0., value: 0.5 }, cx);
    });
    let colors = h.saved().settings().theme_colors("dracula");
    assert_eq!((colors.accent, colors.text), (Some(hex("#22c55e")), Some(hex("#808080"))));
    assert_eq!(h.read(|shelf| shelf.theme().text), hex("#808080").color());
    h.act(|shelf, _, cx| shelf.set_paint(Paint::Background, Some(hex("#ffffff")), cx));
    let colors = h.saved().settings().theme_colors("dracula");
    assert_eq!((colors.background, colors.text), (Some(hex("#ffffff")), None), "the text follows the new background");
    assert!(h.read(|shelf| shelf.menu().picking()).is_none(), "picking a preset closes the picker");
    h.act(|shelf, _, cx| shelf.set_theme(ThemeChoice::Named("Light".into()), cx));
    assert_eq!(h.read(|shelf| shelf.theme().accent), crate::theme::Theme::system(gpui::WindowAppearance::Light).accent);
    h.act(|shelf, _, cx| {
        shelf.set_theme(ThemeChoice::Named("dracula".into()), cx);
        shelf.set_paint(Paint::Accent, None, cx);
        shelf.set_paint(Paint::Background, None, cx);
    });
    assert!(h.saved().settings().theme_colors.is_empty(), "back to the theme's own colors leaves nothing saved");
}

#[gpui::test]
fn restoring_a_setting_brings_back_its_default_and_reaches_the_system(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.configure(|s| {
        s.tray_icon = false;
        s.scale = 125;
        s.transparency = 30;
    });
    assert!(!h.read(|shelf| shelf.store().settings().is_default(store::Preference::TrayIcon)));
    h.fake.take_calls();
    h.act(|shelf, _, cx| {
        shelf.restore_setting(store::Preference::TrayIcon, cx);
        shelf.restore_setting(store::Preference::Scale, cx);
    });
    let saved = h.saved();
    assert!(saved.settings().tray_icon && saved.settings().scale == 100);
    assert_eq!(saved.settings().transparency, 30, "other settings stay as they were");
    assert!(h.fake.calls().contains(&Call::Tray(true)));
    assert!(h.read(|shelf| shelf.store().settings().is_default(store::Preference::TrayIcon)));
}

#[gpui::test]
fn restoring_the_theme_drops_only_the_colors_of_the_chosen_theme(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let red = crate::theme::Hex::parse("#ef4444");
    h.act(|shelf, _, cx| shelf.set_theme(ThemeChoice::Named("dracula".into()), cx));
    assert!(
        !h.read(|shelf| shelf.setting_changed(store::Preference::Theme)),
        "choosing another theme alone is not a change to restore"
    );
    h.act(|shelf, _, cx| shelf.set_paint(Paint::Accent, red, cx));
    assert!(
        h.read(|shelf| shelf.setting_changed(store::Preference::Theme)),
        "own colors count as a change of the theme"
    );
    h.act(|shelf, _, cx| shelf.set_theme(ThemeChoice::System, cx));
    h.act(|shelf, _, cx| shelf.set_paint(Paint::Accent, red, cx));
    h.act(|shelf, _, cx| shelf.set_theme(ThemeChoice::Named("dracula".into()), cx));
    h.act(|shelf, _, cx| shelf.restore_setting(store::Preference::Theme, cx));
    let saved = h.saved();
    assert_eq!(saved.settings().theme, ThemeChoice::Named("dracula".into()), "the chosen theme stays");
    assert!(saved.settings().theme_colors("dracula").is_empty(), "the colors of the chosen theme are dropped");
    assert!(!h.read(|shelf| shelf.setting_changed(store::Preference::Theme)));
    h.act(|shelf, _, cx| shelf.set_theme(ThemeChoice::System, cx));
    assert!(
        h.read(|shelf| shelf.setting_changed(store::Preference::Theme)),
        "colors of other themes stay until restored"
    );
}

#[gpui::test]
fn enter_in_page_search_walks_through_the_matches_and_wraps_around(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.act(|shelf, _, cx| {
        shelf.toggle_page(Page::Settings, cx);
        shelf.find.input().update(cx, |input, cx| input.set_text("o".into(), cx));
        shelf.page_searched(cx);
    });
    h.render();
    let count = h.read(|shelf| shelf.regions.hit_count());
    assert!(count > 1, "a common letter is found in several settings");
    assert_eq!(h.read(|shelf| shelf.current_hit()), 0, "typing lands on the first match");
    h.act(|shelf, _, cx| shelf.step_hit(false, cx));
    assert_eq!(h.read(|shelf| shelf.current_hit()), count - 1, "going back from the first match wraps to the last");
    for _ in 0..count {
        h.act(|shelf, _, cx| shelf.step_hit(true, cx));
        h.render();
    }
    assert_eq!(h.read(|shelf| shelf.current_hit()), count - 1, "a full round comes back to the same match");
}

#[gpui::test]
fn page_search_scrolls_only_to_matches_that_are_not_fully_visible(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    let draw = |h: &mut Harness| {
        h.cx.update(|window, _| window.refresh());
        h.cx.run_until_parked();
    };
    h.act(|shelf, _, cx| {
        shelf.toggle_page(Page::Settings, cx);
        shelf.find.input().update(cx, |input, cx| input.set_text(tr().transparency.into(), cx));
        shelf.page_searched(cx);
    });
    draw(&mut h);
    let geometry = |h: &mut Harness| {
        h.read(|shelf| {
            let scroll = shelf.scroll(Page::Settings);
            (
                shelf.regions.hit(0).expect("the setting is found"),
                scroll.bounds(),
                scroll.offset().y,
                scroll.max_offset().y,
            )
        })
    };
    let (hit, view, offset, _) = geometry(&mut h);
    let at_top = offset + view.top() - hit.top();
    h.act(|shelf, _, _| {
        let scroll = shelf.scroll(Page::Settings);
        scroll.set_offset(point(scroll.offset().x, at_top));
    });
    draw(&mut h);
    h.act(|shelf, _, cx| shelf.step_hit(true, cx));
    draw(&mut h);
    let (_, _, offset, _) = geometry(&mut h);
    assert_eq!(offset, at_top, "a match already in view stays where it is");
    h.act(|shelf, _, _| {
        let scroll = shelf.scroll(Page::Settings);
        scroll.set_offset(point(scroll.offset().x, -scroll.max_offset().y));
    });
    draw(&mut h);
    h.act(|shelf, _, cx| shelf.step_hit(true, cx));
    draw(&mut h);
    let (hit, view, _, _) = geometry(&mut h);
    assert!(hit.top() >= view.top() && hit.bottom() <= view.bottom(), "a match out of view is scrolled into it");
}

#[gpui::test]
fn the_transparency_slider_follows_clicks_and_drags_by_one_percent(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.cx.simulate_resize(size(px(600.), px(1200.)));
    h.act(|shelf, _, cx| shelf.toggle_page(Page::Settings, cx));
    h.refresh();
    let track = h.cx.debug_bounds("slider:transparency").expect("slider");
    let at = |share: f32| point(track.left() + track.size.width * share, track.center().y);
    let saved = |h: &Harness| h.saved().settings().transparency;
    for (share, percent) in [(0.48, 19), (0.99, 40), (0.52, 21), (0.01, 0)] {
        h.cx.simulate_click(at(share), Modifiers::default());
        h.settle();
        assert_eq!(saved(&h), percent, "click at {share}");
    }
    h.cx.simulate_mouse_down(at(0.01), MouseButton::Left, Modifiers::default());
    h.cx.simulate_mouse_move(at(0.1), MouseButton::Left, Modifiers::default());
    h.cx.simulate_mouse_move(at(0.5), MouseButton::Left, Modifiers::default());
    h.settle();
    assert_eq!(saved(&h), 20, "the value changes while dragging");
    let beyond = point(track.right() + px(40.), track.bottom() + px(60.));
    h.cx.simulate_mouse_move(beyond, MouseButton::Left, Modifiers::default());
    h.cx.simulate_mouse_up(beyond, MouseButton::Left, Modifiers::default());
    h.settle();
    assert_eq!(saved(&h), 40, "a drag past the end stops at the last step");
    h.cx.simulate_mouse_move(at(0.01), None, Modifiers::default());
    h.settle();
    assert_eq!(saved(&h), 40, "nothing moves after the button is released");
    h.refresh();
    click(&mut h, "restore:Transparency");
    assert_eq!(saved(&h), 0);
}

#[gpui::test]
fn a_dimmed_slider_has_no_bar_showing_through_its_knob(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.cx.simulate_resize(size(px(600.), px(1600.)));
    h.act(|shelf, _, cx| shelf.toggle_page(Page::Settings, cx));
    for (percent, bars) in [(0, 1), (20, 2), (40, 1)] {
        h.configure(|settings| settings.transparency = percent);
        h.refresh();
        let area = h.cx.debug_bounds("slider:transparency").expect("slider");
        let painted = h.cx.update(|window, _| {
            let area = area.scale(window.scale_factor());
            let quads = window.painted_quads().into_iter().map(|quad| (quad.bounds, quad.content_mask.bounds));
            quads
                .filter(|(quad, _)| area.contains(&quad.center()) && quad.size.height < area.size.height)
                .collect::<Vec<_>>()
        });
        let (knob, rails): (Vec<_>, Vec<_>) =
            painted.into_iter().partition(|(quad, _)| quad.size.width == quad.size.height);
        let face = knob.first().expect("the knob").0;
        assert_eq!(rails.len(), bars, "{percent}%: {rails:?}");
        for (rail, _) in rails {
            for (face, shown) in &knob {
                let common = rail.intersect(&face.intersect(shown));
                assert!(common.is_empty(), "{percent}%: {rail:?} goes under the knob at {common:?}");
            }
            let filled = rail.left() < face.left();
            let reach = if filled { rail.right() - face.left() } else { face.right() - rail.left() };
            let seam = if filled { 1. } else { 0. };
            assert_eq!(
                reach.0, seam,
                "{percent}%: the filled bar covers the soft edge of the knob, the other one meets it"
            );
        }
    }
}

#[gpui::test]
fn the_shake_slider_picks_every_level_and_turns_off_at_its_start(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.cx.simulate_resize(size(px(600.), px(1600.)));
    h.act(|shelf, _, cx| shelf.toggle_page(Page::Settings, cx));
    h.refresh();
    let track = h.cx.debug_bounds("slider:shake").expect("slider");
    for (share, level) in [(0.5, 5), (0.58, 6), (0.99, 10), (0.01, 0)] {
        let at = point(track.left() + track.size.width * share, track.center().y);
        h.cx.simulate_click(at, Modifiers::default());
        h.settle();
        assert_eq!(h.saved().settings().shake, ShakeLevel::new(level), "click at {share}");
        assert_eq!(h.fake.calls().last(), Some(&Call::Shake(ShakeLevel::new(level))));
    }
}

fn knob(h: &mut Harness) -> f32 {
    h.refresh();
    let area = h.cx.debug_bounds("switch:window-animations").expect("switch");
    h.cx.update(|window, _| {
        let area = area.scale(window.scale_factor());
        let quads = window.painted_quads();
        let knob = quads.iter().find(|quad| quad.smooth != 0 && area.contains(&quad.bounds.center())).expect("knob");
        knob.bounds.left().0
    })
}

#[gpui::test]
fn switch_slides_to_its_new_side_until_windows_disables_motion(cx: &mut TestAppContext) {
    let mut h = open(cx, true);
    h.act(|shelf, _, cx| shelf.toggle_page(Page::Settings, cx));
    let flip = |h: &mut Harness| {
        h.act(|shelf, _, cx| shelf.update_settings(|s| s.window_animations = !s.window_animations, cx));
    };
    let off = knob(&mut h);
    flip(&mut h);
    knob(&mut h);
    h.elapse(Duration::from_millis(20));
    let middle = knob(&mut h);
    h.glide();
    let on = knob(&mut h);
    assert!(off < middle && middle < on, "{off}, {middle}, {on}");
    h.send(Event::AnimationEffects(false));
    flip(&mut h);
    assert_eq!(knob(&mut h), off);
}

#[gpui::test]
fn only_an_unchosen_circle_of_the_background_color_gets_a_rim(cx: &mut TestAppContext) {
    const CIRCLE: f32 = 48.;
    let mut h = open(cx, true);
    let blue = crate::theme::Hex::parse("#3b82f6").expect("a color");
    h.act(|shelf, _, cx| shelf.toggle_page(Page::Settings, cx));
    let circles = |h: &mut Harness| {
        h.glide();
        let color = blue.color();
        h.cx.update(|window, _| {
            let quads = window.painted_quads();
            let circles: Vec<bool> = quads
                .iter()
                .filter(|quad| quad.background == color.into() && quad.bounds.size.width.0 == CIRCLE)
                .map(|quad| quad.border_color != color.into())
                .collect();
            (circles.len(), circles.iter().filter(|rim| **rim).count())
        })
    };
    assert_eq!(circles(&mut h), (1, 0), "the circle is easy to see on another background");
    h.act(|shelf, _, cx| shelf.set_paint(Paint::Background, Some(blue), cx));
    assert_eq!(circles(&mut h), (2, 1), "only the accent circle would be lost, the chosen background has its mark");
    h.act(|shelf, _, cx| shelf.set_paint(Paint::Accent, Some(blue), cx));
    assert_eq!(circles(&mut h), (2, 0));
}
