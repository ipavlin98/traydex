use super::{Action, Kind, Outcome};
use crate::i18n::tr;
use crate::store::{Item, Storage, TileOutput};
use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum OutputKind {
    Native,
    Files,
    Text,
}

#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Destination {
    #[default]
    Default,
    Disk,
    #[serde(untagged)]
    To(TileOutput),
}

impl Destination {
    pub(super) fn inherited(&self) -> bool {
        *self == Self::Default
    }

    pub(super) fn output(self) -> TileOutput {
        match self {
            Self::To(output) => output,
            Self::Default | Self::Disk => TileOutput::Shelf,
        }
    }
}

impl Action {
    pub(super) fn migrate_output(&mut self) {
        if matches!(self.kind, Kind::Hash { .. }) {
            return;
        }
        let shelf = if let Kind::Custom(custom) = &mut self.kind { custom.take_saved_shelf() } else { false };
        if self.destination == Destination::Disk && self.output_kind() != OutputKind::Files {
            self.destination = Destination::Default;
        }
        if self.destination.inherited() {
            self.destination = match self.output_kind() {
                OutputKind::Files if self.skip_shelf && !self.skip_clipboard && matches!(self.kind, Kind::Zip) => {
                    Destination::To(TileOutput::Clipboard)
                }
                OutputKind::Files if self.skip_shelf => Destination::Disk,
                OutputKind::Text if self.skip_shelf && !self.skip_clipboard => Destination::To(TileOutput::Clipboard),
                OutputKind::Text if shelf && !self.skip_clipboard => Destination::To(TileOutput::Both),
                OutputKind::Files | OutputKind::Text if self.skip_clipboard => Destination::To(TileOutput::Shelf),
                OutputKind::Text | OutputKind::Files | OutputKind::Native => Destination::Default,
            };
        }
        self.skip_shelf = false;
        self.skip_clipboard = false;
    }

    pub fn use_default(&mut self, default: TileOutput) {
        if self.destination.inherited() {
            self.destination = Destination::To(default);
        }
    }

    pub fn result_storage<'a>(
        &self,
        storage: &'a Storage,
        system: &dyn crate::system::Services,
    ) -> Result<std::borrow::Cow<'a, Storage>> {
        if self.output_kind() == OutputKind::Files
            && (self.destination == Destination::Disk || !self.destination.output().shelf())
        {
            return Ok(std::borrow::Cow::Owned(storage.exporting_to(system.downloads_folder()?.join("Traydex"))));
        }
        Ok(std::borrow::Cow::Borrowed(storage))
    }

    pub fn deliver(&self, mut outcome: Outcome, storage: &Storage) -> Result<Outcome> {
        let output = self.destination.output();
        match self.output_kind() {
            OutputKind::Native => {}
            OutputKind::Files => {
                if output.clipboard() && !outcome.created.is_empty() {
                    outcome.clipboard = Some(super::files::paths_text(&outcome.created));
                    if matches!(self.kind, Kind::Zip) {
                        outcome.message = tr().zipped.into();
                    }
                }
                if !output.shelf() || self.destination == Destination::Disk {
                    outcome.created.clear();
                }
            }
            OutputKind::Text => {
                if output.shelf()
                    && outcome.created.is_empty()
                    && let Some(text) = outcome.clipboard.take()
                {
                    if output.clipboard() {
                        outcome.clipboard = Some(text.clone());
                    }
                    outcome.text = Some(Item::saved_text(storage, text)?);
                }
                if !output.clipboard() {
                    outcome.clipboard = None;
                    if matches!(self.kind, Kind::Ocr { .. } | Kind::CopyPath | Kind::DataUri)
                        || matches!(&self.kind, Kind::Custom(custom) if custom.legacy_shelf())
                    {
                        outcome.message = tr().result_on_shelf.into();
                    }
                }
            }
        }
        Ok(outcome)
    }
}
