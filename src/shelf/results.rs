use super::{Ended, JobId, JobKind, Qr, Renaming, SHARE_COPY, Screen, Share, Shelf};
use crate::actions::{self, Batch, Digest, Lookup, Outcome, Rule, Show, Single, Slot, Verdict};
use crate::i18n::{fill, tr};
use crate::input::{Changed, Submitted, TextInput};
use crate::store::{self, Item, Kind};
use crate::system::Server;
use gpui::*;
use qrcodegen::{QrCode, QrCodeEcc};
use std::fs;
use std::path::PathBuf;

pub const QR_COPY: &str = "qr-copy";
const QR_TITLE: usize = 40;

impl Shelf {
    pub(super) fn finish(
        &mut self,
        title: String,
        job: JobId,
        waited: bool,
        result: anyhow::Result<Outcome>,
        cx: &mut Context<Self>,
    ) {
        let waiting = self.waiting_for(job);
        let workspace = self.store.destination(job.workspace);
        let here = self.store.workspace() == workspace;
        let opens = waiting || !waited && job.workspace == self.store.workspace();
        let (text, failed) = match result {
            Ok(outcome) => {
                if let Some(text) = outcome.clipboard {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                }
                match outcome.show {
                    Some(_) if !opens => log::debug!("The page was left while \"{title}\" ran, its result is dropped"),
                    Some(Show::Share(server)) => self.open_share(server, cx),
                    Some(Show::Hashes(digests, lookup)) => self.open_hashes(digests, lookup, cx),
                    Some(Show::Qr(text)) => self.open_qr(text, cx),
                    Some(Show::Rename(batch)) => self.open_rename(batch, cx),
                    Some(Show::Media(media)) => self.open_media(media, cx),
                    Some(Show::Password(archives)) => self.open_password(archives, cx),
                    None => {}
                }
                let added = self.store.add_paths_to(workspace, outcome.created);
                let text_added = outcome.text.is_some();
                if let Some(item) = outcome.text {
                    self.store.insert_text(workspace, item);
                }
                if here && (added > 0 || text_added) {
                    self.items_changed(cx);
                }
                log::info!("Action \"{title}\" finished: {}", outcome.message);
                (outcome.message, false)
            }
            Err(error) => {
                if waiting {
                    self.navigate(Screen::Shelf, cx);
                }
                (format!("{title}: {error:#}"), true)
            }
        };
        let text = if !here
            && !text.is_empty()
            && let Some(name) = self.store.workspace_name(workspace)
        {
            format!("{name} · {text}")
        } else {
            text
        };
        if failed {
            if !self.shown(cx) {
                self.desktop.notify(&text);
            }
            self.fail(text, cx);
        } else if !text.is_empty() {
            if self.shown(cx) {
                self.show_toast(text, cx);
            } else {
                self.desktop.notify(&text);
            }
        }
    }

    fn open_share(&mut self, server: Server, cx: &mut Context<Self>) {
        let code = match QrCode::encode_text(&server.url, QrCodeEcc::Medium) {
            Ok(code) => code,
            Err(error) => return self.fail(error.to_string(), cx),
        };
        self.show(Screen::Share(Share { server, code }), cx);
        if !self.shown(cx) {
            self.reveal(cx);
        }
    }

    pub fn stop_share(&mut self, cx: &mut Context<Self>) {
        self.navigate(Screen::Shelf, cx);
    }

    pub fn copy_share_link(&mut self, cx: &mut Context<Self>) {
        if let Some(url) = self.share().map(|share| share.server.url.clone()) {
            self.copy_text(url, SHARE_COPY.into(), cx);
        }
    }

    pub fn copy_text(&mut self, text: String, origin: SharedString, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.flash_copied(origin, cx);
    }

    pub(super) fn open_hashes(&mut self, digests: Vec<Digest>, lookup: Option<Lookup>, cx: &mut Context<Self>) {
        let checking = digests.clone();
        self.show(Screen::Hashes(digests), cx);
        let Some(lookup) = lookup else {
            return;
        };
        let checked = checking.clone();
        let services = self.services.clone();
        self.run_job(
            cx,
            JobKind::Other,
            tr().vt_checking.into(),
            None,
            move |progress| Ok(lookup.verdicts(&checking, progress, &*services)),
            move |shelf, _, ended, cx| match ended {
                Ended::Finished(Ok(verdicts)) => shelf.show_verdicts(&checked, verdicts, cx),
                Ended::Finished(Err(error)) => shelf.fail(format!("{error:#}"), cx),
                Ended::Stopped => {
                    let stopped = checked.iter().map(|_| Verdict::Failed(tr().stopped.into())).collect();
                    shelf.show_verdicts(&checked, stopped, cx);
                }
            },
        );
    }

    fn show_verdicts(&mut self, checked: &[Digest], verdicts: Vec<Verdict>, cx: &mut Context<Self>) {
        let Screen::Hashes(shown) = &mut self.screen else {
            return;
        };
        if !shown.iter().map(|digest| &digest.sha256).eq(checked.iter().map(|digest| &digest.sha256)) {
            return;
        }
        for (digest, verdict) in shown.iter_mut().zip(verdicts) {
            digest.verdict = Some(verdict);
        }
        cx.notify();
    }

    pub fn hash_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tile) = self.tiles.find(&Slot::Single(Single::Hash)) {
            self.open_editor(tile, Some(actions::Field::ApiKey), window, cx);
        }
    }

    pub(super) fn open_qr(&mut self, text: String, cx: &mut Context<Self>) {
        match QrCode::encode_text(&text, QrCodeEcc::Medium) {
            Ok(code) => self.show(Screen::Qr(Qr { text, code, image: None }), cx),
            Err(error) => self.fail(error.to_string(), cx),
        }
    }

    fn with_qr_item(
        &mut self,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Item, &mut Context<Self>) + 'static,
    ) {
        let Screen::Qr(qr) = &self.screen else {
            return self.fail(tr().qr_needs_text, cx);
        };
        let (text, code, cached) = (qr.text.clone(), qr.code.clone(), qr.image.clone());
        let storage = self.store.storage().clone();
        self.background(
            cx,
            move || {
                if let Some(path) = cached.filter(|path| path.is_file()) {
                    return Ok(path);
                }
                let path = storage.unique("qr", "png");
                if let Err(error) = actions::qr_png(&code).and_then(|png| Ok(fs::write(&path, png)?)) {
                    storage.discard(&path);
                    return Err(error);
                }
                Ok(path)
            },
            move |shelf, written, cx| {
                let path = match written {
                    Ok(path) => path,
                    Err(error) => return shelf.fail(error.to_string(), cx),
                };
                let Screen::Qr(qr) = &mut shelf.screen else {
                    return;
                };
                if qr.text != text {
                    return;
                }
                qr.image = Some(path.clone());
                then(shelf, qr_item(&text, path), cx);
            },
        );
    }

    pub fn copy_qr(&mut self, cx: &mut Context<Self>) {
        self.with_qr_item(cx, |shelf, item, cx| shelf.copy(vec![item], QR_COPY, cx));
    }

    pub fn keep_qr(&mut self, cx: &mut Context<Self>) {
        self.with_qr_item(cx, |shelf, item, cx| {
            let count = shelf.store.add_image(shelf.store.workspace(), item.path, item.title, store::Origin::Shelf);
            shelf.received(count, cx);
        });
    }

    pub(super) fn open_rename(&mut self, batch: Batch, cx: &mut Context<Self>) {
        let name = cx.new(|cx| TextInput::new(String::new(), tr().rename_placeholder, false, cx));
        let subscriptions = vec![
            cx.subscribe(&name, |shelf, _, _: &Changed, cx| shelf.replan(cx)),
            cx.subscribe(&name, |shelf, _, _: &Submitted, cx| shelf.rename_files(cx)),
        ];
        let rule = Rule::Date;
        let (plan, ready) = (batch.plan(rule, ""), batch.ready(rule, ""));
        self.show(Screen::Rename(Renaming { batch, rule, name, plan, ready, _subscriptions: subscriptions }), cx);
    }

    fn replan(&mut self, cx: &mut Context<Self>) {
        let Screen::Rename(renaming) = &mut self.screen else {
            return;
        };
        let name = renaming.name.read(cx).text();
        renaming.plan = renaming.batch.plan(renaming.rule, name);
        renaming.ready = renaming.batch.ready(renaming.rule, name);
        cx.notify();
    }

    pub fn set_rule(&mut self, rule: Rule, window: &mut Window, cx: &mut Context<Self>) {
        if let Screen::Rename(renaming) = &mut self.screen {
            renaming.rule = rule;
            if rule == Rule::Name {
                renaming.name.update(cx, |input, cx| input.focus(window, cx));
            }
            self.replan(cx);
        }
    }

    pub fn rename_files(&mut self, cx: &mut Context<Self>) {
        let Some(plan) = self.renaming().filter(|renaming| renaming.ready).map(|renaming| renaming.plan.clone()) else {
            return;
        };
        self.background(
            cx,
            move || actions::rename_all(plan),
            |shelf, result, cx| match result {
                Ok(done) => {
                    shelf.store.relocate(&done);
                    shelf.navigate(Screen::Shelf, cx);
                    shelf.items_changed(cx);
                    shelf.show_toast(fill(tr().renamed, done.len()), cx);
                }
                Err(error) => shelf.fail(format!("{}: {error:#}", tr().add_rename), cx),
            },
        );
    }
}

fn qr_item(text: &str, path: PathBuf) -> Item {
    let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(QR_TITLE).collect();
    Item {
        id: store::ItemId::new(),
        workspace: store::WorkspaceId::MAIN,
        kind: Kind::Image,
        title: format!("QR · {text}"),
        path,
        text: None,
        managed: true,
        named: false,
        pinned: false,
        updated: None,
        attached: false,
        kept_since: store::now_secs(),
        ephemeral: false,
    }
}
