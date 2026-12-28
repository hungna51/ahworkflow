//! What the assistant does with the rest of the window (G22 part 3): the Files dock, the bell, a new
//! version and its own chats. Pages are shown by the window itself.

use std::sync::Arc;

use ahw_core::assistant::app::ShellAct;
use ahw_core::settings::SettingsStore;
use dioxus::prelude::*;
use serde_json::{Value, json};

use crate::assistant::{AssistantCtx, AssistantState, coordinator_id};
use crate::bell::BellHandle;
use crate::files_dock::{DockCtx, FilesOpen, RealFs};
use crate::files_model::RootSort;
use crate::strings::t;
use crate::tabs::SystemOpener;
use crate::update::{UpdateActions, UpdateCtx};

#[derive(Clone)]
pub struct Shell {
    dock: DockCtx,
    open: FilesOpen,
    bell: BellHandle,
    update: UpdateCtx,
    actions: UpdateActions,
    store: Arc<SettingsStore>,
    ctx: AssistantCtx,
    chats: AssistantState,
    /// Shows a chat at a line of it.
    at: Callback<(String, usize), Result<(), String>>,
    page: Callback<String, Result<(), String>>,
}

/// `page` shows a page by its name.
pub fn use_shell(
    chats: AssistantState,
    at: Callback<(String, usize), Result<(), String>>,
    page: Callback<String, Result<(), String>>,
) -> Shell {
    Shell {
        dock: use_context(),
        open: use_context(),
        bell: use_context(),
        update: use_context(),
        actions: use_context(),
        store: use_context(),
        ctx: use_context(),
        chats,
        at,
        page,
    }
}

impl Shell {
    pub fn act(&self, act: ShellAct) -> Result<Value, String> {
        let done = json!({ "done": true });
        let mut dock = self.dock.0;
        match act {
            ShellAct::Page(name) => self.page.call(name).map(|()| Value::Null),
            ShellAct::Dock => {
                let dock = dock.peek();
                let roots: Vec<Value> = (dock.roots().iter())
                    .map(|r| json!({ "path": r.path, "removable": r.sort == RootSort::User }))
                    .collect();
                let tabs: Vec<Value> = (dock.tabs.iter())
                    .map(|t| json!(t.file.root.join(&t.file.rel)))
                    .collect();
                Ok(json!({ "folders": roots, "open_files": tabs, "shown": dock.shown }))
            }
            ShellAct::DockAdd(path) => {
                let mut dock = dock.write();
                dock.add_root(Some(path), &RealFs);
                dock.shown = true;
                Ok(done)
            }
            ShellAct::DockRemove(path) => {
                let gone = dock.write().remove_user_root(&path, &RealFs);
                gone.then_some(done)
                    .ok_or_else(|| t("files.not_yours").into())
            }
            ShellAct::DockOpen { path, outside } => {
                if outside {
                    let rules = self.store.get().file_open_rules;
                    let runner = &crate::files_open::SystemRunner;
                    (dock.write()).open_outside(&path, &rules, runner, &SystemOpener)?;
                } else {
                    { self.open }.0.set(Some(path));
                }
                Ok(done)
            }
            ShellAct::Bell => Ok(json!(rows(&self.bell.0.peek()))),
            ShellAct::BellRead(ids) => {
                let mut bell = self.bell.0;
                let mut n = 0;
                for row in &mut bell.write().rows {
                    if !row.read && (ids.is_empty() || ids.contains(&row.time_ms)) {
                        row.read = true;
                        n += 1;
                    }
                }
                Ok(json!({ "read": n }))
            }
            ShellAct::Update => {
                let v = self.update.0.peek();
                Ok(
                    json!({ "status": v.status, "available": v.available, "downloading": v.downloading }),
                )
            }
            ShellAct::UpdateCheck => {
                self.actions.check.call(());
                Ok(json!({ "started": true }))
            }
            ShellAct::UpdateInstall => {
                let v = self.update.0.peek().clone();
                if v.downloading {
                    return Err(v.status);
                }
                if v.available.is_none() {
                    return Err(t("assistant.no_update").into());
                }
                self.actions.install.call(());
                Ok(json!({ "started": true }))
            }
            ShellAct::Chat => Ok(json!(self.chats.chat())),
            ShellAct::ChatNew => {
                let id = self.ctx.assistant.new_chat()?;
                self.chats.open_chat(id.clone());
                self.chats.show(&self.ctx, true);
                Ok(json!({ "id": id }))
            }
            ShellAct::ChatOpen(id) => {
                self.chats.open_chat(id);
                self.chats.show(&self.ctx, true);
                Ok(done)
            }
            ShellAct::ChatAt(id, line) => self.at.call((id, line)).map(|()| done),
            ShellAct::ChatRename(id, name) => {
                if coordinator_id(self.ctx.assistant.data_dir()).as_deref() == Some(id.as_str()) {
                    return Err(t("assistant.coordinator_name").into());
                }
                self.ctx.assistant.rename(&id, &name)?;
                self.chats.reread();
                Ok(done)
            }
        }
    }
}

fn rows(bell: &crate::bell::Bell) -> Vec<Value> {
    (bell.rows.iter())
        .map(|r| {
            let order = r.order.as_ref().map(|(source, id, code)| {
                json!({ "source": source, "id": format!("id:{id}"), "code": code })
            });
            json!({ "id": r.time_ms, "title": r.heading(), "text": r.reason, "read": r.read, "order": order })
        })
        .collect()
}
