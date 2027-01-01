use super::actions::labelled;
use super::file_name;
use super::widgets::{Marked, heading, heading_room, heading_title, page};
use crate::design::{line, rem, text};
use crate::i18n::{fill, tr};
use crate::shelf::{Attempt, Page, Shelf, Unlocking};
use crate::theme::Theme;
use gpui::{prelude::*, *};

impl Shelf {
    pub(super) fn password_page(&self, t: Theme, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(unlocking) = self.unlocking() else {
            return self.shelf_page(t, window, cx);
        };
        let wrong = unlocking.attempt == Attempt::Wrong;
        let trying = matches!(unlocking.attempt, Attempt::Trying(_));
        let ready = !trying && !unlocking.password.read(cx).text().is_empty();
        let content = page("password")
            .child(password_header(t, unlocking, window))
            .child(
                labelled(t, tr().password_label)
                    .marked("password-field")
                    .flex_shrink_0()
                    .child(unlocking.password.clone())
                    .child(
                        div()
                            .marked("password-error")
                            .h(rem(line::SMALL))
                            .text_size(rem(text::SMALL))
                            .text_color(t.danger)
                            .when(wrong, |d| d.child(tr().wrong_password)),
                    ),
            )
            .child(self.dialog_buttons(
                t,
                "password",
                ("password-unpack", tr().unpack_button),
                ready,
                Self::unlock,
                cx,
            ));
        self.scroll_area(t, Page::Password, "password-page", content)
    }
}

fn password_header(t: Theme, unlocking: &Unlocking, window: &Window) -> Div {
    let name = unlocking.archives.first().map(|archive| file_name(archive)).unwrap_or_default();
    let info = match unlocking.archives.len() {
        1 => tr().password_one.to_string(),
        count => fill(tr().password_many, count),
    };
    let room = heading_room(window);
    let title = heading_title(t, "password-title-text", name, room, window);
    heading(t, "password", "unpack", title, div().w(rem(room)).truncate().child(info))
}
