use super::*;

impl Shelf {
    pub(super) fn disabled_section(&self, t: Theme, finder: Finder, cx: &mut Context<Self>) -> Option<Div> {
        let saved = self.tiles().disabled();
        if saved.is_empty() {
            return None;
        }
        let chips = Chips { full: self.tiles().full(), animated: self.animation_effects(), finder };
        let buttons = saved
            .iter()
            .rev()
            .enumerate()
            .map(|(index, tile)| {
                let id = tile.id;
                let name = format!("forget-tile:{index}");
                let forget =
                    zoned_row_button(t, SharedString::from(name.clone()), "trash", tr().forget_tile, CHIP_BUTTON_REACH)
                        .marked(name)
                        .on_click(cx.safe_listener(move |shelf, _, _, cx| {
                            cx.stop_propagation();
                            shelf.ask_forget(id, cx);
                        }));
                chip(
                    t,
                    format!("restore:{index}"),
                    action_icon(&tile.action),
                    tile.action.title(),
                    fill(tr().restore_tile, tile.action.detail()),
                    Mark::Empty,
                    chips,
                )
                .pr(rem(CHIP_END))
                .child(forget)
                .on_click(cx.safe_listener(move |shelf, _, window, cx| shelf.restore_action(id, window, cx)))
            })
            .collect();
        Some(
            section(t, tr().section_disabled)
                .marked("disabled-tiles")
                .child(div().flex().flex_col().gap(rem(space::S)).children(grid(buttons, CHIP_COLUMNS, space::S))),
        )
    }
}
