use super::{Item, Kind};
use crate::i18n::tr;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub enum Filter {
    #[default]
    All,
    Files,
    Images,
    Text,
    Notes,
    Found,
}

impl Filter {
    pub const ALL: [Filter; 5] = [Filter::All, Filter::Files, Filter::Images, Filter::Text, Filter::Notes];

    pub fn label(self) -> &'static str {
        match self {
            Filter::All => tr().tab_all,
            Filter::Files => tr().tab_files,
            Filter::Images => tr().tab_images,
            Filter::Text => tr().tab_text,
            Filter::Notes => tr().tab_notes,
            Filter::Found => tr().tab_found,
        }
    }

    pub fn matches(self, item: &Item, separate_notes: bool) -> bool {
        match self {
            Filter::All => !(separate_notes && item.note()),
            Filter::Files => matches!(item.kind, Kind::File | Kind::Folder),
            Filter::Images => item.kind == Kind::Image,
            Filter::Text => matches!(item.kind, Kind::Text | Kind::Link) || (item.note() && !separate_notes),
            Filter::Notes => item.note(),
            Filter::Found => true,
        }
    }
}
