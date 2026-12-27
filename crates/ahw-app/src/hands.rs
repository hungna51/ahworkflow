//! A drawn page for tests that press its buttons and type in its boxes.

use dioxus::dioxus_core::{
    AttributeValue, ElementId, Event, Template, TemplateAttribute, TemplateNode, WriteMutations,
};
use dioxus::html::{
    PlatformEventData, SerializedFormData, SerializedHtmlEventConverter, SerializedKeyboardData,
    SerializedMouseData, set_event_converter,
};
use dioxus::prelude::*;
use std::any::Any;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Once;

/// Where each `id` and `data-role` of the page is.
#[derive(Default)]
struct Seen {
    ids: HashMap<String, ElementId>,
    stack: Vec<TemplateNode>,
}

impl Seen {
    fn record(&mut self, node: &TemplateNode, at: ElementId) {
        let TemplateNode::Element { attrs, .. } = node else {
            return;
        };
        for a in *attrs {
            if let TemplateAttribute::Static { name, value, .. } = a
                && matches!(*name, "id" | "data-role")
            {
                self.ids.insert((*value).to_owned(), at);
            }
        }
    }

    fn drop_last(&mut self, n: usize) {
        self.stack.truncate(self.stack.len().saturating_sub(n));
    }
}

impl WriteMutations for Seen {
    fn append_children(&mut self, _: ElementId, m: usize) {
        self.drop_last(m);
    }
    fn assign_node_id(&mut self, path: &'static [u8], id: ElementId) {
        let Some(mut node) = self.stack.last().copied() else {
            return;
        };
        for i in path {
            if let TemplateNode::Element { children, .. } = node {
                node = children[*i as usize];
            }
        }
        self.record(&node, id);
    }
    fn create_placeholder(&mut self, _: ElementId) {
        self.stack.push(TemplateNode::Dynamic { id: 0 });
    }
    fn create_text_node(&mut self, _: &str, _: ElementId) {
        self.stack.push(TemplateNode::Dynamic { id: 0 });
    }
    fn load_template(&mut self, template: Template, index: usize, id: ElementId) {
        let node = template.roots[index];
        self.record(&node, id);
        self.stack.push(node);
    }
    fn replace_node_with(&mut self, _: ElementId, m: usize) {
        self.drop_last(m);
    }
    fn replace_placeholder_with_nodes(&mut self, _: &'static [u8], m: usize) {
        self.drop_last(m);
    }
    fn insert_nodes_after(&mut self, _: ElementId, m: usize) {
        self.drop_last(m);
    }
    fn insert_nodes_before(&mut self, _: ElementId, m: usize) {
        self.drop_last(m);
    }
    fn set_attribute(
        &mut self,
        name: &'static str,
        _: Option<&'static str>,
        value: &AttributeValue,
        id: ElementId,
    ) {
        if let AttributeValue::Text(s) = value
            && matches!(name, "id" | "data-role")
        {
            self.ids.insert(s.clone(), id);
        }
    }
    fn set_node_text(&mut self, _: &str, _: ElementId) {}
    fn create_event_listener(&mut self, _: &'static str, _: ElementId) {}
    fn remove_event_listener(&mut self, _: &'static str, _: ElementId) {}
    fn remove_node(&mut self, _: ElementId) {}
    fn push_root(&mut self, _: ElementId) {}
}

pub(crate) struct Page {
    dom: VirtualDom,
    seen: Seen,
    /// What waits a moment needs a clock; no test waits for it.
    clock: tokio::runtime::Runtime,
}

impl Page {
    pub fn new(app: fn() -> Element) -> Page {
        static INIT: Once = Once::new();
        INIT.call_once(|| set_event_converter(Box::new(SerializedHtmlEventConverter)));
        let mut page = Page {
            dom: VirtualDom::new(app),
            seen: Seen::default(),
            clock: tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
                .unwrap(),
        };
        {
            let _clock = page.clock.enter();
            page.dom.rebuild(&mut page.seen);
        }
        page.settle();
        page
    }

    /// An answer sets off the next question: a few rounds bring the page to rest.
    fn settle(&mut self) {
        let _clock = self.clock.enter();
        for _ in 0..12 {
            self.dom.render_immediate(&mut self.seen);
        }
    }

    pub fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    fn send(&mut self, name: &str, at: &str, data: PlatformEventData) {
        let h = self.html();
        assert!(h.contains(&format!("\"{at}\"")), "{at} is not there: {h}");
        let any: Rc<dyn Any> = Rc::new(data);
        let to = self.seen.ids[at];
        {
            let _clock = self.clock.enter();
            (self.dom.runtime()).handle_event(name, Event::new(any, true), to);
        }
        self.settle();
    }

    /// `at`: the `id` or the `data-role`.
    pub fn press(&mut self, at: &str) {
        let data = SerializedMouseData::default();
        self.send("click", at, PlatformEventData::new(Box::new(data)));
    }

    pub fn write(&mut self, at: &str, words: &str) {
        let data = SerializedFormData::new(words.to_owned(), Vec::new());
        self.send("input", at, PlatformEventData::new(Box::new(data)));
    }

    /// Picks a value of a list.
    pub fn choose(&mut self, at: &str, value: &str) {
        let data = SerializedFormData::new(value.to_owned(), Vec::new());
        self.send("change", at, PlatformEventData::new(Box::new(data)));
    }

    pub fn key(&mut self, at: &str, key: Key) {
        let data = SerializedKeyboardData::new(
            key,
            Code::Unidentified,
            dioxus::html::input_data::keyboard_types::Location::Standard,
            false,
            Modifiers::empty(),
            false,
        );
        self.send("keydown", at, PlatformEventData::new(Box::new(data)));
    }
}
