use super::motion::Veil;
use super::*;

struct Working {
    veil: Veil,
    fraction: Option<f32>,
    alert: bool,
    toast: bool,
}

fn crumb_dot(t: Theme, mark: &'static str) -> Div {
    div().marked(mark).flex_shrink_0().font_weight(FontWeight::SEMIBOLD).text_color(t.faint).child("·")
}

fn job_slot(id: &'static str) -> Stateful<Div> {
    div().id(id).size(rem(BAR_BUTTON)).flex_shrink_0().flex().items_center().justify_center()
}

fn progress_ring(t: Theme, fraction: Option<f32>) -> Div {
    let ring = |path: SharedString, color: Rgba| {
        svg().path(path).size(rem(glyph::M)).absolute().top_0().left_0().text_color(color)
    };
    let arc = match fraction {
        Some(fraction) => {
            let percent = (fraction.clamp(0., 1.) * 100.).round() as u32;
            ring(format!("ring-{percent}").into(), t.accent).into_any_element()
        }
        None => ring("ring-25".into(), t.accent)
            .with_animation("job-spin", Animation::new(timing::SPIN).repeat(), |svg, delta| {
                svg.with_transformation(Transformation::rotate(percentage(delta)))
            })
            .into_any_element(),
    };
    div().relative().size(rem(glyph::M)).child(ring("ring-track".into(), t.border_strong)).child(arc)
}

#[derive(IntoElement)]
struct Status {
    theme: Theme,
    animated: bool,
    fraction: Option<f32>,
    controls: Option<Div>,
    alert: Option<AnyElement>,
    toast: Option<AnyElement>,
    pin: Stateful<Div>,
}

impl RenderOnce for Status {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { theme: t, animated, fraction, controls, alert, toast, pin } = self;
        let now = cx.background_executor().now();
        let running = controls.is_some();
        let notices = (alert.is_some(), toast.is_some());
        let state = window.use_keyed_state("working", cx, |_, _| Working {
            veil: Veil::hidden(now),
            fraction: None,
            alert: false,
            toast: false,
        });
        let ((level, moving), fraction, standing) = state.update(cx, |working, _| {
            if running {
                working.fraction = fraction;
                (working.alert, working.toast) = notices;
            }
            (working.veil.follow(running, animated, now), working.fraction, (working.alert, working.toast))
        });
        if moving {
            window.request_animation_frame();
        }
        let leaving = !running && level > 0.;
        let (alert, toast) =
            if leaving { (alert.filter(|_| standing.0), toast.filter(|_| standing.1)) } else { (alert, toast) };
        let slots = 1 + usize::from(alert.is_some()) + usize::from(toast.is_some());
        let row = || div().flex().flex_shrink_0().items_center().gap(rem(BUTTON_GAP));
        let ghost = leaving.then(|| {
            row()
                .marked("jobs-leaving")
                .opacity(level)
                .absolute()
                .top_0()
                .right(rem((BAR_BUTTON + BUTTON_GAP) * slots as f32))
                .child(job_slot("jobs-stop").child(icon("stop", t.muted, glyph::M)))
                .child(job_slot("jobs").child(progress_ring(t, fraction)))
        });
        row()
            .children(controls.map(|controls| controls.opacity(level)))
            .child(row().relative().children(ghost).children(alert).children(toast).child(pin))
    }
}

impl Shelf {
    pub(super) fn title_bar(&self, t: Theme, window: &Window, cx: &mut Context<Self>) -> Div {
        let caption = Rc::new(Cell::new(Caption::default()));
        let record_caption = self.caption_sink();
        let menu_open = self.workspace_panel().is_some();
        div()
            .marked("title-bar")
            .relative()
            .h(rem(TITLE_HEIGHT))
            .flex_shrink_0()
            .flex()
            .items_center()
            .bg(t.surface)
            .border_b_1()
            .border_color(t.border)
            .child(self.title_home(t, caption.clone(), window, cx))
            .child(self.title_buttons(t, caption.clone(), cx))
            .child(tiles::probe(move |bounds| {
                let height = if menu_open { 0. } else { bounds.size.height.into() };
                record_caption(Caption { height, ..caption.get() })
            }))
    }

    fn crumb(&self) -> Option<&'static str> {
        match self.page() {
            Page::Shelf => None,
            Page::Actions | Page::Edit => Some(tr().actions),
            Page::Settings => Some(tr().settings),
            Page::Preview => {
                Some(if self.preview().and_then(|p| self.store().item(&p.key)).is_some_and(|i| i.note()) {
                    tr().note_crumb
                } else {
                    tr().preview
                })
            }
            Page::Share => Some(tr().add_phone),
            Page::Hashes => Some(tr().add_hash),
            Page::Qr => Some(tr().add_qr),
            Page::Rename => Some(tr().add_rename),
            Page::Media => Some(tr().add_ytdlp),
            Page::Password => Some(tr().add_unpack),
        }
    }

    fn title_home(&self, t: Theme, leading: Rc<Cell<Caption>>, window: &Window, cx: &mut Context<Self>) -> Div {
        let crumb = self.crumb();
        let brand = self.store().settings().brand;
        let home = brand.logo() || brand.name();
        let switcher = matches!(self.page(), Page::Shelf | Page::Actions | Page::Edit);
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .pl(rem(space::PAGE))
            .flex()
            .items_center()
            .gap(rem(space::S))
            .when(home || switcher, |d| {
                d.child(
                    div()
                        .relative()
                        .h_full()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(rem(space::S))
                        .when(home, |d| d.child(self.title_brand(t, cx)))
                        .when(home && switcher, |d| d.child(crumb_dot(t, "workspace-dot")))
                        .when(switcher, |d| d.child(self.workspace_trigger(t, window, cx)))
                        .child(tiles::probe(move |bounds| {
                            leading.set(Caption {
                                leading: (bounds.left().into(), bounds.right().into()),
                                ..leading.get()
                            })
                        })),
                )
            })
            .child(
                div()
                    .id("caption")
                    .marked("caption")
                    .flex_1()
                    .min_w(rem(space::APART))
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(rem(space::S))
                    .when_some(crumb, |d, crumb| {
                        d.when(home || switcher, |d| d.child(crumb_dot(t, "crumb-dot")))
                            .child(div().marked("crumb").min_w_0().truncate().text_color(t.muted).child(crumb))
                    })
                    .tooltip(hint(
                        t,
                        Tip::keys(tr().default_size, &[tr().double_click])
                            .line(Tip::keys(tr().fit_size, &[tr().double_right_click])),
                    )),
            )
    }

    fn title_brand(&self, t: Theme, cx: &mut Context<Self>) -> Stateful<Div> {
        let brand = self.store().settings().brand;
        div()
            .id("home")
            .marked("home")
            .relative()
            .h_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(rem(space::LABEL))
            .cursor_pointer()
            .on_click(cx.safe_listener(|shelf, _, _, cx| shelf.toggle_page(Page::Shelf, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.safe_listener(|shelf, _, _, cx| {
                    cx.stop_propagation();
                    shelf.toggle_page(Page::Shelf, cx);
                }),
            )
            .when(brand.logo(), |d| {
                d.child(
                    div()
                        .marked("logo")
                        .relative()
                        .size(rem(glyph::M))
                        .flex_shrink_0()
                        .child(icon("brand", t.brand, glyph::M).absolute().top_0().left_0())
                        .child(icon("brand-arrow", t.surface, glyph::M).absolute().top_0().left_0()),
                )
            })
            .when(brand.name(), |d| {
                d.child(div().marked("app-name").font_weight(FontWeight::SEMIBOLD).child("Traydex"))
            })
    }

    fn title_buttons(&self, t: Theme, trailing: Rc<Cell<Caption>>, cx: &mut Context<Self>) -> Div {
        let page = self.page();
        let settings = page == Page::Settings;
        let actions = matches!(page, Page::Actions | Page::Edit);
        div()
            .marked("title-buttons")
            .relative()
            .flex_shrink_0()
            .h_full()
            .pr(rem(space::PAGE))
            .flex()
            .items_center()
            .gap(rem(BUTTON_GAP))
            .child(tiles::probe(move |bounds| {
                trailing.set(Caption { trailing: bounds.size.width.into(), ..trailing.get() })
            }))
            .child(self.title_status(t, cx))
            .child(
                icon_button(t, "actions", "zap", Tip::keys(tr().actions, &self.keys(Command::Actions)), actions)
                    .marked("actions")
                    .on_click(cx.safe_listener(|shelf, _, _, cx| shelf.toggle_page(Page::Actions, cx))),
            )
            .child(
                icon_button(
                    t,
                    "settings",
                    "settings",
                    Tip::keys(tr().settings, &self.keys(Command::Settings)),
                    settings,
                )
                .marked("settings")
                .on_click(cx.safe_listener(|shelf, _, _, cx| shelf.toggle_page(Page::Settings, cx))),
            )
            .child(
                icon_button(t, "hide", "close", Tip::keys(tr().hide_hint, &[tr().escape_key]), false)
                    .marked("hide")
                    .on_click(cx.safe_listener(|shelf, _, _, cx| shelf.hide("close button", cx))),
            )
    }

    fn title_status(&self, t: Theme, cx: &mut Context<Self>) -> Status {
        let pinned = self.store().settings().pinned;
        let fraction = self.jobs(cx).fraction();
        let controls = self.stop_button(t, cx).map(|stop| {
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(rem(BUTTON_GAP))
                .child(stop)
                .child(self.job_indicator(t, fraction, cx))
        });
        Status {
            theme: t,
            animated: self.animation_effects(),
            fraction,
            controls,
            alert: self.notice_indicator(t, Notice::Alert, cx),
            toast: self.notice_indicator(t, Notice::Toast, cx),
            pin: icon_button(
                t,
                "pin",
                "pin",
                Tip::keys(if pinned { tr().pin_on } else { tr().pin_off }, &self.keys(Command::Pin)),
                pinned,
            )
            .marked("pin")
            .on_click(cx.safe_listener(|shelf, _, _, cx| shelf.toggle_pinned(cx))),
        }
    }

    fn stop_button(&self, t: Theme, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let jobs = self.jobs(cx);
        let label = jobs.last()?.label.clone();
        let count = jobs.iter().count();
        let tip = if count > 1 {
            Tip::plain(fill(tr().stop_all, count))
        } else {
            Tip::plain(tr().stop).line(Tip::muted(label))
        };
        Some(
            icon_button(t, "jobs-stop", "stop", tip, false)
                .marked("jobs-stop")
                .on_click(cx.safe_listener(|shelf, _, _, cx| shelf.stop_jobs(cx))),
        )
    }

    fn job_indicator(&self, t: Theme, fraction: Option<f32>, cx: &mut Context<Self>) -> Stateful<Div> {
        let navigable = self.jobs(cx).iter().any(|job| job.place().is_some());
        let jobs = self.jobs_entity();
        job_slot("jobs")
            .marked("jobs")
            .rounded(rem(radius::SMALL))
            .when(navigable, |d| {
                d.cursor_pointer()
                    .hover(move |s| s.bg(t.hover))
                    .on_click(cx.safe_listener(|shelf, _, window, cx| shelf.open_job(window, cx)))
            })
            .child(progress_ring(t, fraction))
            .tooltip(move |_, cx| {
                let jobs = jobs.clone();
                cx.new(|cx| JobsHint { _observer: cx.observe(&jobs, |_, _, cx| cx.notify()), jobs, theme: t }).into()
            })
    }

    fn notice_indicator(&self, t: Theme, notice: Notice, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.notice_place() == Place::Bottom {
            return None;
        }
        let notices = self.notices(cx);
        let (text, name, picture, color) = match notice {
            Notice::Toast => (notices.toast()?.clone(), "toast-icon", "check", t.success),
            Notice::Alert => (notices.alert()?.clone(), "alert", "alert", t.danger),
        };
        let glyph = drawn(icon(picture, color, glyph::M), text.clone(), picture, self.animation_effects());
        Some(
            widgets::bare_button(t, name, glyph, text.clone(), false, t.hover)
                .marked(name)
                .on_hover(cx.safe_listener(move |shelf, hovered: &bool, _, cx| shelf.hold_notice(notice, *hovered, cx)))
                .on_click(cx.safe_listener(move |shelf, _, _, cx| shelf.dismiss_notice(notice, cx)))
                .into_any_element(),
        )
    }
}

struct JobsHint {
    jobs: Entity<Jobs>,
    theme: Theme,
    _observer: Subscription,
}

impl Render for JobsHint {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lines: Vec<Tip> = self
            .jobs
            .read(cx)
            .iter()
            .flat_map(|job| {
                let label = Tip::plain(job.label.clone());
                let label = match job.percent() {
                    Some(percent) => label.or(&[percent]),
                    None => label,
                };
                std::iter::once(label).chain(job.subject.clone().map(Tip::muted))
            })
            .collect();
        let mut lines = lines.into_iter();
        let first = lines.next().unwrap_or_else(|| Tip::plain(""));
        hint_card(self.theme, &lines.fold(first, Tip::line), window)
    }
}
